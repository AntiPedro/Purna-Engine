//! Bounded transient surface impulses, shared by the fixed step and renderer.
use crate::InstanceId;
#[derive(Clone, Debug, Default)]
pub struct SurfaceEvents {
    pub waves: Vec<Impact>,
    pub flows: std::collections::BTreeMap<InstanceId, FlowGrid>,
    pub flow_revision: u64,
    pub flow_ms: f64,
    serial: u64,
    pub seconds: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub water: InstanceId,
    pub body: InstanceId,
    pub center: [f32; 2],
    pub strength: f32,
    pub age: f32,
    pub serial: u64,
}
impl SurfaceEvents {
    pub fn advance(&mut self, dt: f32) {
        self.seconds += f64::from(dt);
        for w in &mut self.waves {
            w.age += dt;
        }
        self.waves.retain(|w| w.age < 2.5);
    }
    pub fn strike(
        &mut self,
        water: InstanceId,
        body: InstanceId,
        center: [f32; 2],
        speed: f32,
        mass: f32,
        gain: f32,
    ) {
        if speed < 0.8
            || gain <= 0.
            || self
                .waves
                .iter()
                .rev()
                .any(|w| w.water == water && w.body == body && w.age < 0.14)
        {
            return;
        }
        self.serial = self.serial.wrapping_add(1);
        if self.waves.len() >= 32 {
            self.waves.remove(0);
        }
        let strength = (speed * 0.018 * mass.clamp(0.1, 256.).powf(0.18) * gain).min(1.5);
        self.waves.push(Impact {
            water,
            body,
            center,
            strength,
            age: 0.,
            serial: self.serial,
        });
    }
    pub fn height(&self, id: InstanceId, point: [f32; 2], speed: f32, decay: f32) -> f32 {
        self.waves
            .iter()
            .filter(|w| w.water == id)
            .map(|w| {
                let r = (point[0] - w.center[0]).hypot(point[1] - w.center[1]);
                let x = r - w.age * speed;
                if x.abs() > 4. {
                    return 0.;
                }
                -w.strength * (x * 2.8).cos() * (-x * x * 0.5 - w.age * decay).exp()
                    / (1. + r * 0.22)
            })
            .sum::<f32>()
            .clamp(-1.5, 1.5)
    }
}

/// Six directional components in studs, shared by the renderer and buoyancy.
pub type Swell = [[f32; 4]; 6];
pub fn swell(m: &crate::DataModel, id: InstanceId, time: f64) -> Swell {
    let speed = crate::gui::number(m, id, "WaveSpeed", 1.).clamp(0., 5.);
    let scale = crate::gui::number(m, id, "WaveHeight", 1.).clamp(0., 4.);
    let heading = crate::gui::number(m, id, "WaveDirection", 25.).to_radians();
    let t = time * f64::from(speed);
    [
        (0.226, 0., 2.11, 0.251, 0.7),
        (0.337, 0.43, 2.71, 0.166, 2.4),
        (0.472, -0.51, 3.27, 0.119, 4.2),
        (0.697, 0.85, 3.94, 0.075, 1.5),
        (0.91, -1.05, 4.67, 0.057, 3.3),
        (1.31, 0.17, 5.21, 0.032, 5.5),
    ]
    .map(|(k, angle, rate, weight, offset)| {
        let (s, c) = (heading + angle).sin_cos();
        let phase = (t * rate + offset) % std::f64::consts::TAU;
        [k * c, k * s, phase as f32, scale * weight]
    })
}
pub fn sample_swell(waves: Swell, x: f32, z: f32) -> f32 {
    waves
        .into_iter()
        .map(|[kx, kz, phase, amp]| amp * (kx * x + kz * z - phase).sin())
        .sum()
}
pub fn current(m: &crate::DataModel, id: InstanceId) -> [f32; 3] {
    let speed = crate::gui::number(m, id, "CurrentSpeed", 0.).clamp(0., 60.);
    let (s, c) = crate::gui::number(m, id, "CurrentDirection", 0.)
        .to_radians()
        .sin_cos();
    [speed * c, 0., speed * s]
}

/// Play-only columns, row-major along X. Each holds a depth in studs above the sampled bed.
#[derive(Clone, Debug)]
pub struct FlowGrid {
    pub falls: Vec<Fall>,
    pub foam: Vec<f32>,
    pub origin: [f32; 2],
    pub step: [f32; 2],
    pub width: usize,
    pub sill: Vec<[f32; 2]>,
    pub bed: Vec<f32>,
    pub depth: Vec<f32>,
    pub velocity: Vec<[f32; 2]>,
    pub source: ([f32; 3], [f32; 3], f32),
    pub elapsed: f32,
    pub refresh: f32,
}
#[derive(Clone, Debug)]
pub struct Fall {
    pub from: usize,
    pub to: usize,
    pub depth: f32,
    pub start: f32,
    pub age: f32,
}
impl Fall {
    pub fn y(&self, age: f32) -> f32 {
        self.start - 45. * age * age
    }
}
impl FlowGrid {
    pub fn volume(&self) -> f32 {
        (self.depth.iter().sum::<f32>() + self.falls.iter().map(|f| f.depth).sum::<f32>())
            * self.step[0]
            * self.step[1]
    }
    pub fn sample(&self, x: f32, z: f32) -> Option<(f32, f32, [f32; 2])> {
        let a = ((x - self.origin[0]) / self.step[0]).floor();
        let b = ((z - self.origin[1]) / self.step[1]).floor();
        if !(0.0..self.width as f32).contains(&a)
            || !(0.0..(self.depth.len() / self.width) as f32).contains(&b)
        {
            return None;
        }
        let i = b as usize * self.width + a as usize;
        (self.depth[i] > 0.002)
            .then(|| (self.bed[i], self.bed[i] + self.depth[i], self.velocity[i]))
    }
}
