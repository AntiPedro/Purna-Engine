//! Shared projected game effects. The simulation owns particle birth and lifetime.
use super::*;
use purna_renderer::{Sprite, CROSS, DISC};

fn random(seed: u32) -> f32 {
    let mut n = seed.wrapping_mul(0x9e3779b9);
    n = (n ^ (n >> 16)).wrapping_mul(0x85ebca6b);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}
/// Premultiplied blending adds light where alpha is removed: 0 is normal, 1 fully additive.
fn additive(c: Color32, emission: f32) -> Color32 {
    let alpha = (f32::from(c.a()) * (1. - emission.clamp(0., 1.))).round() as u8;
    Color32::from_rgba_premultiplied(c.r(), c.g(), c.b(), alpha)
}
#[test]
fn light_emission_turns_blending_additive() {
    let c = Color32::from_rgba_premultiplied(100, 50, 20, 200);
    assert_eq!(additive(c, 0.), c);
    assert_eq!(
        additive(c, 1.),
        Color32::from_rgba_premultiplied(100, 50, 20, 0)
    );
}
fn displacement(velocity: Vec3, acceleration: Vec3, drag: f32, t: f32) -> Vec3 {
    if drag < 0.001 {
        return velocity * t + acceleration * (0.5 * t * t);
    }
    let span = -(-drag * t).exp_m1() / drag;
    velocity * span + acceleration * ((t - span) / drag)
}

