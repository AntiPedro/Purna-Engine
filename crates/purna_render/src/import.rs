use glam::{Mat4, Vec3};
use purna_core::asset::{
    Channel, Clip, Influence, Interpolation, Joint, MeshAsset, Morph, MorphTrack,
    Path as AnimationPath, Rig, RigNode, Section, UvTransform, UvTransforms, MAX_JOINTS,
    MAX_TEXTURES, MAX_TEXTURE_BYTES, UV_IDENTITY,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
// Indices and section ranges in project files are u32.
const MAX: usize = u32::MAX as usize;
/// Triangle geometry normalized to unit bounds, with what its materials carried.
pub struct Geometry {
    /// Unindexed local triangle vertices.
    pub vertices: Vec<[f32; 3]>,
    /// Suggested size preserving the source aspect ratio.
    pub size: [f32; 3],
    /// Texture coordinates, material ranges and images; empty when the file has none.
    pub asset: MeshAsset,
}
#[derive(Default)]
struct Soup {
    positions: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    sections: Vec<Section>,
    textures: Vec<Arc<Vec<u8>>>,
    /// Source image (glTF index or OBJ path) to texture index.
    loaded: HashMap<String, u32>,
    has_uv: bool,
    /// Present for skinned or animated files; `corners` then matches `positions`.
    rig: Option<Rig>,
}
impl Soup {
    /// Extends the last section, or starts one when the material changes.
    fn section(&mut self, material: Section, vertices: usize) {
        let start = (self.positions.len() - vertices) as u32;
        match self.sections.last_mut() {
            Some(last)
                if *last
                    == (Section {
                        start: last.start,
                        count: last.count,
                        ..material.clone()
                    }) =>
            {
                last.count += vertices as u32
            }
            _ => self.sections.push(Section {
                start,
                count: vertices as u32,
                ..material
            }),
        }
    }
    /// Registers an encoded PNG, JPEG or WebP once; anything else (or over budget) is skipped.
    fn texture(&mut self, key: String, read: impl FnOnce() -> Option<Vec<u8>>) -> Option<u32> {
        if let Some(&index) = self.loaded.get(&key) {
            return Some(index);
        }
        let bytes = read()?;
        let used: usize = self.textures.iter().map(|t| t.len()).sum();
        let image = bytes.starts_with(b"\x89PNG")
            || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"));
        if !image || self.textures.len() >= MAX_TEXTURES || used + bytes.len() > MAX_TEXTURE_BYTES {
            return None;
        }
        let index = self.textures.len() as u32;
        self.textures.push(Arc::new(bytes));
        self.loaded.insert(key, index);
        Some(index)
    }
    fn asset(self) -> MeshAsset {
        let plain = Section::default();
        let styled = self.sections.iter().any(|s| {
            let look = Section {
                start: plain.start,
                count: plain.count,
                ..s.clone()
            };
            look != plain
        });
        MeshAsset {
            uvs: if self.has_uv { self.uvs } else { vec![] },
            sections: if styled { self.sections } else { vec![] },
            textures: if styled { self.textures } else { vec![] },
            rig: self.rig,
        }
    }
}
/// A file next to the model: inside its directory, of an expected type and bounded.
fn local(root: &Path, name: &str, extensions: &[&str]) -> Option<Vec<u8>> {
    let root = root.canonicalize().ok()?;
    let path = root.join(name.replace('\\', "/")).canonicalize().ok()?;
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !path.starts_with(&root) || !extensions.contains(&extension.as_str()) || !path.is_file() {
        return None;
    }
    std::fs::read(path).ok()
}
/// glTF colour factors are linear; the renderer expects sRGB.
fn srgb(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    if v == 1. {
        1.
    } else if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}
/// Colour, opacity, PBR factors and `map_Kd` of every material in an MTL file.
fn mtl(text: &str, soup: &mut Soup, root: &Path, materials: &mut HashMap<String, Section>) {
    let mut name = String::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let rest = rest.trim();
        match key {
            "newmtl" => {
                name = rest.to_owned();
                materials.insert(name.clone(), Section::default());
            }
            "Kd" => {
                let rgb: Vec<f32> = rest
                    .split_whitespace()
                    .filter_map(|v| v.parse().ok())
                    .collect();
                if let (Some(m), [r, g, b]) = (materials.get_mut(&name), rgb.as_slice()) {
                    m.color[..3].copy_from_slice(&[*r, *g, *b].map(|v| v.clamp(0., 1.)));
                }
            }
            "d" | "Tr" | "Pm" | "Pr" => {
                let value = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<f32>().ok());
                if let (Some(m), Some(v)) = (materials.get_mut(&name), value) {
                    let v = v.clamp(0., 1.);
                    match key {
                        "d" => m.color[3] = v,
                        "Tr" => m.color[3] = 1. - v,
                        "Pm" => m.metallic = v,
                        _ => m.roughness = v,
                    }
                }
            }
            "map_Kd" => {
                // Options such as `-s 1 1 1` precede the file name.
                let file = if rest.starts_with('-') {
                    rest.split_whitespace().last().unwrap_or("")
                } else {
                    rest
                };
                let texture = soup.texture(file.to_owned(), || {
                    local(root, file, &["png", "jpg", "jpeg", "webp"])
                });
                if let Some(m) = materials.get_mut(&name) {
                    m.texture = texture;
                }
            }
            _ => {}
        }
    }
}
fn obj_soup(text: &str, root: Option<&Path>) -> Result<Soup, String> {
    let mut vertices = vec![];
    let mut coords: Vec<[f32; 2]> = vec![];
    let mut soup = Soup::default();
    let mut materials = HashMap::new();
    let mut current = Section::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                let mut v = Vec3::ZERO;
                for axis in 0..3 {
                    v[axis] = words
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or("Invalid OBJ vertex")?;
                }
                vertices.push(v);
            }
            Some("vt") => {
                let mut next = || words.next().and_then(|s| s.parse::<f32>().ok());
                let u = next().ok_or("Invalid OBJ texture coordinate")?;
                let v = next().unwrap_or(0.);
                // OBJ puts the origin at the bottom left.
                coords.push([u, 1. - v]);
            }
            Some("mtllib") => {
                let name = line.trim().trim_start_matches("mtllib").trim();
                if let Some(root) = root {
                    if let Some(bytes) = local(root, name, &["mtl"]) {
                        mtl(
                            &String::from_utf8_lossy(&bytes),
                            &mut soup,
                            root,
                            &mut materials,
                        );
                    }
                }
            }
            Some("usemtl") => {
                let name = line.trim().trim_start_matches("usemtl").trim();
                current = materials.get(name).cloned().unwrap_or_default();
            }
            Some("f") => {
                let mut first = None;
                let mut prev = None;
                let mut added = 0;
                for raw in words {
                    let mut parts = raw.split('/');
                    let resolve = |token: Option<&str>, len: usize| {
                        token.and_then(|v| v.parse::<i64>().ok()).map(|index| {
                            if index < 0 {
                                len as i64 + index
                            } else {
                                index - 1
                            }
                        })
                    };
                    let index = resolve(parts.next(), vertices.len()).ok_or("Invalid OBJ index")?;
                    let vertex = *vertices.get(index as usize).ok_or("Missing OBJ vertex")?;
                    let uv = resolve(parts.next(), coords.len())
                        .and_then(|i| coords.get(i as usize).copied());
                    soup.has_uv |= uv.is_some();
                    let corner = (vertex, uv.unwrap_or_default());
                    if let (Some(a), Some(b)) = (first, prev) {
                        if soup.positions.len() >= MAX {
                            return Err("Triangle indices exceed u32 range".into());
                        }
                        for (p, uv) in [a, b, corner] {
                            soup.positions.push(p);
                            soup.uvs.push(uv);
                        }
                        added += 3;
                    }
                    if first.is_none() {
                        first = Some(corner);
                    } else {
                        prev = Some(corner);
                    }
                }
                if added > 0 {
                    soup.section(current.clone(), added);
                }
            }
            _ => {}
        }
    }
    Ok(soup)
}
#[cfg(test)]
fn obj(text: &str) -> Result<Vec<Vec3>, String> {
    obj_soup(text, None).map(|s| s.positions)
}
// Resolve the supported extensions before normal glTF schema validation.
fn read_document(bytes: &[u8]) -> Result<gltf::Gltf, String> {
    let glb = if bytes.starts_with(b"glTF") {
        Some(gltf::binary::Glb::from_slice(bytes).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let json = glb.as_ref().map_or(bytes, |g| g.json.as_ref());
    let mut doc: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    if let Some(required) = doc
        .get_mut("extensionsRequired")
        .and_then(|v| v.as_array_mut())
    {
        required.retain(|v| {
            !matches!(
                v.as_str(),
                Some(
                    "KHR_mesh_quantization"
                        | "EXT_texture_webp"
                        | "KHR_texture_transform"
                        | "KHR_materials_emissive_strength"
                )
            )
        });
    }
    if let Some(textures) = doc.get_mut("textures").and_then(|v| v.as_array_mut()) {
        for t in textures {
            if let Some(source) = t
                .pointer("/extensions/EXT_texture_webp/source")
                .and_then(|v| v.as_u64())
            {
                t["source"] = source.into();
            }
        }
    }
    let root = serde_json::from_value(doc).map_err(|e| e.to_string())?;
    let document = gltf::Document::from_json(root).map_err(|e| e.to_string())?;
    Ok(gltf::Gltf {
        document,
        blob: glb.and_then(|g| g.bin).map(|data| data.into_owned()),
    })
}
pub(super) fn buffers(bytes: &[u8], root: &Path) -> Result<(gltf::Gltf, Vec<Vec<u8>>), String> {
    let file = read_document(bytes)?;
    use base64::Engine;
    use gltf::buffer::Source;
    let mut buffers = vec![];

    for buffer in file.buffers() {
        let data = match buffer.source() {
            Source::Bin => file.blob.clone().ok_or("Missing binary chunk")?,
            Source::Uri(uri) if uri.starts_with("data:") => {
                let (mime, data) = uri.split_once(',').ok_or("Invalid data URL")?;
                if !mime.ends_with(";base64") {
                    return Err("Expected base64 data".into());
                }
                base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|e| e.to_string())?
            }
            Source::Uri(uri) => {
                let root = root.canonicalize().map_err(|e| e.to_string())?;
                let path = root.join(uri).canonicalize().map_err(|e| e.to_string())?;
                if !path.starts_with(root)
                    || path.extension().and_then(|e| e.to_str()) != Some("bin")
                    || !path.is_file()
                {
                    return Err("Expected local .bin under mesh directory".into());
                }
                std::fs::read(path).map_err(|e| e.to_string())?
            }
        };

        if data.len() < buffer.length() {
            return Err("Truncated glTF buffer".into());
        }
        buffers.push(data);
    }
    Ok((file, buffers))
}
/// Encoded bytes of a glTF image: a buffer view, a data URL or a local file.
fn image_bytes(image: gltf::Image<'_>, buffers: &[Vec<u8>], root: &Path) -> Option<Vec<u8>> {
    use base64::Engine;
    match image.source() {
        gltf::image::Source::View { view, .. } => {
            let data = buffers.get(view.buffer().index())?;
            data.get(view.offset()..view.offset().checked_add(view.length())?)
                .map(<[u8]>::to_vec)
        }
        gltf::image::Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
            Some(data) => base64::engine::general_purpose::STANDARD
                .decode(data.split_once(";base64,")?.1)
                .ok(),
            None => local(root, uri, &["png", "jpg", "jpeg", "webp"]),
        },
    }
}
const MAX_EMISSIVE: f32 = 1000.;
/// One texture reference of a material.
struct Map<'a> {
    texture: gltf::Texture<'a>,
    set: u32,
    transform: UvTransform,
}
/// `KHR_texture_transform`: scale, then rotate, then offset.
fn uv_transform(offset: [f32; 2], rotation: f32, scale: [f32; 2]) -> UvTransform {
    let (s, c) = rotation.sin_cos();
    let t = [
        [c * scale[0], -s * scale[1], offset[0]],
        [s * scale[0], c * scale[1], offset[1]],
    ];
    if t.iter().flatten().all(|v| v.is_finite()) {
        t
    } else {
        UV_IDENTITY
    }
}
fn info_map(info: gltf::texture::Info<'_>) -> Map<'_> {
    let t = info.texture_transform();
    Map {
        texture: info.texture(),
        set: t
            .as_ref()
            .and_then(|t| t.tex_coord())
            .unwrap_or_else(|| info.tex_coord()),
        transform: t.map_or(UV_IDENTITY, |t| {
            uv_transform(t.offset(), t.rotation(), t.scale())
        }),
    }
}
/// Normal and occlusion references only expose the transform as raw extension JSON.
fn extension_map<'a>(
    texture: gltf::Texture<'a>,
    set: u32,
    extension: Option<&serde_json::Value>,
) -> Map<'a> {
    let pair = |key: &str, default: [f32; 2]| {
        extension
            .and_then(|e| e.get(key)?.as_array())
            .and_then(|a| match a.as_slice() {
                [x, y] => Some([x.as_f64()? as f32, y.as_f64()? as f32]),
                _ => None,
            })
            .unwrap_or(default)
    };
    let rotation = extension
        .and_then(|e| e.get("rotation")?.as_f64())
        .unwrap_or(0.) as f32;
    Map {
        texture,
        set: extension
            .and_then(|e| e.get("texCoord")?.as_u64())
            .map_or(set, |v| v as u32),
        transform: uv_transform(pair("offset", [0.; 2]), rotation, pair("scale", [1.; 2])),
    }
}
fn gltf_soup(bytes: &[u8], root: &Path) -> Result<Soup, String> {
    let (file, buffers) = buffers(bytes, root)?;
    let mut soup = Soup::default();
    let mut instances = vec![];
    if let Some(scene) = file.default_scene().or_else(|| file.scenes().next()) {
        let mut stack: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        let mut visited = std::collections::HashSet::new();
        while let Some((node, parent)) = stack.pop() {
            if !visited.insert(node.index()) {
                return Err("Repeated glTF scene node".into());
            }
            let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            if let Some(mesh) = node.mesh() {
                instances.push((mesh, transform, Some(node.clone())));
            }
            stack.extend(node.children().map(|child| (child, transform)));
        }
    } else {
        instances.extend(file.meshes().map(|mesh| (mesh, Mat4::IDENTITY, None)));
    }
    // Skinned or animated files keep a rig: rigid nodes become one joint each.
    let animated = file.skins().next().is_some() || file.animations().next().is_some();
    let (mut rig, remap, weight_clips) = if animated && file.nodes().len() <= 4096 {
        let (rig, remap, clips) = skeleton(&file, bytes, root)?;
        (Some(rig), remap, clips)
    } else {
        (None, vec![], vec![])
    };
    // Morph offsets (corners × targets) a file may keep for animation.
    let mut budget = 4_000_000usize;
    let mut skin_bases: HashMap<usize, (usize, usize)> = HashMap::new();
    for (mesh, transform, node) in instances {
        // Joint range of this instance: (first, count); count 0 means rigid on `first`.
        let mut binding = None;
        if let (Some(rig), Some(node)) = (rig.as_mut(), node.as_ref()) {
            binding = Some(match node.skin() {
                Some(skin) => match skin_bases.get(&skin.index()) {
                    Some(&range) => range,
                    None => {
                        let first = rig.joints.len();
                        let inverse: Vec<_> = skin
                            .reader(|b| buffers.get(b.index()).map(Vec::as_slice))
                            .read_inverse_bind_matrices()
                            .map(Iterator::collect)
                            .unwrap_or_default();
                        for (i, joint) in skin.joints().enumerate() {
                            rig.joints.push(Joint {
                                node: remap[joint.index()],
                                inverse_bind: inverse
                                    .get(i)
                                    .copied()
                                    .unwrap_or_else(|| Mat4::IDENTITY.to_cols_array_2d()),
                            });
                        }
                        let range = (first, rig.joints.len() - first);
                        skin_bases.insert(skin.index(), range);
                        range
                    }
                },
                None => {
                    rig.joints.push(Joint {
                        node: remap[node.index()],
                        inverse_bind: Mat4::IDENTITY.to_cols_array_2d(),
                    });
                    (rig.joints.len() - 1, 0)
                }
            });
            if rig.joints.len() > MAX_JOINTS {
                return Err("Too many joints".into());
            }
        }
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let a = prim
                .get(&gltf::Semantic::Positions)
                .ok_or("Missing positions")?;
            if a.count() > MAX {
                return Err("Vertex indices exceed u32 range".into());
            }
            if a.dimensions() != gltf::accessor::Dimensions::Vec3 {
                return Err("Invalid position dimensions".into());
            }
            let normalized = a.normalized();
            macro_rules! positions {
                ($ty:ty) => {{
                    gltf::accessor::Iter::<[$ty; 3]>::new(a, |b| {
                        buffers.get(b.index()).map(Vec::as_slice)
                    })
                    .ok_or("Invalid position buffer")?
                    .map(|v| {
                        v.map(|n| {
                            if normalized {
                                (n as f32 / <$ty>::MAX as f32).max(-1.)
                            } else {
                                n as f32
                            }
                        })
                    })
                    .collect()
                }};
            }
            use gltf::accessor::DataType;
            let mut raw: Vec<[f32; 3]> = match a.data_type() {
                DataType::U16 => positions!(u16),
                DataType::I16 => positions!(i16),
                DataType::U8 => positions!(u8),
                DataType::I8 => positions!(i8),
                DataType::F32 => reader
                    .read_positions()
                    .ok_or("Missing positions")?
                    .collect(),
                _ => return Err("Unsupported position component type".into()),
            };
            // Keep the offsets of targets that a clip animates.
            let morph_node = node.as_ref().map(|n| n.index()).filter(|i| {
                weight_clips
                    .iter()
                    .any(|c| c.weights.iter().any(|w| w.node == *i))
            });
            let mut morph = None;
            if morph_node.is_some() && rig.is_some() {
                let zero = vec![[0.; 3]; raw.len()];
                let deltas: Vec<Vec<[f32; 3]>> = reader
                    .read_morph_targets()
                    .map(|(d, _, _)| d.map_or_else(|| zero.clone(), |d| d.collect()))
                    .collect();
                if deltas
                    .iter()
                    .any(|d| d.len() != raw.len() || d.iter().flatten().any(|v| !v.is_finite()))
                {
                    return Err("Invalid morph target".into());
                }
                let authored = node
                    .as_ref()
                    .and_then(|n| n.weights())
                    .or_else(|| mesh.weights());
                let mut defaults = authored.map_or_else(Vec::new, <[f32]>::to_vec);
                defaults.resize(deltas.len(), 0.);
                if !deltas.is_empty() {
                    morph = Some((defaults, deltas));
                }
            }
            // Bake the authored shape before applying node transforms or skinning.
            if let Some(weights) = node
                .as_ref()
                .and_then(|n| n.weights())
                .or_else(|| mesh.weights())
            {
                for (&weight, (delta, _, _)) in weights.iter().zip(reader.read_morph_targets()) {
                    let Some(delta) = delta else { continue };
                    if weight == 0. {
                        continue;
                    }
                    if !weight.is_finite() || delta.len() != raw.len() {
                        return Err("Invalid morph target".into());
                    }
                    for (position, offset) in raw.iter_mut().zip(delta) {
                        *position =
                            (Vec3::from(*position) + Vec3::from(offset) * weight).to_array();
                    }
                }
            }
            let positions: Vec<_> =
                crate::map_vertices(&raw, |&p| transform.transform_point3(Vec3::from_array(p)));
            let skin_data = match binding {
                Some((first, count)) if count > 0 => {
                    let joints: Vec<[u16; 4]> = reader
                        .read_joints(0)
                        .ok_or("Missing joint indices")?
                        .into_u16()
                        .collect();
                    let weights: Vec<[f32; 4]> = reader
                        .read_weights(0)
                        .ok_or("Missing weights")?
                        .into_f32()
                        .collect();
                    if joints.len() != raw.len() || weights.len() != raw.len() {
                        return Err("Invalid vertex counts".into());
                    }
                    Some((first, count, joints, weights))
                }
                _ => None,
            };
            let source = prim.material();
            let material = source.pbr_metallic_roughness();
            let mut section = Section::default();
            // Primitives without a material keep the plain defaults, not glTF's metallic ones.
            if source.index().is_some() {
                let [r, g, b, a] = material.base_color_factor();
                let opaque = source.alpha_mode() == gltf::material::AlphaMode::Opaque;
                section.color = [srgb(r), srgb(g), srgb(b), if opaque { 1. } else { a }];
                section.metallic = material.metallic_factor().clamp(0., 1.);
                section.roughness = material.roughness_factor().clamp(0., 1.);
                let strength = source.emissive_strength().unwrap_or(1.);
                section.emissive = source.emissive_factor().map(|v| {
                    let v = v * strength;
                    if v.is_finite() {
                        v.clamp(0., MAX_EMISSIVE)
                    } else {
                        0.
                    }
                });
            }
            let normal = source.normal_texture();
            let occlusion = source.occlusion_texture().filter(|m| m.strength() > 0.);
            let glows = section.emissive != [0.; 3];
            // In the order of `UvTransforms::maps`.
            let maps = [
                material.base_color_texture().map(info_map),
                normal.as_ref().map(|m| {
                    let ext = m.extension_value("KHR_texture_transform");
                    extension_map(m.texture(), m.tex_coord(), ext)
                }),
                material.metallic_roughness_texture().map(info_map),
                source.emissive_texture().filter(|_| glows).map(info_map),
                occlusion.as_ref().map(|m| {
                    let ext = m.extension_value("KHR_texture_transform");
                    extension_map(m.texture(), m.tex_coord(), ext)
                }),
            ];
            // The mesh stores one UV stream: the base colour's, else set 0 when any map uses it.
            // Only maps sharing that stream are bound.
            let set = match &maps[0] {
                Some(color) => color.set,
                None if maps.iter().flatten().any(|m| m.set == 0) => 0,
                None => maps.iter().flatten().next().map_or(0, |m| m.set),
            };
            let mut transforms = [None; 5];
            let mut textures = [None; 5];
            for (i, map) in maps.into_iter().enumerate() {
                let Some(map) = map.filter(|m| m.set == set) else {
                    continue;
                };
                let image = map.texture.source();
                textures[i] = soup.texture(image.index().to_string(), || {
                    image_bytes(image, &buffers, root)
                });
                transforms[i] = Some(map.transform);
            }
            [
                section.texture,
                section.normal_texture,
                section.metallic_roughness_texture,
                section.emissive_texture,
                section.occlusion_texture,
            ] = textures;
            if let Some(map) = normal.filter(|m| m.scale().is_finite()) {
                if section.normal_texture.is_some() {
                    section.normal_scale = map.scale();
                }
            }
            if let Some(map) = occlusion {
                if section.occlusion_texture.is_some() {
                    section.occlusion_strength = map.strength().clamp(0., 1.);
                }
            }
            // One transform shared by all maps is baked into the coordinates. Differing ones
            // are kept per map and applied by the renderer.
            // Maps whose image could not be read have no say unless none could be.
            let mut used = transforms
                .iter()
                .zip(&textures)
                .filter_map(|(t, texture)| texture.and(*t));
            let first = used
                .next()
                .or_else(|| transforms.iter().flatten().next().copied())
                .unwrap_or(UV_IDENTITY);
            let shared = used.all(|t| t == first);
            if !shared {
                let [color, normal, metallic_roughness, emissive, occlusion] =
                    transforms.map(|t| t.unwrap_or(UV_IDENTITY));
                section.uv_transforms = Some(UvTransforms {
                    color,
                    normal,
                    metallic_roughness,
                    emissive,
                    occlusion,
                });
            }
            let mut coords: Option<Vec<[f32; 2]>> =
                reader.read_tex_coords(set).map(|c| c.into_f32().collect());
            if let Some(uvs) = coords.as_mut().filter(|_| shared && first != UV_IDENTITY) {
                let [[a, b, c], [d, e, f]] = first;
                for uv in uvs {
                    let [x, y] = *uv;
                    *uv = [a * x + b * y + c, d * x + e * y + f];
                }
            }
            let indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..positions.len() as u32).collect(),
            };
            let start = soup.positions.len();
            let corner_start = rig.as_ref().map_or(0, |r| r.corners.len());
            if !indices.len().is_multiple_of(3) || indices.len() > MAX - start {
                return Err("Invalid glTF triangle count".into());
            }
            for i in &indices {
                soup.positions
                    .push(*positions.get(*i as usize).ok_or("Invalid index")?);
                let uv = coords.as_ref().and_then(|c| c.get(*i as usize).copied());
                soup.has_uv |= uv.is_some();
                soup.uvs.push(uv.unwrap_or_default());
                if let (Some(rig), Some((first, _))) = (rig.as_mut(), binding) {
                    let i = *i as usize;
                    let (joints, weights) = match &skin_data {
                        Some((first, count, joints, weights)) => {
                            let sum: f32 = weights[i].iter().sum();
                            if !sum.is_finite()
                                || sum <= 0.
                                || weights[i].iter().any(|w| *w < 0.)
                                || joints[i].iter().any(|&j| usize::from(j) >= *count)
                            {
                                return Err("Invalid joint influences".into());
                            }
                            (
                                joints[i].map(|j| j + *first as u16),
                                weights[i].map(|w| w / sum),
                            )
                        }
                        None => ([first as u16; 4], [1., 0., 0., 0.]),
                    };
                    rig.corners.push(Influence {
                        position: raw[i],
                        joints,
                        weights,
                    });
                }
            }
            if let (Some(rig), Some((defaults, deltas)), Some(node)) =
                (rig.as_mut(), morph, morph_node)
            {
                budget = budget
                    .checked_sub(indices.len().saturating_mul(deltas.len()))
                    .ok_or("Morph targets exceed the import budget")?;
                // Every index was bounds checked by the loop above.
                let deltas = deltas
                    .iter()
                    .map(|d| indices.iter().map(|&i| d[i as usize]).collect())
                    .collect();
                let tracks = weight_clips
                    .iter()
                    .zip(&rig.clips)
                    .filter_map(|(source, clip)| {
                        let w = source.weights.iter().find(|w| w.node == node)?;
                        use gltf::animation::Interpolation as I;
                        Some(MorphTrack {
                            clip: clip.name.clone(),
                            interpolation: match w.interpolation {
                                I::Linear => Interpolation::Linear,
                                I::Step => Interpolation::Step,
                                I::CubicSpline => Interpolation::CubicSpline,
                            },
                            times: w.times.clone(),
                            values: w.values.clone(),
                        })
                    })
                    .collect();
                rig.morphs.push(Morph {
                    first: corner_start as u32,
                    defaults,
                    deltas,
                    tracks,
                });
            }
            if transform.determinant() < 0. {
                for triangle in soup.positions[start..].as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
                for triangle in soup.uvs[start..].as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
                if let Some(rig) = rig.as_mut() {
                    let at = rig.corners.len() - indices.len();
                    for triangle in rig.corners[at..].as_chunks_mut::<3>().0 {
                        triangle.swap(1, 2);
                    }
                    for morph in rig
                        .morphs
                        .iter_mut()
                        .filter(|m| m.first as usize == corner_start)
                    {
                        for delta in &mut morph.deltas {
                            for triangle in delta.as_chunks_mut::<3>().0 {
                                triangle.swap(1, 2);
                            }
                        }
                    }
                }
            }
            if !indices.is_empty() {
                soup.section(section, indices.len());
            }
        }
    }
    if let Some(mut rig) = rig.filter(|r| r.corners.len() == soup.positions.len()) {
        // The stored geometry is the rest pose as the joints produce it.
        soup.positions = crate::animation::deform(&rig, None, 0., Mat4::IDENTITY);
        rig.normalize = Mat4::IDENTITY.to_cols_array_2d();
        soup.rig = Some(rig);
    }
    Ok(soup)
}
/// Nodes (parents first) and clips; returns the glTF index to rig index map.
fn skeleton(
    file: &gltf::Gltf,
    bytes: &[u8],
    root: &Path,
) -> Result<(Rig, Vec<u32>, Vec<crate::clips::Clip>), String> {
    let count = file.nodes().len();
    let mut parents = vec![None; count];
    for node in file.nodes() {
        for child in node.children() {
            if parents[child.index()].replace(node.index()).is_some() {
                return Err("Multiple parents".into());
            }
        }
    }
    let mut remap = vec![u32::MAX; count];
    let mut nodes = vec![];
    let mut stack: Vec<_> = file
        .nodes()
        .filter(|n| parents[n.index()].is_none())
        .collect();
    while let Some(node) = stack.pop() {
        let (t, r, s) = node.transform().decomposed();
        remap[node.index()] = nodes.len() as u32;
        nodes.push(RigNode {
            name: node.name().unwrap_or_default().to_string(),
            parent: parents[node.index()].map(|p: usize| remap[p]),
            translation: t,
            rotation: r,
            scale: s,
        });
        stack.extend(node.children());
    }
    if nodes.len() != count {
        return Err("Cycle in node hierarchy".into());
    }
    let (_, source) = crate::clips::read(bytes, root)?;
    let mut clips: Vec<Clip> = vec![];
    for clip in &source {
        let mut name = clip.name.clone();
        let mut n = 2;
        while clips.iter().any(|c| c.name == name) {
            name = format!("{}{n}", clip.name);
            n += 1;
        }
        let channels = clip
            .channels
            .iter()
            .filter_map(|c| {
                use gltf::animation::{Interpolation as I, Property as P};
                Some(Channel {
                    node: *remap.get(c.node)?,
                    path: match c.property {
                        P::Translation => AnimationPath::Translation,
                        P::Rotation => AnimationPath::Rotation,
                        P::Scale => AnimationPath::Scale,
                        P::MorphTargetWeights => return None,
                    },
                    interpolation: match c.interpolation {
                        I::Linear => Interpolation::Linear,
                        I::Step => Interpolation::Step,
                        I::CubicSpline => Interpolation::CubicSpline,
                    },
                    times: c.times.clone(),
                    values: c.values.clone(),
                })
            })
            .collect();
        clips.push(Clip {
            name,
            duration: clip.duration,
            channels,
        });
    }
    let rig = Rig {
        nodes,
        joints: vec![],
        clips,
        corners: vec![],
        normalize: Mat4::IDENTITY.to_cols_array_2d(),
        morphs: vec![],
    };
    Ok((rig, remap, source))
}
#[cfg(test)]
fn gltf_mesh(bytes: &[u8], root: &Path) -> Result<Vec<Vec3>, String> {
    gltf_soup(bytes, root).map(|s| s.positions)
}
/// Load static OBJ or glTF 2.0 triangles from a local asset.
pub fn load(path: &Path) -> Result<Geometry, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Select a model file".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut soup = match path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "obj" => obj_soup(
            std::str::from_utf8(&bytes).map_err(|e| e.to_string())?,
            Some(root),
        )?,
        "glb" | "gltf" => gltf_soup(&bytes, root)?,
        _ => return Err("Expected .obj, .gltf or .glb".into()),
    };
    let points = std::mem::take(&mut soup.positions);
    if points.is_empty()
        || points
            .iter()
            .any(|v| !v.is_finite() || v.abs().max_element() > 1e10)
    {
        return Err("Invalid geometry".into());
    }
    let min = points
        .iter()
        .copied()
        .reduce(Vec3::min)
        .ok_or("Empty geometry")?;
    let max = points
        .iter()
        .copied()
        .reduce(Vec3::max)
        .ok_or("Empty geometry")?;
    let span = (max - min).max(Vec3::splat(1e-6));
    let center = (min + max) * 0.5;
    if let Some(rig) = soup.rig.as_mut() {
        rig.normalize = (Mat4::from_scale(Vec3::ONE / span) * Mat4::from_translation(-center))
            .to_cols_array_2d();
    }
    Ok(Geometry {
        size: (span * (5. / span.max_element()))
            .max(Vec3::splat(0.05))
            .to_array(),
        vertices: points
            .into_iter()
            .map(|v| ((v - center) / span).to_array())
            .collect(),
        asset: soup.asset(),
    })
}
#[test]
fn quad() {
    assert_eq!(
        obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 -1")
            .unwrap()
            .len(),
        6
    );
    assert!(obj("f 3 4 1").is_err());
}

