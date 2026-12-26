//! Voxel terrain: a sparse grid of 4-stud cells, stored in the hidden `Terrain.Voxels` property so
//! saving, undo and the Play snapshot need no special case.
use crate::{ClassName as C, DataModel, InstanceId, Value, MATERIALS};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Edge length of one voxel in studs.
pub const VOXEL: f32 = 4.;
/// Most filled voxels in one place.
pub const MAX_VOXELS: usize = 100_000;
/// Cell coordinates stay inside +-this.
const LIMIT: i32 = 4096;

/// Filled cells, keyed `[y, z, x]` so that runs along X are contiguous.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voxels(BTreeMap<[i32; 3], u8>);

impl Voxels {
    /// Parses `x y z length material;` runs. Malformed runs are skipped.
    pub fn decode(text: &str) -> Self {
        let mut out = Self::default();
        for run in text.split(';') {
            let mut n = run.split_ascii_whitespace().map(str::parse::<i32>);
            let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), Some(Ok(length)), Some(Ok(material))) =
                (n.next(), n.next(), n.next(), n.next(), n.next())
            else {
                continue;
            };
            if material < 0
                || material as usize >= MATERIALS.len()
                || [x, y, z].iter().any(|v| v.saturating_abs() > LIMIT)
            {
                continue;
            }
            for i in 0..length.clamp(0, LIMIT) {
                if out.0.len() >= MAX_VOXELS {
                    return out;
                }
                out.0.insert([y, z, x + i], material as u8);
            }
        }
        out
    }

    pub fn encode(&self) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let mut run: Option<([i32; 3], i32, u8)> = None;
        let mut flush = |run: Option<([i32; 3], i32, u8)>| {
            if let Some(([y, z, x], length, material)) = run {
                let _ = write!(out, "{x} {y} {z} {length} {material};");
            }
        };
        for (&[y, z, x], &material) in &self.0 {
            let extends = matches!(
                run,
                Some((start, length, m))
                    if m == material && start[0] == y && start[1] == z && start[2] + length == x
            );
            if extends {
                if let Some(current) = run.as_mut() {
                    current.1 += 1;
                }
            } else {
                flush(run.replace(([y, z, x], 1, material)));
            }
        }
        flush(run);
        out
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Material of the voxel containing a world point.
    pub fn material_at(&self, p: [f32; 3]) -> Option<u8> {
        let [x, y, z] = p.map(|v| (v / VOXEL).floor() as i32);
        self.0.get(&[y, z, x]).copied()
    }

    /// Sets (or with `None` erases) every voxel whose centre passes `inside` within `half` of
    /// `center`. Fails without changes when the region or the result is too large.
    fn fill(
        &mut self,
        center: [f32; 3],
        half: [f32; 3],
        material: Option<u8>,
        inside: impl Fn([f32; 3]) -> bool,
    ) -> Result<(), &'static str> {
        if !center.iter().chain(&half).all(|v| v.is_finite()) {
            return Err("invalid terrain region");
        }
        let low: [i32; 3] = std::array::from_fn(|i| {
            (((center[i] - half[i]) / VOXEL).floor() as i32).clamp(-LIMIT, LIMIT)
        });
        let high: [i32; 3] = std::array::from_fn(|i| {
            (((center[i] + half[i]) / VOXEL).ceil() as i32).clamp(-LIMIT, LIMIT)
        });
        let cells = (0..3)
            .map(|i| i64::from(high[i] - low[i]).max(0))
            .product::<i64>();
        if cells > 1_000_000 {
            return Err("terrain region is too large");
        }
        let mut next = self.0.clone();
        for y in low[1]..high[1] {
            for z in low[2]..high[2] {
                for x in low[0]..high[0] {
                    let p = [x, y, z].map(|v| (v as f32 + 0.5) * VOXEL);
                    if !inside(std::array::from_fn(|i| p[i] - center[i])) {
                        continue;
                    }
                    match material {
                        Some(m) => {
                            next.insert([y, z, x], m);
                        }
                        None => {
                            next.remove(&[y, z, x]);
                        }
                    }
                }
            }
        }
        if next.len() > MAX_VOXELS {
            return Err("terrain voxel limit reached");
        }
        self.0 = next;
        Ok(())
    }

    /// An oriented box; `axes` are its unit local axes in world space.
    pub fn fill_block(
        &mut self,
        center: [f32; 3],
        axes: [[f32; 3]; 3],
        size: [f32; 3],
        material: Option<u8>,
    ) -> Result<(), &'static str> {
        let half = size.map(|v| v.abs() * 0.5);
        let extent =
            std::array::from_fn(|i| (0..3).map(|a| axes[a][i].abs() * half[a]).sum::<f32>());
        self.fill(center, extent, material, |d| {
            (0..3).all(|a| {
                let along: f32 = (0..3).map(|i| d[i] * axes[a][i]).sum();
                along.abs() <= half[a] + 1e-3
            })
        })
    }

    pub fn paint_ball(
        &mut self,
        center: [f32; 3],
        radius: f32,
        material: u8,
    ) -> Result<(), &'static str> {
        if !center.iter().all(|v| v.is_finite())
            || !radius.is_finite()
            || radius < 0.
            || material as usize >= MATERIALS.len()
        {
            return Err("invalid terrain brush");
        }
        let [cx, cy, cz] = center;
        for (&[y, z, x], value) in &mut self.0 {
            let d = |(cell, origin): (i32, f32)| ((cell as f32 + 0.5) * VOXEL - origin).powi(2);
            if d((x, cx)) + d((y, cy)) + d((z, cz)) <= radius * radius {
                *value = material;
            }
        }
        Ok(())
    }
    pub fn fill_ball(
        &mut self,
        center: [f32; 3],
        radius: f32,
        material: Option<u8>,
    ) -> Result<(), &'static str> {
        let r = radius.abs();
        self.fill(center, [r; 3], material, |d| {
            d.iter().map(|v| v * v).sum::<f32>() <= r * r
        })
    }

    /// A cylinder whose axis is `axes[1]`.
    pub fn fill_cylinder(
        &mut self,
        center: [f32; 3],
        axes: [[f32; 3]; 3],
        height: f32,
        radius: f32,
        material: Option<u8>,
    ) -> Result<(), &'static str> {
        let (half, r) = (height.abs() * 0.5, radius.abs());
        let extent = std::array::from_fn(|i| r + axes[1][i].abs() * half);
        self.fill(center, extent, material, |d| {
            let along: f32 = (0..3).map(|i| d[i] * axes[1][i]).sum();
            let square: f32 = d.iter().map(|v| v * v).sum();
            along.abs() <= half + 1e-3 && square - along * along <= r * r
        })
    }

    /// World-space triangles of every exposed face, grouped by material, wound outwards.
    pub fn triangles(&self) -> BTreeMap<u8, Vec<[f32; 3]>> {
        let mut out: BTreeMap<u8, Vec<[f32; 3]>> = BTreeMap::new();
        for (&[y, z, x], &material) in &self.0 {
            for axis in 0..3 {
                for side in [-1, 1] {
                    let mut near = [x, y, z];
                    near[axis] += side;
                    if self.0.contains_key(&[near[1], near[2], near[0]]) {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let corner = |du: i32, dv: i32| {
                        let mut p = [x, y, z];
                        p[axis] += i32::from(side > 0);
                        p[u] += du;
                        p[v] += dv;
                        p.map(|c| c as f32 * VOXEL)
                    };
                    let quad = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                    let order: [usize; 6] = if side > 0 {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [0, 2, 1, 0, 3, 2]
                    };
                    out.entry(material)
                        .or_default()
                        .extend(order.map(|i| quad[i]));
                }
            }
        }
        out
    }
}

