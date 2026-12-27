//! Data an imported model carries next to its triangles: texture coordinates, material ranges and
//! embedded images. It belongs to a MeshPart and is saved with the project.
use std::sync::Arc;

/// Most images one model may embed.
pub const MAX_TEXTURES: usize = 32;
/// Most encoded image bytes one model may embed.
pub const MAX_TEXTURE_BYTES: usize = 32 << 20;

/// Affine texture coordinate transform, two rows: `u' = a u + b v + c`.
pub type UvTransform = [[f32; 3]; 2];
pub const UV_IDENTITY: UvTransform = [[1., 0., 0.], [0., 1., 0.]];

/// One transform per material map, applied to the stored texture coordinates.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct UvTransforms {
    pub color: UvTransform,
    pub normal: UvTransform,
    pub metallic_roughness: UvTransform,
    pub emissive: UvTransform,
    pub occlusion: UvTransform,
}

impl Default for UvTransforms {
    fn default() -> Self {
        Self {
            color: UV_IDENTITY,
            normal: UV_IDENTITY,
            metallic_roughness: UV_IDENTITY,
            emissive: UV_IDENTITY,
            occlusion: UV_IDENTITY,
        }
    }
}

impl UvTransforms {
    pub fn maps(&self) -> [UvTransform; 5] {
        [
            self.color,
            self.normal,
            self.metallic_roughness,
            self.emissive,
            self.occlusion,
        ]
    }
}

fn one() -> f32 {
    1.
}
fn is_one(v: &f32) -> bool {
    *v == 1.
}
fn is_black(v: &[f32; 3]) -> bool {
    *v == [0.; 3]
}

/// A run of vertices drawn with one source material.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Section {
    pub start: u32,
    pub count: u32,
    /// sRGB base colour and alpha, multiplied with the MeshPart colour.
    pub color: [f32; 4],
    /// Index into [`MeshAsset::textures`].
    pub texture: Option<u32>,
    #[serde(default)]
    pub normal_texture: Option<u32>,
    #[serde(default)]
    pub metallic_roughness_texture: Option<u32>,
    pub metallic: f32,
    pub roughness: f32,
    /// Linear RGB light the surface gives off; may exceed one.
    #[serde(default, skip_serializing_if = "is_black")]
    pub emissive: [f32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emissive_texture: Option<u32>,
    /// Ambient occlusion in the red channel; dims indirect light only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occlusion_texture: Option<u32>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub occlusion_strength: f32,
    /// Multiplies the tangent-space X and Y of the normal map.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub normal_scale: f32,
    /// Absent when every map uses the stored coordinates as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uv_transforms: Option<UvTransforms>,
}

