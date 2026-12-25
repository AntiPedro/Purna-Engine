//! SurfaceLight and the Lighting post effects, read from the model on the CPU.
use super::{axis, bounds};
use glam::{Mat4, Vec3};
use purna_core::{ClassName as C, DataModel, InstanceId, Value};

fn number(m: &DataModel, id: InstanceId, key: &str, fallback: f32) -> f32 {
    match m.property(id, key) {
        Some(Value::Number(x)) => *x as f32,
        _ => fallback,
    }
}

fn color(m: &DataModel, id: InstanceId, key: &str) -> [f32; 3] {
    match m.property(id, key) {
        Some(Value::Color3(c)) => *c,
        _ => [1.; 3],
    }
}

/// A cone light leaving one face of the parent part, packed like the other local lights.
/// An Attachment parent lights from the attachment point on its part.
pub(crate) fn surface_light(m: &DataModel, id: InstanceId) -> Option<[f32; 12]> {
    let mut part = m.parent(id)?;
    let mut offset = Vec3::ZERO;
    if m.class(part) == Some(C::Attachment) {
        if let Some(Value::Vector3(p)) = m.property(part, "Position") {
            offset = Vec3::from(*p);
        }
        part = m.parent(part)?;
    }
    let (center, _) = bounds(m, part)?;
    let Some(Value::Vector3(size)) = m.property(part, "Size") else {
        return None;
    };
    let face = match m.property(id, "Face") {
        Some(Value::Enum(i)) => *i,
        _ => 5,
    };
    // Right, Top, Back, Left, Bottom, Front.
    let index = face % 3;
    let sign = if face < 3 { 1. } else { -1. };
    let dir = axis(m, part, index, true) * sign;
    let reach = if offset == Vec3::ZERO {
        size[index] * 0.5
    } else {
        0.
    };
    let pos = center + offset + dir * (reach + 0.05);
    let [r, g, b] = color(m, id, "Color");
    let cone = (number(m, id, "Angle", 90.).clamp(2., 178.) * 0.5)
        .to_radians()
        .cos();
    Some([
        pos.x,
        pos.y,
        pos.z,
        number(m, id, "Range", 16.).max(0.01),
        r,
        g,
        b,
        number(m, id, "Brightness", 1.).max(0.),
        dir.x,
        dir.y,
        dir.z,
        cone,
    ])
}

/// First enabled effect of a class directly under Lighting.
fn effect(m: &DataModel, class: C) -> Option<InstanceId> {
    m.children(m.service(C::Lighting))
        .iter()
        .copied()
        .find(|&id| {
            m.class(id) == Some(class) && m.property(id, "Enabled") == Some(&Value::Bool(true))
        })
}

/// `Effects` uniform of `post.wgsl`, and whether any effect needs the post pass.
pub(crate) fn post_effects(m: &DataModel, vp: Mat4, eye: Vec3, sun: Vec3) -> ([f32; 16], bool) {
    let mut out = [0.; 16];
    // Tint defaults to white.
    out[8..11].fill(1.);
    let mut active = false;
    if let Some(id) = effect(m, C::BloomEffect) {
        out[0] = number(m, id, "Intensity", 1.).clamp(0., 8.) * 0.25;
        // The scene is already tone mapped to 0..1, so the Roblox threshold is rescaled.
        out[1] = (number(m, id, "Threshold", 2.) * 0.35).clamp(0., 0.98);
        out[2] = (number(m, id, "Size", 24.).clamp(0., 56.) / 8.).max(1.);
        active |= out[0] > 0.;
    }
    if let Some(id) = effect(m, C::ColorCorrectionEffect) {
        out[4] = number(m, id, "Brightness", 0.).clamp(-1., 1.);
        out[5] = number(m, id, "Contrast", 0.).clamp(-1., 4.);
        out[6] = number(m, id, "Saturation", 0.).clamp(-1., 4.);
        out[8..11].copy_from_slice(&color(m, id, "TintColor"));
        active = true;
    }
    if let Some(id) = effect(m, C::BlurEffect) {
        out[7] = number(m, id, "Size", 24.).clamp(0., 56.) / 4.;
        active |= out[7] > 0.;
    }
    if let Some(id) = effect(m, C::SunRaysEffect) {
        let clip = vp * (eye + sun * 1000.).extend(1.);
        // No rays when the sun is behind the camera or below the horizon.
        if clip.w > 0. && sun.y > 0. {
            out[12] = clip.x / clip.w * 0.5 + 0.5;
            out[13] = 0.5 - clip.y / clip.w * 0.5;
            out[14] = number(m, id, "Intensity", 0.25).clamp(0., 1.);
            out[15] = number(m, id, "Spread", 1.).clamp(0., 1.);
            active |= out[14] > 0.;
        }
    }
    (out, active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_light_leaves_the_chosen_face() -> Result<(), purna_core::CoreError> {
        let mut d = DataModel::new();
        let part = d.create(C::Part, d.service(C::Workspace))?;
        d.set_property(part, "Position", Value::Vector3([0.; 3]))?;
        d.set_property(part, "Size", Value::Vector3([4., 2., 6.]))?;
        let lamp = d.create(C::SurfaceLight, part)?;
        d.set_property(lamp, "Face", Value::Enum(1))?;
        let top = surface_light(&d, lamp).expect("lamp on a part");
        assert!((top[1] - 1.05).abs() < 1e-4);
        assert_eq!(top[9], 1.);
        d.set_property(lamp, "Face", Value::Enum(3))?;
        assert_eq!(surface_light(&d, lamp).expect("lamp")[8], -1.);
        Ok(())
    }

    #[test]
    fn post_effects_follow_lighting_children() -> Result<(), purna_core::CoreError> {
        let mut d = DataModel::new();
        let run = |d: &DataModel| post_effects(d, Mat4::IDENTITY, Vec3::ZERO, Vec3::Y);
        assert!(!run(&d).1);
        let blur = d.create(C::BlurEffect, d.service(C::Lighting))?;
        d.set_property(blur, "Size", Value::Number(8.))?;
        let (values, active) = run(&d);
        assert!(active);
        assert_eq!(values[7], 2.);
        d.set_property(blur, "Enabled", Value::Bool(false))?;
        assert!(!run(&d).1);
        Ok(())
    }
}