#[test]
fn binary_triangle() {
    let mut json=br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#.to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ')
    }
    let embedded=std::str::from_utf8(&json).unwrap().replacen("\"byteLength\":36",r#""uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA","byteLength":36"#,1);
    assert_eq!(
        gltf_mesh(embedded.as_bytes(), Path::new(".")).unwrap(),
        [Vec3::ZERO, Vec3::X, Vec3::Y]
    );
    let mut file = b"glTF".to_vec();
    for n in [2u32, 64 + json.len() as u32, json.len() as u32] {
        file.extend(n.to_le_bytes());
    }
    file.extend(b"JSON");
    file.extend(json);
    file.extend(36u32.to_le_bytes());
    file.extend(b"BIN\0");
    for n in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
        file.extend(n.to_le_bytes());
    }
    assert_eq!(
        gltf_mesh(&file, Path::new(".")).unwrap(),
        [Vec3::ZERO, Vec3::X, Vec3::Y]
    );
}

#[test]
fn gltf_scene_instances() {
    let data=br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"nodes":[{"translation":[2,0,0],"children":[1,2]},{"mesh":0},{"mesh":0,"translation":[0,1,0]}],"scenes":[{"nodes":[0]}],"scene":0}"#;
    let v = gltf_mesh(data, Path::new(".")).unwrap();
    assert_eq!(v.len(), 6);
    assert!(v.contains(&Vec3::new(2., 2., 0.)));
    assert!(v.contains(&Vec3::new(3., 0., 0.)));
}

