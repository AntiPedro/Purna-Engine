//! Bounded transient surface impulses, shared by the fixed step and renderer.
use crate::InstanceId;
#[derive(Clone, Debug, Default)]
pub struct SurfaceEvents {
    pub waves: Vec<Impact>,
    serial: u64,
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
