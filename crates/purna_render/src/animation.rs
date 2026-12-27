//! Skeletal playback of an imported [`Rig`]: joint palettes and CPU skinning.
use glam::{Mat4, Quat, Vec3, Vec4};
use purna_core::asset::{
    Channel, Clip, Influence, Interpolation, Morph, MorphTrack, Path as Property, Rig,
};
use std::{borrow::Cow, path::Path};

fn sample(channel: &Channel, t: f32) -> Vec4 {
    let upper = channel.times.partition_point(|&time| time <= t);
    let a = upper.saturating_sub(1);
    let b = upper.min(channel.times.len() - 1);
    let key = |i: usize| Vec4::from(channel.values[i]);
    let cubic = channel.interpolation == Interpolation::CubicSpline;
    let value = |i| if cubic { key(3 * i + 1) } else { key(i) };
    if a == b || channel.interpolation == Interpolation::Step {
        return value(a);
    }
    let dt = channel.times[b] - channel.times[a];
    let u = (t - channel.times[a]) / dt;
    if cubic {
        let v = 1. - u;
        return value(a) * (v * v * (1. + 2. * u))
            + value(b) * (u * u * (1. + 2. * v))
            + dt * u * v * (v * key(3 * a + 2) - u * key(3 * b));
    }
    if channel.path == Property::Rotation {
        let q = |i| Quat::from_array(value(i).to_array()).normalize();
        return Vec4::from(q(a).slerp(q(b), u).to_array());
    }
    value(a).lerp(value(b), u)
}

/// Local translation, rotation and scale of one node.
pub(crate) type Local = (Vec3, Quat, Vec3);

pub(crate) fn rest_pose(rig: &Rig) -> Vec<Local> {
    rig.nodes
        .iter()
        .map(|n| {
            (
                Vec3::from(n.translation),
                Quat::from_array(n.rotation).normalize(),
                Vec3::from(n.scale),
            )
        })
        .collect()
}

fn wrap(clip: &Clip, seconds: f32) -> f32 {
    if clip.duration > 0. && seconds.is_finite() {
        if seconds == clip.duration {
            seconds
        } else {
            seconds.rem_euclid(clip.duration)
        }
    } else {
        0.
    }
}

/// Weights of a track at time `t`; `targets` scalars per key.
fn sample_weights(track: &MorphTrack, targets: usize, t: f32) -> Vec<f32> {
    let upper = track.times.partition_point(|&time| time <= t);
    let a = upper.saturating_sub(1);
    let b = upper.min(track.times.len() - 1);
    let cubic = track.interpolation == Interpolation::CubicSpline;
    // `part` is 0 in-tangent, 1 value, 2 out-tangent for cubic splines.
    let key = |i: usize, part: usize, j: usize| {
        let at = if cubic { 3 * i + part } else { i };
        track.values[at * targets + j]
    };
    (0..targets)
        .map(|j| {
            if a == b || track.interpolation == Interpolation::Step {
                return key(a, 1, j);
            }
            let dt = track.times[b] - track.times[a];
            let u = (t - track.times[a]) / dt;
            if !cubic {
                return key(a, 1, j) + (key(b, 1, j) - key(a, 1, j)) * u;
            }
            let v = 1. - u;
            key(a, 1, j) * (v * v * (1. + 2. * u))
                + key(b, 1, j) * (u * u * (1. + 2. * v))
                + dt * u * v * (v * key(a, 2, j) - u * key(b, 0, j))
        })
        .collect()
}

/// Weights of one morph in a named clip, or `None` if the clip leaves it alone.
pub(crate) fn clip_weights(rig: &Rig, morph: &Morph, clip: &str, seconds: f32) -> Option<Vec<f32>> {
    let track = morph.tracks.iter().find(|t| t.clip == clip)?;
    let t = wrap(rig.clip(clip)?, seconds);
    Some(sample_weights(track, morph.defaults.len(), t))
}