#[test]
fn obj_materials_split_sections_and_keep_uvs() {
    let dir = std::env::temp_dir().join(format!("purna-obj-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("skin.png"), b"\x89PNG-test").unwrap();
    std::fs::write(dir.join("a.mtl"), "newmtl skin\nmap_Kd skin.png\n").unwrap();
    let soup = obj_soup(
        "mtllib a.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\nusemtl skin\nf 1/1 2/2 3/3\n",
        Some(&dir),
    )
    .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(soup.sections.len(), 2);
    assert_eq!(soup.sections[1].start, 3);
    assert_eq!(soup.sections[1].texture, Some(0));
    assert_eq!(soup.uvs[0], [0., 1.]);
    let asset = soup.asset();
    assert!(asset.validate(6));
    assert_eq!(asset.textures.len(), 1);
}

#[test]
fn materials_become_sections() {
    let mut soup = Soup::default();
    let mut materials = HashMap::new();
    mtl(
        "newmtl red\nKd 1 0 0\nd 0.5\nPm 1\nPr 0.25\n",
        &mut soup,
        Path::new("."),
        &mut materials,
    );
    let red = &materials["red"];
    assert_eq!(red.color, [1., 0., 0., 0.5]);
    assert_eq!((red.metallic, red.roughness), (1., 0.25));
    let data = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],"materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1],"metallicFactor":0,"roughnessFactor":0.5}}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0},{"attributes":{"POSITION":0}}]}]}"#;
    let soup = gltf_soup(data, Path::new(".")).unwrap();
    assert_eq!(soup.sections.len(), 2);
    assert_eq!(soup.sections[0].color, [1., 0., 0., 1.]);
    assert_eq!(soup.sections[0].roughness, 0.5);
    assert_eq!(soup.sections[1].color, [1.; 4]);
}

#[test]
fn large_glb_quantized_positions_and_webp_source() {
    let mut bin = Vec::new();
    for v in [0u16, 0, 0, 0, 100, 0, 0, 0, 0, 100, 0, 0] {
        bin.extend(v.to_le_bytes());
    }
    bin.extend(b"RIFF0000WEBP");
    bin.resize((16 << 20) + 64, 0);
    let mut json=serde_json::to_vec(&serde_json::json!({
 "asset":{"version":"2.0"},
 "extensionsRequired":["KHR_mesh_quantization","EXT_texture_webp"],
 "buffers":[{"byteLength":bin.len()}],
 "bufferViews":[{"buffer":0,"byteLength":24,"byteStride":8},{"buffer":0,"byteOffset":24,"byteLength":12}],
 "accessors":[{"bufferView":0,"componentType":5123,"count":3,"type":"VEC3","min":[0,0,0],"max":[100,100,0]}],
 "textures":[{"extensions":{"EXT_texture_webp":{"source":0}}}],
 "images":[{"bufferView":1,"mimeType":"image/webp"}],
 "materials":[{"normalTexture":{"index":0},"pbrMetallicRoughness":{"metallicRoughnessTexture":{"index":0},"baseColorTexture":{"index":0}}}],
 "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],
 "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0
 })).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut glb = b"glTF".to_vec();
    for n in [
        2u32,
        (28 + json.len() + bin.len()) as u32,
        json.len() as u32,
    ] {
        glb.extend(n.to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(bin);
    let path = std::env::temp_dir().join(format!("large-quantized-{}.glb", std::process::id()));
    std::fs::write(&path, &glb).unwrap();
    let loaded = load(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(loaded.unwrap().vertices.len(), 3);
    let soup = gltf_soup(&glb, Path::new(".")).unwrap();
    assert_eq!(soup.positions[1], Vec3::new(100., 0., 0.));
    assert_eq!(soup.textures.len(), 1);
    assert_eq!(soup.sections[0].normal_texture, Some(0));
    assert_eq!(soup.sections[0].metallic_roughness_texture, Some(0));
}

#[test]
fn baked_texture_transform_expands_quantized_uvs() {
    use base64::Engine;
    let mut data = Vec::new();
    for p in [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]] {
        for x in p {
            data.extend(x.to_le_bytes());
        }
    }
    for v in [0u16, 0, 4096, 0, 0, 4096] {
        data.extend(v.to_le_bytes());
    }
    let uri = format!(
        "data:application/octet-stream;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(data)
    );
    let doc = serde_json::json!({
    "asset":{"version":"2.0"},"extensionsRequired":["KHR_texture_transform"],
    "buffers":[{"byteLength":48,"uri":uri}],
    "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":12}],
    "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},{"bufferView":1,"componentType":5123,"normalized":true,"count":3,"type":"VEC2"}],
    "textures":[{"source":0}],"images":[{"uri":"missing.png"}],
    "materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0,"extensions":{"KHR_texture_transform":{"scale":[16,16],"offset":[0.1,0.2]}}}}}],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}]
    });
    let soup = gltf_soup(doc.to_string().as_bytes(), Path::new(".")).unwrap();
    assert!((soup.uvs[1][0] - 1.1).abs() < 0.001);
    assert!((soup.uvs[2][1] - 1.2).abs() < 0.001);
}

#[test]
fn morph_defaults_are_overridden_per_instance_before_transform() {
    let doc = serde_json::json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"weights":[0.5],"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":0}]}]}],
        "nodes":[{"mesh":0},{"mesh":0,"weights":[1],"translation":[3,0,0]}],
        "scenes":[{"nodes":[0,1]}],"scene":0
    });
    let vertices = gltf_mesh(doc.to_string().as_bytes(), Path::new(".")).unwrap();
    assert!(vertices.contains(&Vec3::new(1.5, 0., 0.)));
    assert!(vertices.contains(&Vec3::new(5., 0., 0.)));
}

