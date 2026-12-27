use purna_gfx::Result;
use std::time::Instant;
#[derive(Default)]
pub struct Trace {
    previous: Option<Instant>,
    rows: Vec<serde_json::Value>,
    pub remaining: usize,
    /// Optional `.purna` scene given after the frame count, opened before the first frame so
    /// that a trace can measure a chosen scene instead of the empty starter project.
    pub scene: Option<String>,
    pub ui_ms: f64,
    pub submit_ms: f64,
    pub scene_ms: f64,
}
impl Trace {
    pub fn from_args() -> Result<Self> {
        let mut args = std::env::args().skip(1);
        let mut trace = Self::default();
        if args.next().as_deref() == Some("--trace-frames") {
            trace.remaining = args.next().ok_or("Expected frame count")?.parse()?;
            if !(1..=100000).contains(&trace.remaining) {
                return Err("Frame count must be 1..100000".into());
            }
            trace.rows.reserve(trace.remaining);
            trace.scene = args.next();
        }
        Ok(trace)
    }
    pub fn record(
        &mut self,
        [start, acquired, drawn, end]: [Instant; 4],
        gpu_ms: Option<f64>,
        cpu_ms: Option<[f64; 4]>,
    ) -> Result<Option<(f64, f64)>> {
        let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.;
        let idle = self.previous.replace(end).map(|prev| ms(prev, start));
        let active = ms(start, end);
        if self.remaining > 0 {
            let encode_ms =
                (ms(acquired, drawn) - self.ui_ms - self.scene_ms - self.submit_ms).max(0.);
            self.rows.push(serde_json::json!({
             "frame": self.rows.len()+1,
             "idle_ms":idle, "active_ms":active, "gpu_ms":gpu_ms,
             "cpu_sync_ms":cpu_ms.map(|c| c[0]), "cpu_cull_ms":cpu_ms.map(|c| c[1]),
             "cpu_shadow_ms":cpu_ms.map(|c| c[2]), "cpu_encode_ms":cpu_ms.map(|c| c[3]),
             "acquire_ms":ms(start,acquired),"ui_ms":self.ui_ms,
             "scene_ms":self.scene_ms,"encode_ms":encode_ms,
             "submit_ms":self.submit_ms,"present_ms":ms(drawn,end)
            }));
            self.remaining -= 1;
            if self.remaining == 0 {
                std::fs::write("frame-trace.json", serde_json::to_vec(&self.rows)?)?;
                eprintln!("Saved frame-trace.json");
            }
        }
        Ok(idle.map(|gap| (1000. / (gap + active).max(0.001), active)))
    }
}
#[test]
fn idle_is_not_render_time() {
    use std::time::Duration;
    let mut trace = Trace::default();
    let a = Instant::now();
    assert!(trace.record([a; 4], None, None).unwrap().is_none());
    let b = a + Duration::from_secs(2);
    let (fps, active) = trace
        .record([b, b, b, b + Duration::from_millis(12)], None, None)
        .unwrap()
        .unwrap();
    assert!(fps < 1.);
    assert_eq!(active, 12.);
}

#[test]
fn overlay_updates_four_times_per_second_without_averaging_reciprocals() {
    use std::time::Duration;
    let mut meter = FrameMeter::default();
    let mut end = Instant::now();
    assert!(meter.sample(end, 0.).is_none());
    let mut updates = 0;
    for i in 0..100 {
        // 25 intervals amount to exactly 250 ms, with very different individual FPS.
        let dt = match i % 25 {
            24 => 10,
            k if k % 2 == 0 => 2,
            _ => 18,
        };
        end += Duration::from_millis(dt);
        if let Some((fps, active)) = meter.sample(end, dt as f64 * 0.5) {
            updates += 1;
            assert!((fps - 100.).abs() < 0.001);
            assert!((active - 5.).abs() < 0.001);
        }
    }
    assert_eq!(updates, 4);
    end += Duration::from_secs(3);
    let (fps, active) = meter.sample(end, 12.).unwrap();
    assert!(fps < 1.);
    assert_eq!(active, 12.);
    end += Duration::from_millis(250);
    assert_eq!(meter.sample(end, 10.), Some((4., 10.)));
}

#[derive(Default, Clone, Copy)]
struct Bucket {
    frames: u64,
    elapsed: std::time::Duration,
    active: f64,
}

/// Only the HUD uses this window. Trace files and the profiler graph retain raw frames.
#[derive(Default)]
pub(super) struct FrameMeter {
    previous: Option<Instant>,
    pending: Bucket,
    history: [Bucket; 4],
}

impl FrameMeter {
    pub fn sample(&mut self, end: Instant, active: f64) -> Option<(f64, f64)> {
        use std::time::Duration;
        let interval = end.saturating_duration_since(self.previous.replace(end)?);
        if interval >= Duration::from_secs(1) {
            self.pending = Bucket::default();
            self.history.fill(Bucket::default());
            return Some((1. / interval.as_secs_f64(), active));
        }
        self.pending.frames += 1;
        self.pending.elapsed += interval;
        self.pending.active += active;
        if self.pending.elapsed < Duration::from_millis(250) {
            return None;
        }
        self.history.rotate_right(1);
        self.history[0] = std::mem::take(&mut self.pending);
        let mut total = Bucket::default();
        for b in self.history {
            total.frames += b.frames;
            total.elapsed += b.elapsed;
            total.active += b.active;
            if total.elapsed >= Duration::from_secs(1) {
                break;
            }
        }
        Some((
            total.frames as f64 / total.elapsed.as_secs_f64(),
            total.active / total.frames as f64,
        ))
    }
}