/// Default tint of a terrain material.
pub fn color(material: u8) -> [f32; 3] {
    let rgb: [u8; 3] = match MATERIALS.get(usize::from(material)).copied().unwrap_or("") {
        "Grass" | "LeafyGrass" => [106, 127, 63],
        "Sand" => [143, 126, 95],
        "Sandstone" => [137, 90, 71],
        "Rock" => [102, 108, 111],
        "Slate" => [63, 127, 107],
        "Ground" => [102, 92, 59],
        "Mud" => [58, 46, 36],
        "Snow" => [195, 199, 218],
        "Ice" | "Glacier" => [129, 194, 224],
        "Concrete" | "Pavement" => [127, 127, 127],
        "Brick" => [138, 86, 62],
        "Wood" | "WoodPlanks" => [139, 109, 79],
        "Asphalt" | "Basalt" => [45, 45, 50],
        "CrackedLava" => [232, 156, 74],
        "Limestone" => [206, 173, 148],
        "Cobblestone" => [134, 134, 118],
        "Salt" => [198, 189, 181],
        _ => [163, 162, 165],
    };
    rgb.map(|v| f32::from(v) / 255.)
}

/// The `Terrain` under Workspace.
pub fn find(m: &DataModel) -> Option<InstanceId> {
    m.children(m.service(C::Workspace))
        .iter()
        .copied()
        .find(|&id| m.class(id) == Some(C::Terrain))
}

