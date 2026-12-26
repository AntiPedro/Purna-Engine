//! Part-local keyframes and curve tracks. Children at identical times resolve in tree order.
use super::*;
use glam::{EulerRot, Quat, Vec3};
use purna_core::gui;
#[derive(Clone, Copy)]
struct KeyPoint {
    time: f64,
    vector: Vec3,
    rotation: bool,
}
type Tracks = BTreeMap<&'static str, Vec<KeyPoint>>;

fn sample(keys: &[KeyPoint], time: f64, mode: usize) -> Vec3 {
    // Equal times keep tree order: approach the first, depart from the last.
    let mut left: Option<&KeyPoint> = None;
    let mut right: Option<&KeyPoint> = None;
    for key in keys {
        if key.time <= time {
            if left.is_none_or(|k| key.time >= k.time) {
                left = Some(key);
            }
        } else if right.is_none_or(|k| key.time < k.time) {
            right = Some(key);
        }
    }
    let Some(from) = left else {
        return right.map_or(Vec3::ZERO, |k| k.vector);
    };
    let Some(to) = right else { return from.vector };
    if mode == 2 || time == from.time {
        return from.vector;
    }
    let t = ((time - from.time) / (to.time - from.time)) as f32;
    let t = match mode {
        1 => t * t * (3. - 2. * t),
        3 => t * t,
        4 => t * (2. - t),
        5 => t * t * t * (t * (t * 6. - 15.) + 10.),
        6 => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
        _ => t,
    };
    if from.rotation && to.rotation {
        let q = |v: Vec3| {
            Quat::from_euler(
                EulerRot::XYZ,
                v.x.to_radians(),
                v.y.to_radians(),
                v.z.to_radians(),
            )
        };
        let (x, y, z) = q(from.vector)
            .slerp(q(to.vector), t)
            .to_euler(EulerRot::XYZ);
        return Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees());
    }
    from.vector.lerp(to.vector, t)
}
/// Sample a part animation at an exact editor cursor position without firing markers.
pub fn sample_timeline(m: &DataModel, id: InstanceId, time: f64) -> Vec<(&'static str, Value)> {
    let Some(Value::Number(length)) = m.property(id, "Duration") else {
        return Vec::new();
    };
    let length = length.clamp(0.001, 86400.);
    evaluate(m, id, time.clamp(0., length), length, |_, _| {})
}
fn evaluate(
    m: &DataModel,
    id: InstanceId,
    time: f64,
    length: f64,
    mut marker: impl FnMut(InstanceId, f64),
) -> Vec<(&'static str, Value)> {
    let number = |id, k: &str| match m.property(id, k) {
        Some(Value::Number(n)) => *n,
        _ => 0.,
    };
    let mut out = Vec::new();
    let mode = gui::choice(m, id, "Interpolation", 0);
    let mut tracks = Tracks::new();
    for &group in m.children(id) {
        let Some(kind) = m.class(group) else {
            continue;
        };
        if !gui::flag(m, group, "Enabled", true) {
            continue;
        }
        let base = number(group, "Time");
        for &point in m.children(group) {
            let at = (base + number(point, "Time")).clamp(0., length);
            let Some(class) = m.class(point) else {
                continue;
            };
            if class == C::KeyframeMarker {
                marker(point, at);
                continue;
            }
            let channel = gui::choice(m, point, "Channel", 0);
            let (key, vector) = if class == C::NumberPose {
                (
                    [
                        "Transparency",
                        "Reflectance",
                        "ReflectionRoughness",
                        "FieldOfView",
                    ][channel],
                    Vec3::splat(number(point, "Value") as f32),
                )
            } else {
                let key = match kind {
                    C::RotationCurve | C::EulerRotationCurve => "Rotation",
                    C::ValueCurve => "Color",
                    _ => ["Position", "Rotation", "Size", "Color"][channel],
                };
                (key, Vec3::from(gui::vector(m, point, "Vector")))
            };
            tracks.entry(key).or_default().push(KeyPoint {
                time: at,
                vector,
                rotation: key == "Rotation" && kind != C::EulerRotationCurve,
            });
        }
    }
    for (key, points) in tracks {
        let value = sample(&points, time, mode);
        let v = match key {
            "Color" => Value::Color3(value.clamp(Vec3::ZERO, Vec3::ONE).to_array()),
            "Position" | "Rotation" | "Size" => Value::Vector3(value.to_array()),
            "FieldOfView" => Value::Number(value.x.clamp(10., 150.) as f64),
            _ => Value::Number(value.x.clamp(0., 1.) as f64),
        };
        out.push((key, v));
    }
    out
}
impl Api {
    fn timeline_write(&mut self, id: InstanceId, key: &str, v: Value) -> ApiResult<()> {
        if self.d.property(id, key).is_some_and(|old| *old != v) {
            self.d.set_property(id, key, v)?;
            self.changed(id, key);
        }
        Ok(())
    }
    pub(super) fn advance_timeline(&mut self, id: InstanceId, dt: f64) -> ApiResult<()> {
        let Some(target) = self.d.parent(id) else {
            return Ok(());
        };
        let length = self.num(id, "Duration").clamp(0.001, 86400.);
        let looping = self.flag(id, "Looped");
        let start = self.num(id, "TimePosition").clamp(0., length);
        let delta = dt * self.num(id, "Speed").clamp(-100., 100.);
        let end = if looping {
            start + delta
        } else {
            (start + delta).clamp(0., length)
        };
        let time = if looping { end.rem_euclid(length) } else { end };
        let mut count = 0.;
        let mut last = None;
        let values = evaluate(&self.d, id, time, length, |point, at| {
            let crossings = if looping {
                if delta > 0. {
                    ((end - at) / length).floor() - ((start - at) / length).floor()
                } else {
                    ((start - at) / length).ceil() - ((end - at) / length).ceil()
                }
            } else if (start < at && at <= end) || (end <= at && at < start) {
                1.
            } else {
                0.
            };
            if crossings > 0. {
                count += crossings;
                let age = if delta > 0. { end - at } else { at - end };
                let age = if looping { age.rem_euclid(length) } else { age };
                if last.is_none_or(|(before, _)| age <= before) {
                    last = Some((age, point));
                }
            }
        });
        for (key, v) in values {
            self.timeline_write(target, key, v)?;
        }
        if let Some((_, marker)) = last {
            if let Some(value) = self.d.property(marker, "Value").cloned() {
                self.timeline_write(id, "LastMarker", value)?;
            }
            self.timeline_write(
                id,
                "MarkerCount",
                Value::Number(self.num(id, "MarkerCount") + count),
            )?;
        }
        self.timeline_write(id, "TimePosition", Value::Number(time))?;
        if !looping && ((delta > 0. && end >= length) || (delta < 0. && end <= 0.)) {
            self.timeline_write(id, "Playing", Value::Bool(false))?;
        }
        Ok(())
    }
}
#[test]
fn step_smooth_and_unwrapped_euler_interpolation() {
    let keys = [
        KeyPoint {
            time: 1.,
            vector: Vec3::Y * 360.,
            rotation: false,
        },
        KeyPoint {
            time: 0.,
            vector: Vec3::ZERO,
            rotation: false,
        },
    ];
    assert_eq!(sample(&keys, 0.25, 2), Vec3::ZERO);
    assert_eq!(sample(&keys, 0.25, 1).y, 56.25);
    assert_eq!(sample(&keys, 0.5, 0).y, 180.);
}

#[test]
fn transition_shapes_and_unsorted_duplicate_times() {
    let point = |time, x| KeyPoint {
        time,
        vector: Vec3::splat(x),
        rotation: false,
    };
    let keys = [point(1., 1.), point(0., 0.), point(2., 4.), point(1., 2.)];
    for (mode, expected) in [(3, 0.0625), (4, 0.4375), (5, 106. / 1024.), (6, 0.14644662)] {
        assert!((sample(&keys, 0.25, mode).x - expected).abs() < 1e-6);
    }
    for (time, expected) in [(-1., 0.), (0.5, 0.5), (1., 2.), (1.5, 3.), (3., 4.)] {
        assert_eq!(sample(&keys, time, 0).x, expected);
    }
}