#[test]
fn morph_weight_animation_moves_vertices_and_survives_saving() {
    // One triangle, one target equal to the positions, weight keyed 0 -> 1 over one second.
    let mut bytes = vec![];
    for v in [0f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 1., 0., 1.] {
        bytes.extend(v.to_le_bytes());
    }
    let doc = serde_json::json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":52,"uri":format!("data:application/octet-stream;base64,{}",
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes))}],
        "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":16}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[1]},
            {"bufferView":1,"byteOffset":8,"componentType":5126,"count":2,"type":"SCALAR"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":0}]}]}],
        "nodes":[{"mesh":0}],
        "animations":[{"name":"Smile","channels":[{"sampler":0,"target":{"node":0,"path":"weights"}}],
            "samplers":[{"input":1,"output":2}]}],
        "scenes":[{"nodes":[0]}],"scene":0
    });
    let soup = gltf_soup(doc.to_string().as_bytes(), Path::new(".")).unwrap();
    let rig = soup.rig.unwrap();
    let rig: Rig = serde_json::from_str(&serde_json::to_string(&rig).unwrap()).unwrap();
    let max_x = |points: Vec<[f32; 3]>| points.iter().fold(0f32, |m, p| m.max(p[0]));
    let pose = |t| max_x(crate::animation::pose(&rig, "Smile", t).unwrap());
    assert!((pose(0.) - 1.).abs() < 1e-5);
    assert!((pose(0.5) - 1.5).abs() < 1e-5);
    assert!((pose(1.) - 2.).abs() < 1e-5);
    let layer = |weight| purna_core::anim::Layer {
        priority: 1.,
        weight,
        time: 1.,
        clip: "Smile".into(),
    };
    let blended = |w| max_x(crate::blend::pose_blended(&rig, &[layer(w)], &[]).unwrap());
    assert!((blended(1.) - 2.).abs() < 1e-5);
    assert!((blended(0.25) - 1.25).abs() < 1e-5);
}

