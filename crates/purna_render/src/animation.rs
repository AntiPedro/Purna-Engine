//! Bounded first-clip playback for a single skinned triangle primitive.
use crate::clips::{self, Channel, Clip, Skin};
use glam::{Mat4, Quat, Vec3, Vec4};
use gltf::animation::{Interpolation, Property};
use std::path::Path;

#[derive(Clone, Copy)]
struct Trs {
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
}
pub struct Animation {
    rest: Vec<Trs>,
    order: Vec<(usize, Option<usize>)>,
    clip: Clip,
    skin: Skin,
    normalize: Mat4,
    pub size: [f32; 3],
    pub vertices: Vec<[f32; 3]>,
    /// Raw position, joint indices and weights as three vec4s per triangle corner.
    pub influences: Vec<[[f32; 4]; 3]>,
}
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
    if channel.property == Property::Rotation {
        let q = |i| Quat::from_array(value(i).to_array()).normalize();
        return Vec4::from(q(a).slerp(q(b), u).to_array());
    }
    value(a).lerp(value(b), u)
}
impl Animation {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.is_file() || path.metadata().map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
            return Err("Expected a glTF file up to 16 MiB".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let root = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let (file, buffers) = crate::import::buffers(&bytes, root)?;
        if file.nodes().len() > 4096 || file.skins().len() != 1 {
            return Err("Expected one skin and at most 4096 nodes".into());
        }
        let (mut skins, clips) = clips::read(&bytes, root)?;
        let skin = skins.pop().ok_or("Missing skin")?;
        let clip = clips.into_iter().next().ok_or("Missing clip")?;
        if skin.joints.is_empty() || skin.joints.len() > 256 || clip.channels.is_empty() {
            return Err("Expected a transform clip and 1..256 joints".into());
        }
        let mut rest = vec![];
        let mut parents = vec![None; file.nodes().len()];
        for node in file.nodes() {
            let (t, r, s) = node.transform().decomposed();
            rest.push(Trs {
                translation: t.into(),
                rotation: Quat::from_array(r).normalize(),
                scale: s.into(),
            });
            for child in node.children() {
                if parents[child.index()].replace(node.index()).is_some() {
                    return Err("Multiple parents".into());
                }
            }
        }
        let mut order = vec![];
        let mut stack: Vec<_> = file
            .nodes()
            .filter(|n| parents[n.index()].is_none())
            .collect();
        while let Some(node) = stack.pop() {
            order.push((node.index(), parents[node.index()]));
            stack.extend(node.children());
        }
        if order.len() != rest.len() {
            return Err("Cycle in node hierarchy".into());
        }
        let mut meshes = file
            .nodes()
            .filter(|n| n.skin().is_some())
            .filter_map(|n| n.mesh());
        let mesh = meshes.next().ok_or("Missing skinned mesh")?;
        if meshes.next().is_some() || mesh.primitives().len() != 1 {
            return Err("Preview supports one skinned primitive".into());
        }
        let prim = mesh.primitives().next().ok_or("No triangles")?;
        if prim.mode() != gltf::mesh::Mode::Triangles
            || prim.get(&gltf::Semantic::Joints(1)).is_some()
        {
            return Err("Expected triangles with up to four influences".into());
        }
        let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let pos = reader.read_positions().ok_or("Missing positions")?;
        let joints = reader
            .read_joints(0)
            .ok_or("Missing joint indices")?
            .into_u16();
        let weights = reader.read_weights(0).ok_or("Missing weights")?.into_f32();
        if pos.len() > 300000 || pos.len() != weights.len() || pos.len() != joints.len() {
            return Err("Invalid vertex counts".into());
        }
        let mut data = Vec::new();
        for ((p, j), w) in pos.zip(joints).zip(weights) {
            let sum = w.iter().sum::<f32>();
            if !sum.is_finite()
                || sum <= 0.
                || w.iter().any(|x| *x < 0.)
                || j.iter().any(|i| usize::from(*i) >= skin.joints.len())
                || !Vec3::from(p).is_finite()
            {
                return Err("Invalid joint influences".into());
            }
            data.push([[p[0], p[1], p[2], 1.], j.map(f32::from), w.map(|x| x / sum)]);
        }
        let influences = if let Some(indices) = reader.read_indices() {
            indices
                .into_u32()
                .take(300001)
                .map(|i| data.get(i as usize).copied().ok_or("Bad triangle index"))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            data
        };
        if influences.is_empty() || influences.len() > 300000 || !influences.len().is_multiple_of(3)
        {
            return Err("Invalid triangle count".into());
        }
        let mut out = Self {
            rest,
            order,
            clip,
            skin,
            normalize: Mat4::IDENTITY,
            size: [1.; 3],
            vertices: vec![],
            influences,
        };
        let pose = out.palette(0.)?;
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for [p, j, w] in &out.influences {
            let mut point = Vec3::ZERO;
            for i in 0..4 {
                point += (pose[j[i] as usize] * Vec4::from(*p)).truncate() * w[i];
            }
            if !point.is_finite() {
                return Err("Invalid bind pose".into());
            }
            lo = lo.min(point);
            hi = hi.max(point);
            out.vertices.push(point.to_array());
        }
        let span = (hi - lo).max_element();
        if !(1e-6..1e10).contains(&span) {
            return Err("Invalid skinned bounds".into());
        }
        out.size = [5.; 3];
        out.normalize =
            Mat4::from_scale(Vec3::splat(1. / span)) * Mat4::from_translation(-(lo + hi) * 0.5);
        for p in &mut out.vertices {
            *p = out.normalize.transform_point3((*p).into()).to_array();
        }
        Ok(out)
    }
    /// Symmetric bound of every posed vertex over the clip, in normalized local space.
    ///
    /// A skinned point is a weighted average of the joint-transformed point, so the union of the
    /// transformed per-joint boxes contains it. Poses are sampled 240 times with 2 % slack.
    pub fn half_extent(&self) -> Result<Vec3, String> {
        let mut boxes = vec![None::<(Vec3, Vec3)>; self.skin.joints.len()];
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
        for step in 0..SAMPLES {
            let pose = self.palette(self.clip.duration * step as f32 / SAMPLES as f32)?;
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
        let t = if self.clip.duration > 0. {
            seconds.rem_euclid(self.clip.duration)
        } else {
            0.
        };
        let mut local = self.rest.clone();
        for channel in &self.clip.channels {
            let v = sample(channel, t);
            let node = &mut local[channel.node];
            match channel.property {
                Property::Translation => node.translation = v.truncate(),
                Property::Rotation => node.rotation = Quat::from_array(v.normalize().to_array()),
                Property::Scale => node.scale = v.truncate(),
                Property::MorphTargetWeights => {}
            }
        }
        let mut world = vec![Mat4::IDENTITY; local.len()];
        for &(i, parent) in &self.order {
            let n = local[i];
            world[i] = parent.map_or(Mat4::IDENTITY, |p| world[p])
                * Mat4::from_scale_rotation_translation(n.scale, n.rotation, n.translation);
        }
        self.skin
            .joints
            .iter()
            .zip(&self.skin.inverse_bind)
            .map(|(&i, bind)| {
                let m = self.normalize * world[i] * Mat4::from_cols_array_2d(bind);
                m.is_finite()
                    .then_some(m)
                    .ok_or_else(|| "Non-finite joint transform".into())
            })
            .collect()
    }
}
#[test]
fn step_linear_and_cubic() {
    let mut channel = Channel {
        node: 0,
        property: Property::Translation,
        interpolation: Interpolation::Step,
        times: vec![1., 3.],
        values: vec![[0.; 4], [2.; 4]],
    };
    assert_eq!(sample(&channel, 2.).x, 0.);
    channel.interpolation = Interpolation::Linear;
    assert_eq!(sample(&channel, 2.).x, 1.);
    channel.interpolation = Interpolation::CubicSpline;
    channel.values = vec![[0.; 4], [0.; 4], [1.; 4], [0.; 4], [2.; 4], [0.; 4]];
    assert_eq!(sample(&channel, 2.).x, 1.25);
    assert_eq!(sample(&channel, 4.).x, 2.);
}
#[test]
fn joint_motion_inherits_parent_and_loops() {
    let anim = Animation::load(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/hinge.gltf"
    )))
    .unwrap();
    let initial = anim.palette(0.).unwrap();
    let bent = anim.palette(1.).unwrap();
    assert_eq!(initial, anim.palette(2.).unwrap());
    assert!(initial[1]
        .transform_point3(Vec3::Y)
        .abs_diff_eq(Vec3::Y * 0.5, 1e-5));
    assert!(bent[1]
        .transform_point3(Vec3::Y)
        .abs_diff_eq(Vec3::X * (-0.45), 1e-5));
}
