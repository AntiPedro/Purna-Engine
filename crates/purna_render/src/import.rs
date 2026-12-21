use glam::{Mat4, Vec3};
use std::path::Path;
const MAX: usize = 300_000;
/// Static triangle geometry normalized to unit bounds.
pub struct Geometry {
    /// Unindexed local triangle vertices.
    pub vertices: Vec<[f32; 3]>,
    /// Suggested size preserving the source aspect ratio.
    pub size: [f32; 3],
}
fn obj(text: &str) -> Result<Vec<Vec3>, String> {
    let mut vertices = vec![];
    let mut output = vec![];
    for line in text.lines() {
        let mut words = line.split('#').next().unwrap_or("").split_whitespace();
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
            Some("f") => {
                let mut first = None;
                let mut prev = None;
                for raw in words {
                    let index = raw
                        .split('/')
                        .next()
                        .and_then(|v| v.parse::<i64>().ok())
                        .ok_or("Invalid OBJ index")?;
                    let index = if index < 0 {
                        vertices.len() as i64 + index
                    } else {
                        index - 1
                    };
                    let vertex = *vertices.get(index as usize).ok_or("Missing OBJ vertex")?;
                    if let (Some(a), Some(b)) = (first, prev) {
                        if output.len() >= MAX {
                            return Err("Over 100k triangles".into());
                        }
                        output.extend([a, b, vertex]);
                    }
                    if first.is_none() {
                        first = Some(vertex);
                    } else {
                        prev = Some(vertex);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(output)
}
pub(super) fn buffers(bytes: &[u8], root: &Path) -> Result<(gltf::Gltf, Vec<Vec<u8>>), String> {
    let file = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    use base64::Engine;
    use gltf::buffer::Source;
    let mut buffers = vec![];
    let mut budget = 16 * 1024 * 1024usize;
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
                    || path.metadata().map_err(|e| e.to_string())?.len() > budget as u64
                {
                    return Err("Expected local .bin under mesh directory".into());
                }
                std::fs::read(path).map_err(|e| e.to_string())?
            }
        };
        budget = budget
            .checked_sub(data.len())
            .ok_or("Buffers exceed 16 MiB")?;
        if data.len() < buffer.length() {
            return Err("Truncated glTF buffer".into());
        }
        buffers.push(data);
    }
    Ok((file, buffers))
}
fn gltf_mesh(bytes: &[u8], root: &Path) -> Result<Vec<Vec3>, String> {
    let (file, buffers) = buffers(bytes, root)?;
    let mut output = vec![];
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
                instances.push((mesh, transform));
            }
            stack.extend(node.children().map(|child| (child, transform)));
        }
    } else {
        instances.extend(file.meshes().map(|mesh| (mesh, Mat4::IDENTITY)));
    }
    for (mesh, transform) in instances {
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let positions = reader.read_positions().ok_or("Missing positions")?;
            if positions.len() > MAX {
                return Err("Over 300k vertices".into());
            }
            let start = output.len();
            let positions: Vec<_> = positions
                .map(|p| transform.transform_point3(Vec3::from_array(p)))
                .collect();
            if let Some(indices) = reader.read_indices() {
                for i in indices.into_u32() {
                    if output.len() >= MAX {
                        return Err("Over 100k triangles".into());
                    }
                    output.push(*positions.get(i as usize).ok_or("Invalid index")?);
                }
            } else {
                output.extend(positions);
            }
            if output.len() > MAX || output.len() % 3 != 0 {
                return Err("Invalid glTF triangle count".into());
            }
            if transform.determinant() < 0. {
                for triangle in output[start..].as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
            }
        }
    }
    Ok(output)
}
/// Load static OBJ or glTF 2.0 triangles from a local asset.
pub fn load(path: &Path) -> Result<Geometry, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
        return Err("Select a file up to 16 MiB".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let points = match path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "obj" => obj(std::str::from_utf8(&bytes).map_err(|e| e.to_string())?)?,
        "glb" | "gltf" => gltf_mesh(
            &bytes,
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?,
        _ => return Err("Expected .obj, .gltf or .glb".into()),
    };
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
    Ok(Geometry {
        size: (span * (5. / span.max_element()))
            .max(Vec3::splat(0.05))
            .to_array(),
        vertices: points
            .into_iter()
            .map(|v| ((v - center) / span).to_array())
            .collect(),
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
