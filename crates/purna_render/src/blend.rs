//! Layered clip blending and two-bone IK for imported rigs.
use crate::animation::{clip_weights, rest_pose, sample_clip, skin_pose, Local};
use glam::{Mat4, Quat, Vec3};
use purna_core::anim::Layer;
use purna_core::asset::{Path as Property, Rig};

/// A two-bone chain ending at the named node should reach `target` (unit mesh space).
pub struct Goal<'a> {
    pub bone: &'a str,
    pub target: Vec3,
    pub weight: f32,
}

/// Layers of equal priority are averaged by weight. A higher priority covers lower ones by its
/// total weight, only on the nodes its clips animate.
pub(crate) fn blend(rig: &Rig, layers: &[Layer]) -> Vec<Local> {
    let mut pose = rest_pose(rig);
    let mut order: Vec<&Layer> = layers.iter().filter(|l| l.weight > 0.).collect();
    order.sort_by(|a, b| a.priority.total_cmp(&b.priority));
    for group in order.chunk_by(|a, b| a.priority == b.priority) {
        // Weighted sums per node: translation, rotation, scale and their weights.
        let mut sum = vec![(Vec3::ZERO, [0f32; 4], Vec3::ZERO, [0f32; 3]); pose.len()];
        for layer in group {
            let Some(clip) = rig.clip(&layer.clip) else {
                continue;
            };
            let w = layer.weight;
            for (node, path, value) in sample_clip(clip, layer.time) {
                let Some(s) = sum.get_mut(node) else {
                    continue;
                };
                match path {
                    Property::Translation => {
                        s.0 += value.truncate() * w;
                        s.3[0] += w;
                    }
                    Property::Rotation => {
                        let mut q = value.normalize();
                        let current = glam::Vec4::from(s.1);
                        if current.dot(q) < 0. {
                            q = -q;
                        }
                        s.1 = (current + q * w).to_array();
                        s.3[1] += w;
                    }
                    Property::Scale => {
                        s.2 += value.truncate() * w;
                        s.3[2] += w;
                    }
                }
            }
        }
        for (p, (t, r, s, w)) in pose.iter_mut().zip(sum) {
            if w[0] > 0. {
                p.0 = p.0.lerp(t / w[0], w[0].min(1.));
            }
            if w[1] > 0. {
                let q = Quat::from_array(r).normalize();
                p.1 = p.1.slerp(q, w[1].min(1.));
            }
            if w[2] > 0. {
                p.2 = p.2.lerp(s / w[2], w[2].min(1.));
            }
        }
    }
    pose
}

/// Morph weights of the layers, mixed by the same priority rules as [`blend`].
fn blend_weights(rig: &Rig, layers: &[Layer]) -> Vec<Vec<f32>> {
    let mut order: Vec<&Layer> = layers.iter().filter(|l| l.weight > 0.).collect();
    order.sort_by(|a, b| a.priority.total_cmp(&b.priority));
    rig.morphs
        .iter()
        .map(|morph| {
            let mut out = morph.defaults.clone();
            for group in order.chunk_by(|a, b| a.priority == b.priority) {
                let mut sum = vec![0.; out.len()];
                let mut total = 0.;
                for layer in group {
                    let Some(weights) = clip_weights(rig, morph, &layer.clip, layer.time) else {
                        continue;
                    };
                    for (s, w) in sum.iter_mut().zip(weights) {
                        *s += w * layer.weight;
                    }
                    total += layer.weight;
                }
                if total > 0. {
                    for (o, s) in out.iter_mut().zip(sum) {
                        *o += (s / total - *o) * total.min(1.);
                    }
                }
            }
            out
        })
        .collect()
}

/// World rotations to apply at the root `a` and the middle joint `b` so the end `c` reaches `t`.
pub fn two_bone(a: Vec3, b: Vec3, c: Vec3, t: Vec3) -> (Quat, Quat) {
    let (upper, lower) = (a.distance(b), b.distance(c));
    if upper < 1e-5 || lower < 1e-5 {
        return (Quat::IDENTITY, Quat::IDENTITY);
    }
    let reach = a.distance(t).clamp(
        (upper - lower).abs() + 1e-4,
        (upper + lower - 1e-4).max(1e-4),
    );
    let (u, v) = ((a - b).normalize(), (c - b).normalize());
    // Keep the existing bend direction; a straight limb picks any perpendicular.
    let axis = u
        .cross(v)
        .try_normalize()
        .unwrap_or_else(|| u.any_orthonormal_vector());
    let cosine = (upper * upper + lower * lower - reach * reach) / (2. * upper * lower);
    let wanted = cosine.clamp(-1., 1.).acos();
    let current = u.dot(v).clamp(-1., 1.).acos();
    let mid = Quat::from_axis_angle(axis, wanted - current);
    let end = b + mid * (c - b);
    let root = match ((end - a).try_normalize(), (t - a).try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    };
    (root, mid)
}

