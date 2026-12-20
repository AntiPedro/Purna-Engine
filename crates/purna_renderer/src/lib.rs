//! Purna's native scene renderer, independent of egui.
mod gpu;
mod mesh;
mod spatial;
pub use glam::Vec3;
use glam::{EulerRot, Mat4, Quat};
pub use gpu::Renderer;
use purna_core::Value::*;
use purna_core::{ClassName as C, DataModel, Geometry};

/// Fly/orbit camera. Angles in radians and distances in studs.
#[derive(Clone, Copy)]
pub struct Camera {
    /// World-space eye position.
    pub eye: Vec3,
    fov: f32,
    yaw: f32,
    pitch: f32,
    distance: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::new(-9., 6., -13.),
            fov: 1.05,
            yaw: 0.6055,
            pitch: -0.30,
            distance: 16.5,
        }
    }
}
impl Camera {
    /// Follow the script-controlled Camera CFrame (local -Z forward).
    pub fn follow(&mut self, m: &DataModel) {
        let Some(id) = m.child(m.service(C::Workspace), "Camera") else {
            return;
        };
        if let Some(Vector3(p)) = m.property(id, "Position") {
            self.eye = Vec3::from(*p);
            let dir = -axis(m, id, 2, true);
            self.yaw = dir.x.atan2(dir.z);
            self.pitch = dir.y.clamp(-0.9999, 0.9999).asin();
        }
        if let Some(Number(n)) = m.property(id, "FieldOfView") {
            self.fov = (*n as f32).clamp(10., 150.).to_radians();
        }
    }
    /// Unit viewing direction.
    pub fn forward(self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (y, h) = self.pitch.sin_cos();
        Vec3::new(s * h, y, c * h)
    }
    /// Update orientation, optionally holding a world-space pivot stationary.
    pub fn rotate(&mut self, dx: f32, dy: f32, orbit: bool) {
        let pivot = self.eye + self.forward() * self.distance;
        self.yaw -= dx;
        self.pitch = (self.pitch - dy).clamp(-1.55, 1.55);
        if orbit {
            self.eye = pivot - self.forward() * self.distance;
        }
    }
    /// Move relative to the view, with Y always vertical.
    pub fn translate(&mut self, delta: Vec3) {
        let f = self.forward();
        self.eye += f * delta.z + Vec3::Y * delta.y + f.cross(Vec3::Y).normalize() * delta.x;
    }
    /// Dolly towards or away from the pivot.
    pub fn zoom(&mut self, amount: f32) {
        let next = (self.distance * (-amount).exp()).clamp(0.3, 2000.);
        self.eye += self.forward() * (self.distance - next);
        self.distance = next;
    }
    /// Right-handed view-projection with WebGPU depth in [0,1].
    pub fn matrix(self, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective(self.fov, aspect, 0.075, 5000.)
            * glam::camera::rh::view::look_to_mat4(self.eye, self.forward(), Vec3::Y)
    }
}
/// Clip a world segment against all six homogeneous WebGPU planes before division.
pub fn clip_line(vp: Mat4, a: Vec3, b: Vec3) -> Option<[Vec3; 2]> {
    let mut a = vp * a.extend(1.);
    let mut b = vp * b.extend(1.);
    use glam::Vec4 as V;
    for plane in [
        V::W + V::X,
        V::W - V::X,
        V::W + V::Y,
        V::W - V::Y,
        V::Z,
        V::W - V::Z,
    ] {
        let (da, db) = (plane.dot(a), plane.dot(b));
        if da < 0. && db < 0. {
            return None;
        }
        if (da < 0.) != (db < 0.) {
            let hit = a.lerp(b, da / (da - db));
            if da < 0. {
                a = hit;
            } else {
                b = hit;
            }
        }
    }
    if a.w <= 0. || b.w <= 0. {
        return None;
    }
    let points = [a.truncate() / a.w, b.truncate() / b.w];
    points.iter().all(|p| p.is_finite()).then_some(points)
}
#[test]
fn clips_behind_eye_and_huge_edges() {
    let c = Camera::default();
    let vp = c.matrix(1.);
    let f = c.forward();
    let back = c.eye - f;
    assert!(clip_line(vp, back, back + Vec3::Y).is_none());
    let edge = clip_line(vp, back, c.eye + f * 5.).unwrap();
    assert!(edge[0].z.abs() < 0.001);
    let p = c.eye + f * 10.;
    let wide = clip_line(vp, p - Vec3::X * 2048., p + Vec3::X * 2048.).unwrap();
    for v in wide {
        assert!(v.x.abs() <= 1.001 && v.y.abs() <= 1.001);
    }
}
fn visible(m: Mat4) -> bool {
    let [x, y, z, w] = [0, 1, 2, 3].map(|i| m.row(i));
    [w + x, w - x, w + y, w - y, z, w - z]
        .iter()
        .all(|p| p.w + 0.5 * p.truncate().abs().element_sum() >= 0.)
}
#[derive(Default)]
struct World {
    tree: spatial::Tree,
    revision: u64,
    hierarchy: u64,
    ids: Vec<InstanceId>,
    slots: std::collections::HashMap<InstanceId, usize>,
    enabled: Vec<bool>,
    casts: Vec<bool>,
    transforms: Vec<Mat4>,
    normals: Vec<Mat4>,
    light_owners: Vec<InstanceId>,
    colors: Vec<[f32; 4]>,
    shapes: Vec<usize>,
    materials: Vec<f32>,
    geometry: Vec<Option<Geometry>>,
    light: [f32; 4],
    local: Vec<[f32; 12]>,
}
impl World {
    fn extract(model: &DataModel) -> Self {
        let mut out = Self::default();
        let number = |id, key, def| match model.property(id, key) {
            Some(Number(x)) => *x as f32,
            _ => def,
        };
        let light = model.service(C::Lighting);
        let angle = (number(light, "ClockTime", 14.) - 12.) * std::f32::consts::PI / 12.;
        out.light = [
            -0.64 * angle.sin(),
            angle.cos(),
            0.47,
            number(light, "Brightness", 2.).clamp(0., 6.) * 0.5,
        ];
        let mut stack = vec![model.service(C::Workspace)];
        while let Some(id) = stack.pop() {
            stack.extend_from_slice(model.children(id));
            if matches!(model.class(id), Some(C::PointLight | C::SpotLight))
                && out.local.len() < 8
                && model.property(id, "Enabled") == Some(&Bool(true))
            {
                if let (Some(Vector3(pos)), Some(Color3([r, g, b]))) =
                    (model.property(id, "Position"), model.property(id, "Color"))
                {
                    let parent = model
                        .parent(id)
                        .and_then(|id| bounds(model, id))
                        .map_or(Vec3::ZERO, |(p, _)| p);
                    let [x, y, z] = (parent + Vec3::from(*pos)).to_array();
                    let [dx, dy, dz] = (-axis(model, id, 2, true)).to_array();
                    let cone = if model.class(id) == Some(C::SpotLight) {
                        (number(id, "Angle", 60.).clamp(2., 178.) * 0.5)
                            .to_radians()
                            .cos()
                    } else {
                        -2.
                    };
                    out.light_owners.extend(model.parent(id));
                    out.local.push([
                        x,
                        y,
                        z,
                        number(id, "Range", 16.).max(0.01),
                        *r,
                        *g,
                        *b,
                        number(id, "Brightness", 3.).max(0.),
                        dx,
                        dy,
                        dz,
                        cone,
                    ]);
                }
            }
            if !matches!(
                model.class(id),
                Some(C::Part | C::MeshPart | C::SpawnLocation)
            ) {
                continue;
            }
            out.insert(model, id);
        }
        out.revision = model.revision();
        out.hierarchy = model.tree_revision();
        out.tree = spatial::Tree::build(
            &out.ids
                .iter()
                .map(|&i| bounds(model, i).unwrap_or_default())
                .collect::<Vec<_>>(),
        );
        out
    }
    fn insert(&mut self, model: &DataModel, id: InstanceId) {
        let slot = self.ids.len();
        self.ids.push(id);
        self.slots.insert(id, slot);
        self.transforms.push(Mat4::IDENTITY);
        self.colors.push([0.; 4]);
        self.materials.push(0.);
        self.shapes.push(0);
        self.geometry.push(None);
        self.enabled.push(true);
        self.casts.push(true);
        self.normals.push(Mat4::IDENTITY);
        self.refresh(model, id, slot);
    }
    fn sync(&mut self, m: &DataModel) {
        if self.revision == m.revision() {
            return;
        }
        let Some(changes) = m.changed_since(self.revision) else {
            *self = Self::extract(m);
            return;
        };
        let structural = self.hierarchy != m.tree_revision();
        let ws = m.service(C::Workspace);
        // Only direct leaf Parts can change membership on this fast path.
        if changes.iter().any(|&id| {
            matches!(
                m.class(id),
                Some(C::Lighting | C::PointLight | C::SpotLight)
            ) || self.light_owners.contains(&id)
                || (structural
                    && id != ws
                    && (m.class(id) != Some(C::Part)
                        || m.parent(id) != Some(ws)
                        || !m.children(id).is_empty()))
        }) {
            *self = Self::extract(m);
            return;
        }
        let dense = changes.len() > self.ids.len() / 4;
        for id in changes {
            if let Some(&slot) = self.slots.get(&id) {
                self.refresh(m, id, slot);
                let b = self.slot_bounds(slot);
                if dense {
                    self.tree.leaf(slot, b)
                } else {
                    self.tree.update(slot, b)
                }
            } else if structural && id != ws {
                self.insert(m, id);
                self.tree.append(self.slot_bounds(self.ids.len() - 1));
            }
        }
        if dense {
            self.tree.refit()
        }
        self.tree.compact();
        self.revision = m.revision();
        self.hierarchy = m.tree_revision();
    }
    fn slot_bounds(&self, i: usize) -> (Vec3, Vec3) {
        let m = self.transforms[i];
        (
            m.w_axis.truncate(),
            (m.x_axis.abs() + m.y_axis.abs() + m.z_axis.abs()).truncate() * 0.5,
        )
    }
    fn visible(&self, vp: Mat4) -> Vec<usize> {
        let mut list = self.tree.visible(vp);
        list.retain(|&i| {
            self.enabled[i] && self.colors[i][3] > 0. && visible(vp * self.transforms[i])
        });
        list
    }
    fn refresh(&mut self, model: &DataModel, id: InstanceId, slot: usize) {
        let vec = |key| match model.property(id, key) {
            Some(Vector3(x)) => Vec3::from(*x),
            _ => Vec3::ZERO,
        };
        let r = vec("Rotation") * (std::f32::consts::PI / 180.);
        let m = Mat4::from_scale_rotation_translation(
            vec("Size").abs().max(Vec3::splat(0.001)),
            Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z),
            vec("Position"),
        );
        let alpha = match model.property(id, "Transparency") {
            Some(Number(v)) => 1. - (*v as f32).clamp(0., 1.),
            _ => 1.,
        };
        self.enabled[slot] = model.property(id, "Visible") != Some(&Bool(false));
        self.casts[slot] = model.property(id, "CastShadow") != Some(&Bool(false));
        let [r, g, b] = match model.property(id, "Color") {
            Some(Color3(c)) => *c,
            _ => [0.9, 0.91, 0.92],
        };
        let old = self.transforms[slot];
        if old.x_axis != m.x_axis || old.y_axis != m.y_axis || old.z_axis != m.z_axis {
            self.normals[slot] = Mat4::from_cols(m.x_axis, m.y_axis, m.z_axis, glam::Vec4::W)
                .inverse()
                .transpose();
        }
        self.transforms[slot] = m;
        self.colors[slot] = [r, g, b, alpha];
        self.materials[slot] = match model.property(id, "Material") {
            Some(Enum(n)) => *n as f32,
            _ => 0.,
        };
        self.shapes[slot] = match model.property(id, "Shape") {
            Some(Enum(n)) if *n < 5 => *n,
            _ => 0,
        };
        self.geometry[slot] = model.geometry(id).cloned();
    }
}
use purna_core::InstanceId;
/// World direction of a gizmo axis in object or global space.
pub fn axis(m: &DataModel, id: InstanceId, index: usize, local: bool) -> Vec3 {
    let v = [Vec3::X, Vec3::Y, Vec3::Z][index.min(2)];
    if local {
        if let Some(Vector3(r)) = m.property(id, "Rotation") {
            let [x, y, z] = r.map(f32::to_radians);
            return Quat::from_euler(EulerRot::XYZ, x, y, z) * v;
        }
    }
    v
}
/// Center and world axis half extents of an instance.
pub fn bounds(m: &DataModel, id: InstanceId) -> Option<(Vec3, Vec3)> {
    let (Some(Vector3(p)), Some(Vector3(size))) =
        (m.property(id, "Position"), m.property(id, "Size"))
    else {
        return None;
    };
    let r = match m.property(id, "Rotation") {
        Some(Vector3(r)) => Vec3::from(*r) * std::f32::consts::PI / 180.,
        _ => Vec3::ZERO,
    };
    let q = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
    let half = (q * Vec3::X * size[0]).abs()
        + (q * Vec3::Y * size[1]).abs()
        + (q * Vec3::Z * size[2]).abs();
    Some((Vec3::from(*p), half * 0.5))
}
/// Closest visible Workspace bounding box hit in front of the eye.
pub fn pick(
    m: &DataModel,
    eye: Vec3,
    dir: Vec3,
    skip: Option<InstanceId>,
) -> Option<(InstanceId, f32)> {
    let mut stack = vec![m.service(C::Workspace)];
    let mut hit = None;
    let mut best = f32::INFINITY;
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(m.children(id));
        if Some(id) == skip || matches!(m.property(id, "Visible"), Some(Bool(false))) {
            continue;
        }
        let Some((p, h)) = bounds(m, id) else {
            continue;
        };
        let mut near = 0f32;
        let mut far = best;
        for i in 0..3 {
            let delta = p[i] - eye[i];
            if dir[i].abs() < 1e-7 {
                if delta.abs() > h[i] {
                    far = -1.;
                }
                continue;
            }
            let a = (delta - h[i]) / dir[i];
            let b = (delta + h[i]) / dir[i];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        if near <= far && near < best {
            best = near;
            hit = Some((id, near));
        }
    }
    hit
}
impl Camera {
    /// Retain orientation and frame a selection.
    pub fn frame(&mut self, m: &DataModel, id: InstanceId) {
        if let Some((p, h)) = bounds(m, id) {
            self.distance = (h.length() * 2.4).max(3.);
            self.eye = p - self.forward() * self.distance;
        }
    }
    /// Place a new instance on the center-ray support, or on its duplicate source.
    pub fn place(
        self,
        m: &mut DataModel,
        id: InstanceId,
        source: Option<InstanceId>,
    ) -> Result<(), purna_core::CoreError> {
        let Some((_, half)) = bounds(m, id) else {
            return Ok(());
        };
        let dir = self.forward();
        let mut pos = self.eye + dir * 15.;
        pos.y = 0.;
        let hit = source
            .map(|i| (i, 0.))
            .or_else(|| pick(m, self.eye, dir, Some(id)));
        if let Some((support, t)) = hit {
            if let Some((center, h)) = bounds(m, support) {
                pos = if source.is_some() || h.x.max(h.z) <= 6. {
                    center
                } else {
                    self.eye + dir * t
                };
                pos.y = center.y + h.y;
            }
        }
        let mut stack = vec![m.service(C::Workspace)];
        let mut spans = vec![];
        while let Some(k) = stack.pop() {
            stack.extend_from_slice(m.children(k));
            if k == id || matches!(m.property(k, "Visible"), Some(Bool(false))) {
                continue;
            }
            if let Some((p, h)) = bounds(m, k) {
                let d = (p - pos).abs();
                if d.x < h.x + half.x && d.z < h.z + half.z {
                    spans.push((p.y - h.y, p.y + h.y));
                }
            }
        }
        spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (bottom, top) in spans {
            if bottom < pos.y + 2. * half.y {
                pos.y = pos.y.max(top)
            }
        }
        pos.y += half.y;
        m.set_property(id, "Position", Vector3(pos.to_array()))
    }
}
/// Adapter-independent renderer sync benchmark; no physics, GPU or frame pacing.
pub fn bench_sync() -> Result<(), purna_core::CoreError> {
    for spawn in [0, 6] {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let mut ids = Vec::new();
        for _ in 0..1700 {
            ids.push(m.create(C::Part, ws)?)
        }
        let mut world = World::extract(&m);
        let mut samples = Vec::new();
        for frame in 0..330 {
            for _ in 0..spawn {
                ids.push(m.create(C::Part, ws)?)
            }
            for (i, &id) in ids.iter().enumerate() {
                m.set_property(
                    id,
                    "Position",
                    Vector3([(i % 64) as f32, frame as f32 * 0.01, (i / 64) as f32]),
                )?;
            }
            let start = std::time::Instant::now();
            world.sync(&m);
            std::hint::black_box(&world);
            if frame >= 30 {
                samples.push(start.elapsed().as_secs_f64() * 1000.)
            }
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "renderer_sync initial=1700 spawn={spawn} frames=300 median_ms={:.4} p95_ms={:.4}",
            samples[149], samples[284]
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frustum() {
        let c = Camera::default();
        let vp = c.matrix(2.);
        assert!(visible(vp));
        assert!(!visible(
            vp * Mat4::from_translation(c.eye - c.forward() * 10.)
        ));
        assert_eq!(World::extract(&DataModel::new()).visible(vp).len(), 2);
    }
    #[test]
    fn extraction_tracks_nested_parts() -> Result<(), purna_core::CoreError> {
        let mut d = DataModel::new();
        let vp = Camera::default().matrix(2.);
        let group = d.create(C::Model, d.service(C::Workspace))?;
        let id = d.create(C::Part, group)?;
        d.set_property(id, "Shape", Enum(4))?;
        d.set_property(id, "Material", Enum(2))?;
        let w = World::extract(&d);
        let i = w.shapes.iter().position(|s| *s == 4).unwrap();
        assert_eq!(w.materials[i], 2.);
        d.set_property(id, "Visible", Bool(false))?;
        assert_eq!(World::extract(&d).visible(vp).len(), 2);
        Ok(())
    }
    #[test]
    fn appended_parts_match_extraction() -> Result<(), purna_core::CoreError> {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let mut w = World::extract(&m);
        let vp = Camera::default().matrix(1.);
        for i in 0..140 {
            let id = m.create(C::Part, ws)?;
            m.set_property(id, "Position", Vector3([i as f32, 1., 0.]))?;
            w.sync(&m);
            assert!(w.slots.contains_key(&id));
        }
        let fresh = World::extract(&m);
        let visible = |world: &World| {
            world
                .visible(vp)
                .into_iter()
                .map(|i| world.ids[i])
                .collect::<std::collections::BTreeSet<_>>()
        };
        assert_eq!(visible(&fresh), visible(&w));
        let id = *w.ids.last().unwrap();
        m.destroy(id)?;
        w.sync(&m);
        assert!(!w.slots.contains_key(&id));
        Ok(())
    }
    #[test]
    fn orbit() {
        let mut c = Camera::default();
        let p = c.eye + c.forward() * c.distance;
        c.rotate(0.8, 0.3, true);
        assert!((c.eye + c.forward() * c.distance - p).length() < 0.001);
        assert!(c.matrix(1.).project_point3(p).truncate().length() < 0.001);
    }
}
