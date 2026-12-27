pub mod animation;
pub mod blend;
pub mod clips;
pub mod import;
use glam::Vec3;
/// Unindexed triangle list in local coordinates.
pub struct Mesh {
    /// Three positions per face.
    pub positions: Vec<[f32; 3]>,
    /// Flat normals in vertex order.
    pub normals: Vec<[f32; 3]>,
}
impl Mesh {
    /// Number of vertices in the draw.
    pub fn count_vertices(&self) -> usize {
        self.positions.len()
    }
}
/// Unit-size ramp or corner ramp with separate vertices for hard edges.
pub fn wedge(corner: bool) -> Mesh {
    let p = [
        [-1., -1., -1.],
        [1., -1., -1.],
        [1., -1., 1.],
        [-1., -1., 1.],
        [-1., 1., 1.],
        [1., 1., 1.],
    ]
    .map(|a| Vec3::from_array(a) * 0.5);
    let faces: &[[usize; 3]] = if corner {
        &[
            [0, 1, 2],
            [0, 2, 3],
            [0, 1, 4],
            [1, 2, 4],
            [2, 3, 4],
            [3, 0, 4],
        ]
    } else {
        &[
            [0, 1, 2],
            [0, 2, 3],
            [0, 1, 5],
            [0, 5, 4],
            [0, 3, 4],
            [1, 2, 5],
            [2, 3, 4],
            [2, 4, 5],
        ]
    };
    let center = if corner {
        Vec3::new(-0.1, -0.3, 0.1)
    } else {
        Vec3::new(0., -0.2, 0.2)
    };
    let mut positions = vec![];
    for &[i, j, k] in faces {
        let (a, mut b, mut c) = (p[i], p[j], p[k]);
        if (b - a).cross(c - a).dot(a - center) < 0. {
            std::mem::swap(&mut b, &mut c)
        }
        positions.extend([a, b, c].map(|v| v.to_array()));
    }
    let normals = positions
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|t| {
            let a = Vec3::from(t[0]);
            let n = (Vec3::from(t[1]) - a)
                .cross(Vec3::from(t[2]) - a)
                .normalize_or_zero();
            [n.to_array(); 3]
        })
        .collect();
    Mesh { positions, normals }
}
#[test]
fn mesh_counts() {
    assert_eq!(wedge(false).count_vertices(), 24);
    assert_eq!(wedge(true).count_vertices(), 18);
}

/// Keep small models sequential and preserve vertex order for indexed meshes.
fn map_vertices<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync + Send) -> Vec<R> {
    use rayon::prelude::*;
    if items.len() < 8192 {
        items.iter().map(f).collect()
    } else {
        items.par_iter().with_min_len(4096).map(f).collect()
    }
}

#[test]
fn vertex_mapping_preserves_indices_across_chunk_boundaries() {
    for n in [0usize, 8191, 8192, 32769] {
        let input: Vec<_> = (0..n).collect();
        assert_eq!(
            map_vertices(&input, |&i| i * 3),
            (0..n).map(|i| i * 3).collect::<Vec<_>>()
        );
    }
}
