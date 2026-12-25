//! Data an imported model carries next to its triangles: texture coordinates, material ranges and
//! embedded images. It belongs to a MeshPart and is saved with the project.
use std::sync::Arc;

/// Most images one model may embed.
pub const MAX_TEXTURES: usize = 32;
/// Most encoded image bytes one model may embed.
pub const MAX_TEXTURE_BYTES: usize = 32 << 20;

/// A run of vertices drawn with one source material.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Section {
    pub start: u32,
    pub count: u32,
    /// sRGB base colour and alpha, multiplied with the MeshPart colour.
    pub color: [f32; 4],
    /// Index into [`MeshAsset::textures`].
    pub texture: Option<u32>,
    pub metallic: f32,
    pub roughness: f32,
}

impl Default for Section {
    fn default() -> Self {
        Self {
            start: 0,
            count: 0,
            color: [1.; 4],
            texture: None,
            metallic: 0.,
            roughness: 0.8,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MeshAsset {
    /// One per geometry vertex, or empty. Origin at the top left of the image.
    pub uvs: Vec<[f32; 2]>,
    pub sections: Vec<Section>,
    /// Encoded PNG or JPEG files.
    pub textures: Vec<Arc<Vec<u8>>>,
    /// Skeleton and clips of an animated model.
    pub rig: Option<Rig>,
}

/// Most joints and nodes a rig may have.
pub const MAX_JOINTS: usize = 1024;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RigNode {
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
        self.corners.len() == vertices
            && !self.joints.is_empty()
            && self.joints.len() <= MAX_JOINTS
            && nodes <= 4096
            && self
                .nodes
                .iter()
                .enumerate()
                .all(|(i, n)| n.parent.is_none_or(|p| (p as usize) < i))
            && self.joints.iter().all(|j| {
                (j.node as usize) < nodes
                    && j.inverse_bind.iter().flatten().all(|v| v.is_finite())
            })
            && self.corners.iter().all(|c| {
                c.joints
                    .iter()
                    .all(|&j| usize::from(j) < self.joints.len())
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
                && s.texture
                    .is_none_or(|t| (t as usize) < self.textures.len())
                && s.color
                    .iter()
                    .chain([&s.metallic, &s.roughness])
                    .all(|v| v.is_finite())
        };
        (self.uvs.is_empty() || self.uvs.len() == vertices)
            && self.uvs.iter().flatten().all(|v| v.is_finite())
            && self.sections.iter().all(range)
            && self.textures.len() <= MAX_TEXTURES
            && self.textures.iter().map(|t| t.len()).sum::<usize>() <= MAX_TEXTURE_BYTES
            && self.rig.as_ref().is_none_or(|r| r.validate(vertices))
    }
}