fn worlds(rig: &Rig, pose: &[Local]) -> Vec<Mat4> {
    let mut world: Vec<Mat4> = Vec::with_capacity(pose.len());
    for (&(t, r, s), node) in pose.iter().zip(&rig.nodes) {
        let parent = node
            .parent
            .and_then(|p| world.get(p as usize).copied())
            .unwrap_or(Mat4::IDENTITY);
        world.push(parent * Mat4::from_scale_rotation_translation(s, r, t));
    }
    world
}

/// Bend the chains in `pose`. Goals are given in the space `normalize * world` maps into.
pub(crate) fn solve(rig: &Rig, pose: &mut [Local], goals: &[Goal<'_>]) {
    let normalize = Mat4::from_cols_array_2d(&rig.normalize);
    for goal in goals {
        let Some(end) = rig.nodes.iter().position(|n| n.name == goal.bone) else {
            continue;
        };
        let Some(mid) = rig.nodes[end].parent.map(|p| p as usize) else {
            continue;
        };
        let Some(root) = rig.nodes[mid].parent.map(|p| p as usize) else {
            continue;
        };
        let world = worlds(rig, pose);
        let at = |i: usize| world[i].w_axis.truncate();
        let target = normalize.inverse().transform_point3(goal.target);
        if !target.is_finite() {
            continue;
        }
        let (a, b) = two_bone(at(root), at(mid), at(end), target);
        let rotation = |i: usize| world[i].to_scale_rotation_translation().1;
        let above = rig.nodes[root]
            .parent
            .map_or(Quat::IDENTITY, |p| rotation(p as usize));
        let root_world = a * rotation(root);
        let mid_world = a * b * rotation(mid);
        let weight = goal.weight.clamp(0., 1.);
        let local_root = (above.inverse() * root_world).normalize();
        let local_mid = (root_world.inverse() * mid_world).normalize();
        pose[root].1 = pose[root].1.slerp(local_root, weight);
        pose[mid].1 = pose[mid].1.slerp(local_mid, weight);
    }
}

/// Unit-space MeshPart vertices for blended layers plus IK goals.
pub fn pose_blended(rig: &Rig, layers: &[Layer], goals: &[Goal<'_>]) -> Option<Vec<[f32; 3]>> {
    let mut pose = blend(rig, layers);
    solve(rig, &mut pose, goals);
    let points = skin_pose(
        rig,
        pose,
        &blend_weights(rig, layers),
        Mat4::from_cols_array_2d(&rig.normalize),
    );
    points
        .iter()
        .all(|p| p.is_finite())
        .then(|| points.into_iter().map(|p| p.to_array()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use purna_core::asset::{Channel, Clip, Interpolation, RigNode};

    fn node(name: &str, parent: Option<u32>, translation: [f32; 3]) -> RigNode {
        RigNode {
            name: name.into(),
            parent,
            translation,
            rotation: [0., 0., 0., 1.],
            scale: [1.; 3],
        }
    }
    fn slide(name: &str, x: f32) -> Clip {
        Clip {
            name: name.into(),
            duration: 1.,
            channels: vec![Channel {
                node: 0,
                path: Property::Translation,
                interpolation: Interpolation::Linear,
                times: vec![0.],
                values: vec![[x, 0., 0., 0.]],
            }],
        }
    }
    fn rig() -> Rig {
        Rig {
            morphs: vec![],
            nodes: vec![
                node("Hip", None, [0., 2., 0.]),
                node("Knee", Some(0), [0., -1., 0.1]),
                node("Foot", Some(1), [0., -1., -0.1]),
            ],
            joints: vec![],
            clips: vec![slide("Walk", 2.), slide("Run", 6.), slide("Wave", 10.)],
            corners: vec![],
            normalize: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
    fn layer(clip: &str, weight: f32, priority: f64) -> Layer {
        Layer {
            priority,
            weight,
            time: 0.,
            clip: clip.into(),
        }
    }
    #[test]
    fn weights_mix_and_priority_covers() {
        let rig = rig();
        let x = |layers: &[Layer]| blend(&rig, layers)[0].0.x;
        let walk_run = [layer("Walk", 0.75, 1.), layer("Run", 0.25, 1.)];
        assert!((x(&walk_run) - 3.).abs() < 1e-4);
        assert!((x(&[layer("Walk", 1., 1.), layer("Wave", 1., 2.)]) - 10.).abs() < 1e-4);
        assert!((x(&[layer("Walk", 1., 1.), layer("Wave", 0.5, 2.)]) - 6.).abs() < 1e-4);
    }
    #[test]
    fn two_bone_reaches_the_target() {
        let rig = rig();
        for target in [Vec3::new(0., 0.5, -0.5), Vec3::new(0.8, 0.8, 0.2)] {
            let mut pose = rest_pose(&rig);
            let goal = Goal {
                bone: "Foot",
                target,
                weight: 1.,
            };
            solve(&rig, &mut pose, &[goal]);
            let foot = worlds(&rig, &pose)[2].w_axis.truncate();
            assert!(foot.distance(target) < 0.01, "{foot} {target}");
        }
    }
}
