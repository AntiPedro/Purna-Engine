//! Invalidate sun maps independently when their snapped light matrices move.
use glam::Mat4;

pub(super) struct State {
    pub revision: u64,
    pub cascades: [Mat4; 4],
    pub enabled: bool,
    pub streaming: bool,
    pub levels: Vec<u8>,
}
impl State {
    pub(super) fn dirty(&self, previous: Option<&Self>, posed: bool) -> [bool; 4] {
        let Some(prev) = previous else {
            return [true; 4];
        };
        if posed
            || self.revision != prev.revision
            || self.enabled != prev.enabled
            || self.streaming != prev.streaming
            || self.levels != prev.levels
        {
            return [true; 4];
        }
        std::array::from_fn(|i| self.cascades[i] != prev.cascades[i])
    }
}

#[test]
fn cascade_motion_only_redraws_changed_maps() {
    let state = || State {
        revision: 1,
        cascades: [Mat4::IDENTITY; 4],
        enabled: true,
        streaming: false,
        levels: vec![0],
    };
    let before = state();
    let mut next = state();
    assert_eq!(next.dirty(Some(&before), false), [false; 4]);
    next.cascades[2] = Mat4::from_translation(glam::Vec3::X);
    assert_eq!(
        next.dirty(Some(&before), false),
        [false, false, true, false]
    );
    assert_eq!(next.dirty(Some(&before), true), [true; 4]);
    next.levels[0] = 1;
    assert_eq!(next.dirty(Some(&before), false), [true; 4]);
}

/// Visibility jobs are independent. Buffer writes still follow cascade order.
pub(super) fn visibility(
    count: usize,
    dirty: [bool; 4],
    collect: impl Fn(usize) -> Vec<usize> + Sync,
) -> [Option<Vec<usize>>; 4] {
    let job = |i: usize| dirty[i].then(|| collect(i));
    if count < 1024 || dirty.iter().filter(|&&v| v).count() < 2 {
        return std::array::from_fn(job);
    }
    let ((a, b), (c, d)) = rayon::join(
        || rayon::join(|| job(0), || job(1)),
        || rayon::join(|| job(2), || job(3)),
    );
    [a, b, c, d]
}

#[test]
fn reused_shadow_maps_skip_clean_jobs_in_both_paths() {
    for n in [3, 2048] {
        let lists = visibility(n, [true, false, false, true], |i| {
            assert!(i == 0 || i == 3);
            vec![i]
        });
        assert_eq!(lists, [Some(vec![0]), None, None, Some(vec![3])]);
    }
}