/// Offsets the corners from their baked default shape to the given weights.
fn apply_morphs<'a>(rig: &'a Rig, weights: &[Vec<f32>]) -> Cow<'a, [Influence]> {
    if weights
        .iter()
        .zip(&rig.morphs)
        .all(|(w, m)| *w == m.defaults)
    {
        return Cow::Borrowed(&rig.corners);
    }
    let mut corners = rig.corners.clone();
    for (morph, weights) in rig.morphs.iter().zip(weights) {
        for ((delta, &weight), &default) in morph.deltas.iter().zip(weights).zip(&morph.defaults) {
            let change = weight - default;
            if change == 0. {
                continue;
            }
            for (corner, offset) in corners[morph.first as usize..].iter_mut().zip(delta) {
                for (p, d) in corner.position.iter_mut().zip(offset) {
                    *p += d * change;
                }
            }
        }
    }
    Cow::Owned(corners)
}

/// The animated (node, property, value) triples of a clip. `seconds` wraps around.
pub(crate) fn sample_clip(
    clip: &Clip,
    seconds: f32,
) -> impl Iterator<Item = (usize, Property, Vec4)> + '_ {
    let t = wrap(clip, seconds);
    clip.channels
        .iter()
        .map(move |c| (c.node as usize, c.path, sample(c, t)))
}

/// `normalize * world(joint) * inverse_bind` for every joint of a local pose.
fn palette_of(rig: &Rig, local: Vec<Local>, normalize: Mat4) -> Vec<Mat4> {
    // Parents always precede their children.
    let mut world: Vec<Mat4> = Vec::with_capacity(local.len());
    for ((t, r, s), node) in local.into_iter().zip(&rig.nodes) {
        let parent = node
            .parent
            .and_then(|p| world.get(p as usize).copied())
            .unwrap_or(Mat4::IDENTITY);
        world.push(parent * Mat4::from_scale_rotation_translation(s, r, t));
    }
    rig.joints
        .iter()
        .map(|j| normalize * world[j.node as usize] * Mat4::from_cols_array_2d(&j.inverse_bind))
        .collect()
}

/// Without a clip this is the rest pose.
fn joint_matrices(rig: &Rig, clip: Option<&Clip>, seconds: f32, normalize: Mat4) -> Vec<Mat4> {
    let mut local = rest_pose(rig);
    if let Some(clip) = clip {
        for (node, path, v) in sample_clip(clip, seconds) {
            let Some(node) = local.get_mut(node) else {
                continue;
            };
            match path {
                Property::Translation => node.0 = v.truncate(),
                Property::Rotation => node.1 = Quat::from_array(v.normalize().to_array()),
                Property::Scale => node.2 = v.truncate(),
            }
        }
    }
    palette_of(rig, local, normalize)
}

fn skin(corners: &[Influence], palette: &[Mat4]) -> Vec<Vec3> {
    crate::map_vertices(corners, |c| {
        let p = Vec3::from(c.position);
        (0..4).fold(Vec3::ZERO, |sum, i| {
            if c.weights[i] == 0. {
                return sum;
            }
            sum + palette[usize::from(c.joints[i])].transform_point3(p) * c.weights[i]
        })
    })
}

/// Skins every corner on the CPU.
pub(crate) fn deform(rig: &Rig, clip: Option<&Clip>, seconds: f32, normalize: Mat4) -> Vec<Vec3> {
    let weights: Vec<_> = rig
        .morphs
        .iter()
        .map(|m| {
            clip.and_then(|c| clip_weights(rig, m, &c.name, seconds))
                .unwrap_or_else(|| m.defaults.clone())
        })
        .collect();
    skin(
        &apply_morphs(rig, &weights),
        &joint_matrices(rig, clip, seconds, normalize),
    )
}

pub(crate) fn skin_pose(
    rig: &Rig,
    local: Vec<Local>,
    weights: &[Vec<f32>],
    normalize: Mat4,
) -> Vec<Vec3> {
    skin(
        &apply_morphs(rig, weights),
        &palette_of(rig, local, normalize),
    )
}

/// Unit-space MeshPart vertices at a moment of a named clip.
pub fn pose(rig: &Rig, clip: &str, seconds: f32) -> Option<Vec<[f32; 3]>> {
    let clip = rig.clip(clip)?;
    let points = deform(
        rig,
        Some(clip),
        seconds,
        Mat4::from_cols_array_2d(&rig.normalize),
    );
    points
        .iter()
        .all(|p| p.is_finite())
        .then(|| points.into_iter().map(|p| p.to_array()).collect())
}

