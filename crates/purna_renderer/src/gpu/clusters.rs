// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Static mesh hierarchy and seam-preserving simplification.
use super::{visible, Mat4, Packed, Vec3};
/// Object-space hierarchy over triangle IDs. Leaves reference the original
/// packed vertices so seams, UV sets and material boundaries stay intact.
pub(super) struct Cluster {
    center: Vec3,
    half: Vec3,
    children: Option<Box<[Cluster; 2]>>,
    triangles: Vec<usize>,
}
impl Cluster {
    pub(super) fn build(mesh: &Packed, mut ids: Vec<usize>) -> Self {
        let point = |i: usize| Vec3::from(mesh.vertices[mesh.indices[i] as usize].p);
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for &id in &ids {
            for j in 0..3 {
                let p = point(3 * id + j);
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        let center = (lo + hi) * 0.5;
        let half = (hi - lo) * 0.5 + Vec3::splat(0.0001);
        let children = if ids.len() > 128 {
            let axis = if half.x >= half.y && half.x >= half.z {
                0
            } else if half.y >= half.z {
                1
            } else {
                2
            };
            let mid = ids.len() / 2;
            let coord =
                |i: usize| point(i * 3)[axis] + point(i * 3 + 1)[axis] + point(i * 3 + 2)[axis];
            ids.select_nth_unstable_by(mid, |&a, &b| coord(a).total_cmp(&coord(b)).then(a.cmp(&b)));
            let right = ids.split_off(mid);
            let left = std::mem::take(&mut ids);
            let (a, b) = if mid >= 8192 {
                rayon::join(|| Self::build(mesh, left), || Self::build(mesh, right))
            } else {
                (Self::build(mesh, left), Self::build(mesh, right))
            };
            Some(Box::new([a, b]))
        } else {
            None
        };
        Self {
            center,
            half,
            children,
            triangles: ids,
        }
    }
    pub(super) fn gather(&self, clip: Mat4, out: &mut Vec<usize>) {
        if !visible(clip * Mat4::from_translation(self.center), self.half) {
            return;
        }
        if let Some(pair) = &self.children {
            for node in pair.iter() {
                node.gather(clip, out);
            }
        } else {
            out.extend_from_slice(&self.triangles);
        }
    }
}
impl Packed {
    /// Cluster dense static meshes in object space. Shared seams move together,
    /// while corners retain their own material, normal and texture coordinates.
    pub(super) fn coarse(self, level: u8) -> Self {
        if level == 0 || self.indices.len() < 1536 {
            return self;
        }
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for v in &self.vertices {
            min = min.min(Vec3::from(v.p));
            max = max.max(Vec3::from(v.p));
        }
        let extent = (max - min).max_element();
        if !extent.is_finite() || extent <= 1e-6 {
            return self;
        }
        let cells = super::lod::mesh_cells(level);
        let mut representatives = std::collections::HashMap::new();
        let moved: Vec<_> = self
            .vertices
            .iter()
            .map(|v| {
                let k = ((Vec3::from(v.p) - min) * (cells / extent))
                    .round()
                    .as_ivec3();
                *representatives.entry(k).or_insert(v.p)
            })
            .collect();
        let mut corners = Vec::new();
        for triangle in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = (*triangle).map(|i| moved[i as usize]);
            if a == b || b == c || a == c {
                continue;
            }
            for &i in triangle {
                let mut vertex = self.vertices[i as usize];
                vertex.p = moved[i as usize];
                corners.push(vertex);
            }
        }
        if corners.is_empty() || corners.len() >= self.indices.len() {
            return self;
        }
        Self::build(corners.into_iter())
    }
}