/// One textured triangle with UVs (0,0) (1,0) (0,1) and the given material and images.
#[cfg(test)]
fn material_triangle(material: serde_json::Value) -> Soup {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let mut data = Vec::new();
    for v in [0f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1.] {
        data.extend(v.to_le_bytes());
    }
    let uri = |data: &[u8], kind: &str| format!("data:{kind};base64,{}", engine.encode(data));
    // Only the signature is checked at import time.
    let images: Vec<_> = (0..5u8)
        .map(|i| {
            let png = [0x89, b'P', b'N', b'G', i];
            serde_json::json!({"uri": uri(&png, "image/png")})
        })
        .collect();
    let doc = serde_json::json!({
        "asset":{"version":"2.0"},
        "extensionsRequired":["KHR_texture_transform","KHR_materials_emissive_strength"],
        "extensionsUsed":["KHR_texture_transform","KHR_materials_emissive_strength"],
        "buffers":[{"byteLength":60,"uri":uri(&data, "application/octet-stream")}],
        "bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":24}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}],
        "images":images,
        "textures":[{"source":0},{"source":1},{"source":2},{"source":3},{"source":4}],
        "materials":[material],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"material":0}]}],
        "nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0
    });
    gltf_soup(doc.to_string().as_bytes(), Path::new(".")).unwrap()
}