pub enum EffectSource<'a> {
    Scene,
    Play(&'a Play),
    Preview(InstanceId, f64),
}
/// Live particles for the renderer, which depth tests them against the scene.
pub fn particle_sprites(m: &DataModel, source: &EffectSource<'_>, camera: Camera) -> Vec<Sprite> {
    let mut out = vec![];
    let mut remaining = 4096;
    let batches = match *source {
        EffectSource::Scene => return out,
        EffectSource::Play(play) => play.particle_batches(m),
        EffectSource::Preview(id, t) => purna_runtime::ParticleBatch::preview(m, id, t),
    };
    for batch in batches {
        if remaining == 0 {
            break;
        }
        let id = batch.id;
        let Some(class) = m.class(id) else { continue };
        let n = |key, default| gui::number(m, id, key, default);
        let t = batch.age;
        let u = (t / batch.lifetime).clamp(0., 1.);
        let origin = if gui::flag(m, id, "LockedToPart", false) {
            purna_runtime::particle_origin(m, id).unwrap_or(batch.origin)
        } else {
            batch.origin
        };
        let mut size = n("Size", 0.45).clamp(0., 100.);
        let mut rgb = gui::vector(
            m,
            id,
            if class == C::Sparkles {
                "SparkleColor"
            } else {
                "Color"
            },
        );
        let mut opacity = (1. - n("Transparency", 0.)) * n("Opacity", 1.) * (1. - u * u);
        let mut speed = n("Speed", 1.);
        let mut spread = n("SpreadAngle", 12.).clamp(0., 180.).to_radians();
        match class {
            C::Explosion => {
                let radius = n("BlastRadius", 10.).clamp(0., 1000.);
                size = radius * 0.24 * (1. - u);
                speed = radius * 1.5;
                spread = std::f32::consts::PI;
                rgb = [1., 0.8 - 0.6 * u, 0.12];
            }
            C::Fire => {
                let end = gui::vector(m, id, "SecondaryColor");
                for i in 0..3 {
                    rgb[i] += u * (end[i] - rgb[i]);
                }
                speed = n("Heat", 9.) * 0.55;
                size *= 0.4 * (1. - u);
                spread = 0.3;
            }
            C::Smoke => {
                size *= 1. + 2. * u;
                speed = n("RiseVelocity", 1.);
                spread = 0.45;
                opacity *= 0.55;
            }
            C::Sparkles => {
                spread = std::f32::consts::PI;
                speed = 2.;
                opacity *= (u * std::f32::consts::PI).sin();
            }
            C::ParticleEmitter => {
                // Curves over the particle's life replace the constant values.
                let curve = |key| match m.property(id, key) {
                    Some(Value::Text(t)) => t.as_str(),
                    _ => "",
                };
                use purna_core::anim::sample_curve;
                if let Some([v]) = sample_curve(curve("SizeCurve"), u) {
                    size = v.clamp(0., 100.);
                }
                if let Some([v]) = sample_curve(curve("TransparencyCurve"), u) {
                    opacity = (1. - v.clamp(0., 1.)) * n("Opacity", 1.);
                }
                if let Some(v) = sample_curve(curve("ColorCurve"), u) {
                    rgb = v;
                }
            }
            _ => (),
        }
        if opacity <= 0. || size <= 0. {
            continue;
        }
        let face = gui::choice(m, id, "EmissionDirection", 1);
        let mut axis = [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z][face.min(5)];
        if class == C::ParticleEmitter {
            if let Some(mut parent) = m.parent(id) {
                if m.class(parent) == Some(C::Attachment) {
                    parent = m.parent(parent).unwrap_or(parent);
                }
                let [x, y, z] = gui::vector(m, parent, "Rotation").map(f32::to_radians);
                axis = Quat::from_euler(EulerRot::XYZ, x, y, z) * axis;
            }
        }
        let basis = Quat::from_rotation_arc(Vec3::Y, axis);
        let acceleration = Vec3::from_array(gui::vector(m, id, "Acceleration"));
        let drag = n("Drag", 0.).clamp(0., 1000.);
        let image = match m.property(id, "Texture") {
            Some(Value::Text(path)) if !path.is_empty() => Some(path.clone()),
            _ => None,
        };
        let count = batch.count.min(remaining);
        remaining -= count;
        for i in 0..count {
            let seed = batch.seed.wrapping_add(i);
            let azimuth = random(seed) * std::f32::consts::TAU;
            let tilt = random(seed ^ 0xa7de).sqrt() * spread;
            let dir = basis
                * Vec3::new(
                    azimuth.cos() * tilt.sin(),
                    tilt.cos(),
                    azimuth.sin() * tilt.sin(),
                );
            let world = Vec3::from_array(origin) + displacement(dir * speed, acceleration, drag, t);
            let world = world
                + (camera.eye - world).normalize_or_zero() * n("ZOffset", 0.).clamp(-100., 100.);
            if !world.is_finite() {
                continue;
            }
            let emission = match class {
                C::Fire | C::Sparkles => 0.8,
                _ => n("LightEmission", 0.).clamp(0., 1.),
            };
            let tint = additive(color(rgb, 1. - opacity), emission);
            let turn = (n("Rotation", 0.) + n("RotSpeed", 0.) * t).to_radians();
            out.push(Sprite {
                position: world.to_array(),
                radius: size * 0.5,
                color: [tint.r(), tint.g(), tint.b(), tint.a()],
                rotation: if image.is_some() { turn } else { 0. },
                shape: if class == C::Sparkles { CROSS } else { DISC },
                glow: match class {
                    C::Fire => 1.,
                    _ => n("LightEmission", 0.).clamp(0., 1.),
                },
                texture: image.clone(),
            });
        }
    }
    out
}
pub fn paint_world(
    m: &DataModel,
    source: EffectSource<'_>,
    scene: &purna_renderer::Renderer,
    camera: Camera,
    view: Rect,
    painter: &egui::Painter,
    images: &mut Images,
) {
    if !view.is_positive() {
        return;
    }
    let painter = painter.with_clip_rect(view.intersect(painter.clip_rect()));
    draw_markers(m, &painter, view, camera, scene, images);
    let seat = match source {
        EffectSource::Scene => return,
        EffectSource::Play(play) => play.occupied_seat(),
        EffectSource::Preview(..) => None,
    };
    if let Some(seat) = seat.filter(|&id| {
        m.class(id) == Some(C::VehicleSeat) && gui::flag(m, id, "HeadsUpDisplay", true)
    }) {
        let v = gui::vector(m, seat, "AssemblyLinearVelocity");
        let speed = v[0].hypot(v[2]);
        let max = gui::number(m, seat, "MaxSpeed", 25.).max(0.01);
        let panel = Rect::from_min_size(view.right_bottom() - vec2(198., 88.), vec2(180., 70.));
        painter.rect_filled(panel, 10., Color32::from_black_alpha(200));
        let left = panel.min + vec2(14., 10.);
        let gear = if gui::number(m, seat, "Throttle", 0.) < 0. {
            "R"
        } else {
            "D"
        };
        painter.text(
            left,
            egui::Align2::LEFT_TOP,
            format!("{gear}   {speed:.0} studs/s"),
            egui::FontId::monospace(16.),
            Color32::WHITE,
        );
        painter.rect_filled(
            Rect::from_min_size(left + vec2(0., 23.), vec2(152., 4.)),
            2.,
            Color32::DARK_GRAY,
        );
        painter.rect_filled(
            Rect::from_min_size(left + vec2(0., 23.), vec2(152. * (speed / max).min(1.), 4.)),
            2.,
            Color32::from_rgb(57, 211, 180),
        );
        painter.text(
            left + vec2(0., 33.),
            egui::Align2::LEFT_TOP,
            "WASD drive   Space exit",
            egui::FontId::proportional(12.),
            Color32::LIGHT_GRAY,
        );
    }
}
#[test]
fn drag_limits_travel_and_gravity_bends_the_path() {
    let v = Vec3::X * 10.;
    assert_eq!(
        displacement(v, Vec3::NEG_Y * 10., 0., 2.),
        Vec3::new(20., -20., 0.)
    );
    let slow = displacement(v, Vec3::ZERO, 1., 2.);
    assert!(slow.x > 8. && slow.x < 9.);
}