pub fn read(m: &DataModel, id: InstanceId) -> Voxels {
    match m.property(id, "Voxels") {
        Some(Value::Text(text)) => Voxels::decode(text),
        _ => Voxels::default(),
    }
}

/// Like [`read`] for callers that only look: the last decoded grid is reused while the stored text
/// is unchanged, so `ReadVoxel` does not parse the whole terrain on every call.
pub fn shared(m: &DataModel, id: InstanceId) -> Arc<Voxels> {
    static LAST: Mutex<Option<(String, Arc<Voxels>)>> = Mutex::new(None);
    let Some(Value::Text(text)) = m.property(id, "Voxels") else {
        return Default::default();
    };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((key, voxels)) = last.as_ref() {
        if key == text {
            return voxels.clone();
        }
    }
    let voxels = Arc::new(Voxels::decode(text));
    *last = Some((text.clone(), voxels.clone()));
    voxels
}

/// Meshes of the terrain, one per material, shared by the renderer and physics.
pub type Meshes = Arc<Vec<(u8, crate::Geometry)>>;

/// Builds (or returns the last built) meshes for the terrain's current voxels.
pub fn meshes(m: &DataModel, id: InstanceId) -> Meshes {
    static LAST: Mutex<Option<(String, Meshes)>> = Mutex::new(None);
    let Some(Value::Text(text)) = m.property(id, "Voxels") else {
        return Meshes::default();
    };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((key, meshes)) = last.as_ref() {
        if key == text {
            return meshes.clone();
        }
    }
    let meshes: Meshes = Arc::new(
        Voxels::decode(text)
            .triangles()
            .into_iter()
            .map(|(material, t)| (material, Arc::new(t)))
            .collect(),
    );
    *last = Some((text.clone(), meshes.clone()));
    meshes
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXES: [[f32; 3]; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

    #[test]
    fn fill_encode_decode_and_mesh() {
        let mut v = Voxels::default();
        v.fill_block([4., 2., 2.], AXES, [8., 4., 4.], Some(4))
            .unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v.encode(), "0 0 0 2 4;");
        assert_eq!(Voxels::decode(&v.encode()), v);
        // Two cubes share one face: ten faces, two triangles each.
        assert_eq!(v.triangles()[&4].len(), 10 * 6);
        assert_eq!(v.material_at([5., 1., 1.]), Some(4));
        v.fill_ball([2., 2., 2.], 1., None).unwrap();
        assert_eq!(v.len(), 1);
        assert!(v.fill_block([0.; 3], AXES, [1e6; 3], Some(4)).is_err());
        assert!(Voxels::decode("junk;1 2;0 0 0 1 999;").is_empty());
    }

    #[test]
    #[ignore = "benchmark"]
    fn terrain_cost() {
        let mut v = Voxels::default();
        v.fill_block([0.; 3], AXES, [200., 40., 200.], Some(4))
            .unwrap();
        let mut m = DataModel::new();
        let id = find(&m).expect("terrain");
        m.set_property(id, "Voxels", Value::Text(v.encode()))
            .unwrap();
        let start = std::time::Instant::now();
        let mut hits = 0;
        for i in 0..1000 {
            let at = [(i % 40) as f32 * 4. - 80., 1., 1.];
            hits += usize::from(shared(&m, id).material_at(at).is_some());
        }
        println!(
            "terrain: {} voxels, 1000 ReadVoxel = {:.2} ms ({hits} hits)",
            v.len(),
            start.elapsed().as_secs_f64() * 1000.
        );
    }

    #[test]
    fn shared_grid_follows_edits() {
        let mut m = DataModel::new();
        let id = find(&m).expect("terrain");
        assert!(shared(&m, id).is_empty());
        for (text, filled) in [("0 0 0 1 4;", 1), ("0 0 0 3 4;", 3)] {
            m.set_property(id, "Voxels", Value::Text(text.into()))
                .unwrap();
            assert_eq!(shared(&m, id).len(), filled);
            assert_eq!(*shared(&m, id), read(&m, id));
        }
    }

    #[test]
    fn faces_point_outwards() {
        let mut v = Voxels::default();
        v.fill_ball([2., 2., 2.], 1., Some(0)).unwrap();
        for t in v.triangles()[&0].chunks(3) {
            let e = |a: usize, i: usize| t[a][i] - t[0][i];
            let n = [
                e(1, 1) * e(2, 2) - e(1, 2) * e(2, 1),
                e(1, 2) * e(2, 0) - e(1, 0) * e(2, 2),
                e(1, 0) * e(2, 1) - e(1, 1) * e(2, 0),
            ];
            let out: f32 = (0..3).map(|i| n[i] * (t[0][i] - 2.)).sum();
            assert!(out > 0.);
        }
    }
}