#[test]
fn emissive_occlusion_normal_scale_and_per_map_transforms_are_imported() {
    let transform = |t: serde_json::Value| serde_json::json!({"KHR_texture_transform": t});
    let soup = material_triangle(serde_json::json!({
        "pbrMetallicRoughness":{"baseColorTexture":{"index":0}},
        "normalTexture":{"index":1,"scale":0.5,
            "extensions":transform(serde_json::json!({"scale":[4,2]}))},
        "occlusionTexture":{"index":2,"strength":0.25,
            "extensions":transform(serde_json::json!({"offset":[0.5,0.25]}))},
        "emissiveTexture":{"index":3,
            "extensions":transform(serde_json::json!({"rotation":std::f32::consts::FRAC_PI_2}))},
        "emissiveFactor":[1.0,0.5,0.0],
        "extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":4.0}}
    }));
    let section = &soup.sections[0];
    assert_eq!(section.emissive, [4., 2., 0.]);
    assert_eq!(section.normal_scale, 0.5);
    assert_eq!(section.occlusion_strength, 0.25);
    assert!(section.emissive_texture.is_some() && section.occlusion_texture.is_some());
    // Stored coordinates stay raw when maps disagree.
    assert_eq!(soup.uvs, [[0., 0.], [1., 0.], [0., 1.]]);
    let t = section.uv_transforms.unwrap();
    assert_eq!(t.color, UV_IDENTITY);
    assert_eq!(t.metallic_roughness, UV_IDENTITY);
    assert_eq!(t.normal, [[4., 0., 0.], [0., 2., 0.]]);
    assert_eq!(t.occlusion, [[1., 0., 0.5], [0., 1., 0.25]]);
    assert!(t.emissive[0][1] < -0.999 && t.emissive[1][0] > 0.999);
}