/// The first clip of a skinned file, in the form the GPU skinning pass takes.
pub struct Animation {
    rig: Rig,
    pub size: [f32; 3],
    pub vertices: Vec<[f32; 3]>,
    /// Raw position, joint indices and weights as three vec4s per triangle corner.
    pub influences: Vec<[[f32; 4]; 3]>,
}

impl Animation {
    pub fn load(path: &Path) -> Result<Self, String> {
        let model = crate::import::load(path)?;
        let rig = model.asset.rig.ok_or("Missing skin")?;
        if rig.clips.is_empty() || rig.joints.len() > 256 {
            return Err("Expected a transform clip and at most 256 joints".into());
        }
        let influences = rig
            .corners
            .iter()
            .map(|c| {
                let [x, y, z] = c.position;
                [[x, y, z, 1.], c.joints.map(f32::from), c.weights]
            })
            .collect();
        let mut out = Self {
            rig,
            size: model.size,
            vertices: vec![],
            influences,
        };
        out.vertices = pose(&out.rig, &out.rig.clips[0].name, 0.).ok_or("Invalid bind pose")?;
        Ok(out)
    }

    /// Symmetric bound of every posed vertex over the clip, in normalized local space.
    ///
    /// A skinned point is a weighted average of the joint-transformed point, so the union of the
    /// transformed per-joint boxes contains it. Poses are sampled 240 times with 2 % slack.
    pub fn half_extent(&self) -> Result<Vec3, String> {
        let mut boxes = vec![None::<(Vec3, Vec3)>; self.rig.joints.len()];
        for [p, joints, weights] in &self.influences {
            let p = Vec4::from(*p).truncate();
            for i in 0..4 {
                if weights[i] > 0. {
                    let b = boxes[joints[i] as usize].get_or_insert((p, p));
                    *b = (b.0.min(p), b.1.max(p));
                }
            }
        }
        let mut half = Vec3::ZERO;
        const SAMPLES: u32 = 240;
        let duration = self.rig.clips[0].duration;
        for step in 0..SAMPLES {
            let pose = self.palette(duration * step as f32 / SAMPLES as f32)?;
            for (m, b) in pose.iter().zip(&boxes) {
                let Some((lo, hi)) = b else { continue };
                for corner in 0..8 {
                    let pick = |axis: usize| {
                        if corner >> axis & 1 == 0 {
                            lo[axis]
                        } else {
                            hi[axis]
                        }
                    };
                    let point = m.transform_point3(Vec3::new(pick(0), pick(1), pick(2)));
                    half = half.max(point.abs());
                }
            }
        }
        Ok(half * 1.02)
    }

    pub fn palette(&self, seconds: f32) -> Result<Vec<Mat4>, String> {
        if !seconds.is_finite() {
            return Err("Invalid clip time".into());
        }
        let matrices = joint_matrices(
            &self.rig,
            self.rig.clips.first(),
            seconds,
            Mat4::from_cols_array_2d(&self.rig.normalize),
        );
        if matrices.iter().any(|m| !m.is_finite()) {
            return Err("Invalid pose".into());
        }
        Ok(matrices)
    }
}

#[test]
fn hinge_rig_poses_and_bends() {
    let model = crate::import::load(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/hinge.gltf"
    )))
    .unwrap();
    let rig = model.asset.rig.clone().unwrap();
    assert_eq!(rig.corners.len(), model.vertices.len());
    assert!(model.asset.validate(model.vertices.len()));
    let name = rig.clips[0].name.clone();
    let start = pose(&rig, &name, 0.).unwrap();
    let later = pose(&rig, &name, rig.clips[0].duration * 0.5).unwrap();
    assert_ne!(start, later);
    let end = pose(&rig, &name, rig.clips[0].duration).unwrap();
    let near_end = pose(&rig, &name, rig.clips[0].duration - 0.00001).unwrap();
    assert!(end
        .iter()
        .zip(near_end)
        .all(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(b)) < 0.001));
    assert!(pose(&rig, "no such clip", 0.).is_none());
}
