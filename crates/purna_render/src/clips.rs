// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Import only. Node IDs are glTF indices, not instances or a live rig.
use gltf::animation::{util::ReadOutputs, Interpolation, Property};
use std::path::Path;
pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<[[f32; 4]; 4]>,
}
pub struct Channel {
    pub node: usize,
    pub property: Property,
    pub interpolation: Interpolation,
    pub times: Vec<f32>,
    pub values: Vec<[f32; 4]>,
}
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<Channel>,
    pub weights: Vec<WeightChannel>,
}
/// Morph target weights of a node, flattened in file order.
pub struct WeightChannel {
    pub node: usize,
    pub interpolation: Interpolation,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}
pub fn read(bytes: &[u8], root: &Path) -> Result<(Vec<Skin>, Vec<Clip>), String> {
    let (file, buffers) = super::import::buffers(bytes, root)?;
    let data = |b: gltf::Buffer<'_>| buffers.get(b.index()).map(Vec::as_slice);
    let mut skins = vec![];
    let mut clips = vec![];
    let mut budget = 1_000_000usize;
    for skin in file.skins() {
        let joints = skin.joints().map(|j| j.index()).collect::<Vec<_>>();
        budget = budget.checked_sub(joints.len()).ok_or("joint limit")?;
        let inverse_bind: Vec<_> = match skin.reader(data).read_inverse_bind_matrices() {
            Some(m) if m.len() == joints.len() => m.collect(),
            None if skin.inverse_bind_matrices().is_none() => {
                vec![glam::Mat4::IDENTITY.to_cols_array_2d(); joints.len()]
            }
            _ => return Err("invalid inverse binds".into()),
        };
        skins.push(Skin {
            joints,
            inverse_bind,
        })
    }
    for anim in file.animations() {
        let mut clip = Clip {
            name: anim.name().unwrap_or("Animation").to_string(),
            duration: 0.,
            channels: vec![],
            weights: vec![],
        };
        for ch in anim.channels() {
            let property = ch.target().property();
            let reader = ch.reader(data);
            let interpolation = ch.sampler().interpolation();
            let count = ch.sampler().output().count();
            budget = budget.checked_sub(count).ok_or("clip limit")?;
            let inputs = reader.read_inputs().ok_or("missing timestamps")?;
            let keys = inputs.len()
                * (if interpolation == Interpolation::CubicSpline {
                    3
                } else {
                    1
                });
            // Weight outputs hold one scalar per target for every key.
            let valid = if property == Property::MorphTargetWeights {
                keys > 0 && count % keys == 0
            } else {
                keys == count
            };
            if !valid {
                return Err("invalid key count".into());
            }
            let times: Vec<_> = inputs.collect();
            if times.is_empty()
                || times.iter().any(|v| !v.is_finite() || *v < 0.)
                || times.windows(2).any(|w| w[0] >= w[1])
            {
                return Err("invalid timestamps".into());
            }
            if property == Property::MorphTargetWeights {
                let Some(ReadOutputs::MorphTargetWeights(v)) = reader.read_outputs() else {
                    return Err("missing keys".into());
                };
                let values: Vec<f32> = v.into_f32().collect();
                if values.iter().any(|v| !v.is_finite()) {
                    return Err("invalid key".into());
                }
                clip.duration = clip.duration.max(*times.last().unwrap());
                clip.weights.push(WeightChannel {
                    node: ch.target().node().index(),
                    interpolation,
                    times,
                    values,
                });
                continue;
            }
            let values: Vec<_> = match reader.read_outputs() {
                Some(ReadOutputs::Translations(v) | ReadOutputs::Scales(v)) => {
                    v.map(|[x, y, z]| [x, y, z, 0.]).collect()
                }
                Some(ReadOutputs::Rotations(v)) => v.into_f32().collect(),
                _ => return Err("missing keys".into()),
            };
            if values.iter().flatten().any(|v| !v.is_finite()) {
                return Err("invalid key".into());
            }
            clip.duration = clip.duration.max(*times.last().unwrap());
            clip.channels.push(Channel {
                node: ch.target().node().index(),
                property,
                interpolation,
                times,
                values,
            });
        }
        clips.push(clip)
    }
    Ok((skins, clips))
}
#[test]
fn skin_clip() {
    let sample=br#"{"asset":{"version":"2.0"},"nodes":[{}],"skins":[{"joints":[0]}],"buffers":[{"byteLength":16,"uri":"data:application/octet-stream;base64,AACAPwAAAEAAAEBAAACAQA=="}],"bufferViews":[{"buffer":0,"byteLength":16}],"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"SCALAR","min":[1],"max":[1]},{"bufferView":0,"byteOffset":4,"componentType":5126,"count":1,"type":"VEC3"}],"animations":[{"name":"Lift","channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}],"samplers":[{"input":0,"output":1}]}]}"#;
    let (s, c) = read(sample, Path::new(".")).unwrap();
    assert_eq!(s[0].joints, [0]);
    assert_eq!(c[0].duration, 1.);
    assert_eq!(c[0].channels[0].values[0], [2., 3., 4., 0.]);
}