#[test]
fn a_transform_shared_by_all_maps_is_baked_into_the_coordinates() {
    let scaled = serde_json::json!({"KHR_texture_transform":{"scale":[2,3]}});
    let soup = material_triangle(serde_json::json!({
        "pbrMetallicRoughness":{"baseColorTexture":{"index":0,"extensions":scaled}},
        "normalTexture":{"index":1,"extensions":scaled},
        // On a second UV set, which the mesh does not carry.
        "occlusionTexture":{"index":2,"texCoord":1}
    }));
    assert_eq!(soup.uvs, [[0., 0.], [2., 0.], [0., 3.]]);
    let section = &soup.sections[0];
    assert_eq!(section.uv_transforms, None);
    assert_eq!(section.occlusion_texture, None);
    assert_eq!(section.emissive, [0.; 3]);
    assert!(section.normal_texture.is_some());
}

#[test]
fn without_a_base_colour_the_first_uv_set_wins() {
    let soup = material_triangle(serde_json::json!({
        "normalTexture":{"index":1,"texCoord":1},
        "occlusionTexture":{"index":2}
    }));
    assert_eq!(soup.uvs, [[0., 0.], [1., 0.], [0., 1.]]);
    assert_eq!(soup.sections[0].normal_texture, None);
    assert!(soup.sections[0].occlusion_texture.is_some());
}
