//! Fixed-step tasks borrow their inputs. Read/write masks also order indirect
//! access (queues and other interior-mutable resources). Each wave ends at a barrier.
use rayon::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct Access {
    pub reads: u64,
    pub writes: u64,
}
impl Access {
    const fn conflicts(self, other: Self) -> bool {
        self.writes & (other.writes | other.reads) != 0 || self.reads & other.writes != 0
    }
}

pub(super) struct Schedule<const N: usize> {
    wave: [usize; N],
    count: usize,
}
impl<const N: usize> Schedule<N> {
    pub const fn new(access: [Access; N]) -> Self {
        let mut wave = [0; N];
        let mut count = 0;
        let mut i = 0;
        while i < N {
            let mut j = 0;
            while j < i {
                let a = access[i];
                let b = access[j];
                if a.conflicts(b) && wave[i] <= wave[j] {
                    wave[i] = wave[j] + 1;
                }
                j += 1;
            }
            if count <= wave[i] {
                count = wave[i] + 1;
            }
            i += 1;
        }
        Self { wave, count }
    }

    pub fn run(&self, jobs: [&mut (dyn FnMut() + Send); N]) {
        let mut pending = jobs.map(Some);
        for stage in 0..self.count {
            pending.par_iter_mut().enumerate().for_each(|(i, job)| {
                if self.wave[i] == stage {
                    job.take().expect("a system runs once per tick")();
                }
            });
        }
    }
}

/// Share a serial worker for small worlds. Give busy worlds a bounded pool
/// and use hysteresis so crossing the threshold does not churn threads.
#[cfg(feature = "parallel")]
pub(super) fn select_solver_pool(sim: &mut super::PhysicsWorld, entities: usize) {
    use std::sync::{Arc, LazyLock};
    static SMALL: LazyLock<Option<Arc<rayon::ThreadPool>>> = LazyLock::new(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .thread_name(|_| "purna-solver".into())
            .build()
            .ok()
            .map(Arc::new)
    });
    let threads = sim.thread_pool().map_or(0, |p| p.current_num_threads());
    if entities >= 512 && threads <= 1 && rayon::current_num_threads() > 1 {
        // Bound the solver separately from extraction and other Rayon work.
        // Read once per pool creation, never per substep.
        let workers = std::env::var("PURNA_SOLVER_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|n| (2..=16).contains(n))
            .unwrap_or(4);
        let _ = sim.configure_thread_pool(rayon::current_num_threads().min(workers));
    } else if threads == 0 || (entities < 384 && threads > 1) {
        sim.set_thread_pool(SMALL.clone());
    }
}

#[test]
fn readers_share_a_wave_and_writes_wait_for_all_readers() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    let schedule = Schedule::new([
        Access {
            reads: 1,
            writes: 2,
        },
        Access {
            reads: 1,
            writes: 4,
        },
        Access {
            reads: 6,
            writes: 1,
        },
        Access {
            reads: 1,
            writes: 0,
        },
    ]);
    assert_eq!(schedule.wave, [0, 0, 1, 2]);
    let mask = AtomicUsize::new(0);
    schedule.run([
        &mut || {
            mask.fetch_or(2, SeqCst);
        },
        &mut || {
            mask.fetch_or(4, SeqCst);
        },
        &mut || {
            assert_eq!(mask.swap(1, SeqCst), 6);
        },
        &mut || assert_eq!(mask.load(SeqCst), 1),
    ]);
}