impl Default for Section {
    fn default() -> Self {
        Self {
            start: 0,
            count: 0,
            color: [1.; 4],
            texture: None,
            normal_texture: None,
            metallic_roughness_texture: None,
            metallic: 0.,
            roughness: 0.8,
            emissive: [0.; 3],
            emissive_texture: None,
            occlusion_texture: None,
            occlusion_strength: 1.,
            normal_scale: 1.,
            uv_transforms: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MeshAsset {
    /// One per geometry vertex, or empty. Origin at the top left of the image.
    pub uvs: Vec<[f32; 2]>,
    pub sections: Vec<Section>,
    /// Encoded PNG or JPEG files.
    #[serde(with = "base64_images")]
    pub textures: Vec<Arc<Vec<u8>>>,
    /// Skeleton and clips of an animated model.
    pub rig: Option<Rig>,
}

/// Most joints and nodes a rig may have.
pub const MAX_JOINTS: usize = 1024;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RigNode {
    /// glTF node name, used to address IK chains.
    #[serde(default)]
    pub name: String,
    /// Always a lower index than the node itself.
    pub parent: Option<u32>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Joint {
    pub node: u32,
    /// Column-major.
    pub inverse_bind: [[f32; 4]; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Path {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Interpolation {
    Linear,
    Step,
    CubicSpline,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Channel {
    pub node: u32,
    pub path: Path,
    pub interpolation: Interpolation,
    pub times: Vec<f32>,
    /// One per time, or three (in-tangent, value, out-tangent) for cubic splines.
    pub values: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<Channel>,
}

/// One triangle corner before skinning.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Influence {
    pub position: [f32; 3],
    pub joints: [u16; 4],
    /// Sums to one.
    pub weights: [f32; 4],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rig {
    pub nodes: Vec<RigNode>,
    pub joints: Vec<Joint>,
    pub clips: Vec<Clip>,
    /// One per geometry vertex.
    pub corners: Vec<Influence>,
    /// Maps model space into the unit space of the MeshPart geometry (column-major).
    pub normalize: [[f32; 4]; 4],
    /// Animated morph targets; absent in older projects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub morphs: Vec<Morph>,
}

/// Morph targets of one corner range whose weights are animated.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Morph {
    pub first: u32,
    /// Weights already baked into the corner positions, one per target.
    pub defaults: Vec<f32>,
    /// Position offsets: one list per target, one offset per corner of the range.
    pub deltas: Vec<Vec<[f32; 3]>>,
    pub tracks: Vec<MorphTrack>,
}

/// Keyframed weights of a morph in one clip.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MorphTrack {
    pub clip: String,
    pub interpolation: Interpolation,
    pub times: Vec<f32>,
    /// One weight per target per time (three times as many for cubic splines).
    pub values: Vec<f32>,
}

impl Morph {
    fn validate(&self, vertices: usize) -> bool {
        let targets = self.defaults.len();
        let count = self.deltas.first().map_or(0, Vec::len);
        targets > 0
            && self.deltas.len() == targets
            && (self.first as usize)
                .checked_add(count)
                .is_some_and(|end| end <= vertices)
            && self.defaults.iter().all(|v| v.is_finite())
            && self
                .deltas
                .iter()
                .all(|d| d.len() == count && d.iter().flatten().all(|v| v.is_finite()))
            && self.tracks.iter().all(|t| {
                let per = if t.interpolation == Interpolation::CubicSpline {
                    3
                } else {
                    1
                };
                !t.times.is_empty()
                    && t.values.len() == t.times.len() * per * targets
                    && t.times.iter().chain(&t.values).all(|v| v.is_finite())
            })
    }
}

impl Rig {
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }

    fn validate(&self, vertices: usize) -> bool {
        let nodes = self.nodes.len();
        let channel = |c: &Channel| {
            let per = if c.interpolation == Interpolation::CubicSpline {
                3
            } else {
                1
            };
            (c.node as usize) < nodes
                && !c.times.is_empty()
                && c.values.len() == c.times.len() * per
                && c.times.iter().all(|t| t.is_finite())
                && c.values.iter().flatten().all(|v| v.is_finite())
        };
        self.morphs.iter().all(|m| m.validate(vertices))
            && self.corners.len() == vertices
            && !self.joints.is_empty()
            && self.joints.len() <= MAX_JOINTS
            && nodes <= 4096
            && self
                .nodes
                .iter()
                .enumerate()
                .all(|(i, n)| n.parent.is_none_or(|p| (p as usize) < i))
            && self.joints.iter().all(|j| {
                (j.node as usize) < nodes && j.inverse_bind.iter().flatten().all(|v| v.is_finite())
            })
            && self.corners.iter().all(|c| {
                c.joints.iter().all(|&j| usize::from(j) < self.joints.len())
                    && c.position.iter().chain(&c.weights).all(|v| v.is_finite())
            })
            && self.clips.len() <= 256
            && self
                .clips
                .iter()
                .all(|c| c.duration.is_finite() && c.channels.iter().all(channel))
    }
}

impl MeshAsset {
    /// Whether the asset is consistent with a geometry of `vertices` corners.
    pub fn validate(&self, vertices: usize) -> bool {
        let range = |s: &Section| {
            (s.start as usize)
                .checked_add(s.count as usize)
                .is_some_and(|end| end <= vertices)
                && [
                    s.texture,
                    s.normal_texture,
                    s.metallic_roughness_texture,
                    s.emissive_texture,
                    s.occlusion_texture,
                ]
                .into_iter()
                .flatten()
                .all(|t| (t as usize) < self.textures.len())
                && s.color
                    .iter()
                    .chain([&s.metallic, &s.roughness])
                    .chain(&s.emissive)
                    .chain([&s.occlusion_strength, &s.normal_scale])
                    .all(|v| v.is_finite())
                && s.uv_transforms
                    .is_none_or(|t| t.maps().iter().flatten().flatten().all(|v| v.is_finite()))
        };
        (self.uvs.is_empty() || self.uvs.len() == vertices)
            && self.uvs.iter().flatten().all(|v| v.is_finite())
            && self.sections.iter().all(range)
            && self.textures.len() <= MAX_TEXTURES
            && self.textures.iter().map(|t| t.len()).sum::<usize>() <= MAX_TEXTURE_BYTES
            && self.rig.as_ref().is_none_or(|r| r.validate(vertices))
    }
}

/// Images are stored as base64 strings in project files.
pub(crate) mod base64_images {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub(crate) fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
            for i in 0..4 {
                out.push(if i <= chunk.len() {
                    char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize])
                } else {
                    '='
                });
            }
        }
        out
    }

    pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
        let mut out = Vec::with_capacity(text.len() / 4 * 3);
        let (mut n, mut bits) = (0u32, 0);
        for c in text.bytes().take_while(|&c| c != b'=') {
            let value = TABLE.iter().position(|&t| t == c)? as u32;
            n = (n << 6 | value) & 0xFF_FFFF;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((n >> bits) as u8);
            }
        }
        Some(out)
    }

    pub fn serialize<S: Serializer>(images: &[Arc<Vec<u8>>], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(images.iter().map(|i| encode(i)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Arc<Vec<u8>>>, D::Error> {
        Vec::<String>::deserialize(d)?
            .iter()
            .map(|text| {
                decode(text)
                    .map(Arc::new)
                    .ok_or_else(|| serde::de::Error::custom("invalid image data"))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_every_padding() {
        assert_eq!(base64_images::encode(b"Man"), "TWFu");
        assert_eq!(base64_images::encode(b"Ma"), "TWE=");
        assert_eq!(base64_images::encode(b"M"), "TQ==");
        for length in 0..32 {
            let data: Vec<u8> = (0..length).map(|i| 255 - i * 7).collect();
            assert_eq!(
                base64_images::decode(&base64_images::encode(&data)),
                Some(data)
            );
        }
    }

    #[test]
    fn imported_models_are_saved_with_the_project() {
        use crate::{ClassName as C, DataModel};
        let mut m = DataModel::new();
        let id = m.create(C::MeshPart, m.service(C::Workspace)).unwrap();
        m.set_name(id, "Imported").unwrap();
        m.set_geometry(id, vec![[0.; 3], [1., 0., 0.], [0., 1., 0.]].into())
            .unwrap();
        let identity = [
            [1., 0., 0., 0.],
            [0., 1., 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ];
        let asset = MeshAsset {
            uvs: vec![[0., 0.], [1., 0.], [0., 1.]],
            sections: vec![Section {
                count: 3,
                texture: Some(0),
                normal_texture: Some(0),
                metallic_roughness_texture: Some(0),
                color: [1., 0., 0., 1.],
                ..Default::default()
            }],
            textures: vec![Arc::new(vec![137, 80, 78, 71, 0, 255])],
            rig: Some(Rig {
                morphs: vec![],
                nodes: vec![RigNode {
                    name: String::new(),
                    parent: None,
                    translation: [0.; 3],
                    rotation: [0., 0., 0., 1.],
                    scale: [1.; 3],
                }],
                joints: vec![Joint {
                    node: 0,
                    inverse_bind: identity,
                }],
                clips: vec![Clip {
                    name: "Idle".into(),
                    duration: 1.,
                    channels: vec![Channel {
                        node: 0,
                        path: Path::Rotation,
                        interpolation: Interpolation::Step,
                        times: vec![0.],
                        values: vec![[0., 0., 0., 1.]],
                    }],
                }],
                corners: vec![
                    Influence {
                        position: [0.; 3],
                        joints: [0; 4],
                        weights: [1., 0., 0., 0.],
                    };
                    3
                ],
                normalize: identity,
            }),
        };
        m.set_asset(id, asset.clone()).unwrap();
        let loaded = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
        let id = loaded
            .child(loaded.service(C::Workspace), "Imported")
            .unwrap();
        assert_eq!(loaded.asset(id).map(|a| (**a).clone()), Some(asset));
        assert_eq!(loaded.geometry(id).map(|g| g.len()), Some(3));
    }

    #[test]
    fn sections_from_older_projects_load_and_save_unchanged() {
        let old = serde_json::json!({
            "start": 0, "count": 3, "color": [1.0, 1.0, 1.0, 1.0],
            "texture": null, "metallic": 0.0, "roughness": 0.5
        });
        let section: Section = serde_json::from_value(old).unwrap();
        assert_eq!(section.emissive, [0.; 3]);
        assert_eq!(section.occlusion_strength, 1.);
        assert_eq!(section.normal_scale, 1.);
        assert_eq!(section.uv_transforms, None);
        let saved = serde_json::to_value(&section).unwrap();
        for key in [
            "emissive",
            "emissive_texture",
            "occlusion_texture",
            "occlusion_strength",
            "normal_scale",
            "uv_transforms",
        ] {
            assert!(saved.get(key).is_none(), "{key}");
        }
    }

    #[test]
    fn extended_material_fields_round_trip_and_are_validated() {
        let asset = MeshAsset {
            sections: vec![Section {
                count: 3,
                emissive: [2., 0.5, 0.],
                emissive_texture: Some(0),
                occlusion_texture: Some(0),
                occlusion_strength: 0.25,
                normal_scale: -0.5,
                uv_transforms: Some(UvTransforms {
                    emissive: [[2., 0., 0.5], [0., 3., 0.25]],
                    ..Default::default()
                }),
                ..Default::default()
            }],
            textures: vec![Arc::new(vec![1])],
            ..Default::default()
        };
        assert!(asset.validate(3));
        let json = serde_json::to_string(&asset).unwrap();
        assert_eq!(serde_json::from_str::<MeshAsset>(&json).unwrap(), asset);
        let broken: [fn(&mut Section); 5] = [
            |s| s.emissive_texture = Some(1),
            |s| s.occlusion_texture = Some(1),
            |s| s.emissive[1] = f32::NAN,
            |s| s.normal_scale = f32::INFINITY,
            |s| s.uv_transforms.as_mut().unwrap().normal[0][2] = f32::NAN,
        ];
        for change in broken {
            let mut bad = asset.clone();
            change(&mut bad.sections[0]);
            assert!(!bad.validate(3));
        }
    }
}
