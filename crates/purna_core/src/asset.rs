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
    }
}