fn marker_bounds(m: &DataModel, root: InstanceId) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if m.class(id).is_some_and(C::is_base_part) {
            if let Some((p, h)) = purna_renderer::bounds(m, id) {
                min = min.min(p - h);
                max = max.max(p + h);
            }
        } else if matches!(m.class(id), Some(C::Model | C::Folder)) {
            stack.extend_from_slice(m.children(id))
        }
    }
    min.is_finite().then_some((min, max))
}
fn draw_markers(
    m: &DataModel,
    painter: &egui::Painter,
    view: Rect,
    camera: Camera,
    scene: &purna_renderer::Renderer,
    images: &mut Images,
) {
    let vp = camera.matrix(view.aspect_ratio());
    let mut stack = vec![m.service(C::Workspace)];
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(m.children(id));
        let shield = match m.class(id) {
            Some(c) if c.is_part_marker() => {
                if gui::flag(m, id, "Visible", true) {
                    if let Some(part) = m.parent(id) {
                        let (p, q, size) = part_frame(m, part);
                        let center = p + q * Vec3::from(gui::vector(m, id, "Offset"));
                        let half = size.abs() * 0.5;
                        let near = p + q * (q.inverse() * (camera.eye - p)).clamp(-half, half);
                        if gui::flag(m, id, "AlwaysOnTop", true)
                            || !scene.occludes(camera.eye, near.lerp(camera.eye, 0.00001))
                        {
                            markers::paint(
                                m,
                                id,
                                c,
                                markers::Projection {
                                    vp,
                                    view,
                                    center,
                                    q,
                                    size,
                                },
                                painter,
                                images,
                            );
                        }
                    }
                }
                continue;
            }

            Some(C::Highlight) if gui::flag(m, id, "Enabled", true) => false,
            Some(C::ForceField) if gui::flag(m, id, "Visible", true) => true,
            _ => continue,
        };
        let Some(target) = m.parent(id) else { continue };
        let Some((min, max)) = marker_bounds(m, target) else {
            continue;
        };
        let center = (min + max) * 0.5;
        let mut rect = Rect::NOTHING;
        for x in [min.x, max.x] {
            for y in [min.y, max.y] {
                for z in [min.z, max.z] {
                    let p = vp * Vec3::new(x, y, z).extend(1.);
                    if p.w > 0.01 && p.z > 0. && p.z < p.w {
                        rect.extend_with(
                            view.center()
                                + vec2(p.x * view.width(), -p.y * view.height()) * (0.5 / p.w),
                        );
                    }
                }
            }
        }
        if !rect.is_positive() || !rect.intersects(view) {
            continue;
        }
        if shield || gui::choice(m, id, "DepthMode", 0) == 1 {
            let near = camera.eye.clamp(min, max);
            if scene.occludes(camera.eye, near.lerp(center, 0.00001)) {
                continue;
            }
        }
        if shield {
            let r = rect.size().length() * 0.55;
            painter.circle_filled(
                rect.center(),
                r,
                Color32::from_rgba_unmultiplied(56, 165, 255, 30),
            );
            painter.circle_stroke(
                rect.center(),
                r,
                egui::Stroke::new(2.0_f32, Color32::from_rgb(114, 202, 255)),
            );
        } else {
            let fill = color(
                gui::vector(m, id, "FillColor"),
                gui::number(m, id, "FillTransparency", 0.7),
            );
            let outline = color(
                gui::vector(m, id, "OutlineColor"),
                gui::number(m, id, "OutlineTransparency", 0.),
            );
            let width = gui::number(m, id, "LineThickness", 2.).clamp(0., 30.);
            painter.rect_filled(rect, 4., fill);
            painter.rect_stroke(
                rect,
                4.,
                egui::Stroke::new(width, outline),
                egui::StrokeKind::Outside,
            );
        }
    }
}
#[test]
fn highlight_bounds_follow_moving_children() {
    let mut d = DataModel::new();
    let model = d.create(C::Model, d.service(C::Workspace)).unwrap();
    d.create(C::Highlight, model).unwrap();
    assert!(marker_bounds(&d, model).is_none());
    let p = d.create(C::Part, model).unwrap();
    d.set_property(p, "Size", Value::Vector3([2.; 3])).unwrap();
    for x in [1., 5.] {
        d.set_property(p, "Position", Value::Vector3([x, 0., 0.]))
            .unwrap();
        let (min, max) = marker_bounds(&d, model).unwrap();
        assert_eq!((min.x, max.x), (x - 1., x + 1.));
    }
}

#[test]
fn emitter_preview_becomes_world_space_sprites() {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    let part = m.create(C::Part, ws).unwrap();
    m.set_property(part, "Position", Value::Vector3([5., 3., 0.]))
        .unwrap();
    let emitter = m.create(C::ParticleEmitter, part).unwrap();
    m.set_property(emitter, "LightEmission", Value::Number(1.))
        .unwrap();
    let sprites = particle_sprites(&m, &EffectSource::Preview(emitter, 2.), Camera::default());
    assert!(!sprites.is_empty());
    for s in &sprites {
        assert!(Vec3::from_array(s.position).distance(Vec3::new(5., 3., 0.)) < 20.);
        assert_eq!(s.color[3], 0, "fully emissive particles are additive");
    }
    assert!(particle_sprites(&m, &EffectSource::Scene, Camera::default()).is_empty());
}
