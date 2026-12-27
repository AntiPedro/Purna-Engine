//! Purna's native scene renderer, independent of egui.
#[cfg(test)]
mod bench;
mod cull;
mod effects;
mod extraction;
mod gpu;
#[cfg(test)]
mod gpu_tests;
mod lod;
mod materials;
mod mesh;
mod ocean;
mod ocean_foam;
mod ocean_gpu;
mod post;
mod skin;
mod sprites;
pub use sprites::{Sprite, CROSS, DISC};
mod spatial;
mod textures;
pub use glam;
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
/// Local half extents of the unit primitives.
const UNIT: Vec3 = Vec3::splat(0.5);
/// Symmetric local bound of custom geometry. Never smaller than a flat sliver.
fn half_extent(geometry: &[[f32; 3]]) -> Vec3 {
    geometry
        .iter()
        .fold(Vec3::ZERO, |h, &p| h.max(Vec3::from(p).abs()))
}
/// Box test in local space: `m` is view-projection times model, `half` the local half extents.
fn visible(m: Mat4, half: Vec3) -> bool {
    let [x, y, z, w] = [0, 1, 2, 3].map(|i| m.row(i));
    [w + x, w - x, w + y, w - y, z, w - z]
        .iter()
        .all(|p| p.w + p.truncate().abs().dot(half) >= 0.)
}
/// Asset address, clip name and time bits.
type PoseKey = (usize, String, u32);
#[derive(Clone)]
struct SurfaceMap {
    file: String,
    image: Option<std::sync::Arc<Vec<u8>>>,
    face: Option<usize>,
    repeat: [f32; 2],
    rotation: [f32; 2],
    tiles: Option<[f32; 3]>,
    offset: [f32; 2],
    tint: [f32; 4],
    overlay: bool,
}
impl SurfaceMap {
    fn read(m: &DataModel, id: InstanceId, key: &str) -> Option<Self> {
        use purna_core::gui;
        let Some(Text(path)) = m.property(id, key) else {
            return None;
        };
        if path.is_empty() {
            return None;
        }
        let face = (key == "Texture").then(|| gui::choice(m, id, "Face", 5));
        let tint = if face.is_some() {
            let [r, g, b] = gui::vector(m, id, "Color3");
            [
                r,
                g,
                b,
                1. - gui::number(m, id, "Transparency", 0.).clamp(0., 1.),
            ]
        } else {
            [1.; 4]
        };
        let mut repeat = [
            gui::number(m, id, "TextureRepeatU", 1.),
            gui::number(m, id, "TextureRepeatV", 1.),
        ];
        let mut offset = [
            gui::number(m, id, "TextureOffsetU", 0.),
            gui::number(m, id, "TextureOffsetV", 0.),
        ];
        let (sin, cos) = gui::number(m, id, "TextureRotation", 0.)
            .to_radians()
            .sin_cos();
        let tile = gui::number(m, id, "TextureTileSize", 0.);
        let tiles =
            (tile > 0. && m.class(id) == Some(C::Part) && gui::choice(m, id, "Shape", 0) == 0)
                .then(|| gui::vector(m, id, "Size").map(|s| s.abs() / tile.max(0.01)));
        if m.class(id) == Some(C::Texture) {
            let [x, y, z] = gui::vector(m, m.parent(id)?, "Size").map(f32::abs);
            let spans = match face? % 3 {
                0 => [z, y],
                1 => [x, z],
                _ => [x, y],
            };
            for (i, (tile, shift)) in [
                ("StudsPerTileU", "OffsetStudsU"),
                ("StudsPerTileV", "OffsetStudsV"),
            ]
            .into_iter()
            .enumerate()
            {
                let width = gui::number(m, id, tile, 2.).max(0.001);
                repeat[i] = spans[i] / width;
                offset[i] = -gui::number(m, id, shift, 0.) / width;
            }
        }
        Some(Self {
            file: path.clone(),
            image: m.texture_image(id).cloned(),
            face,
            repeat,
            rotation: [sin, cos],
            tiles,
            offset,
            tint,
            overlay: key != "ColorMap" || m.property(id, "AlphaMode") == Some(&Enum(0)),
        })
    }
}
/// How a slot's surface differs from the plain part material.
#[derive(Clone, Default)]
struct Look {
    /// Imported UVs, materials and images.
    asset: Option<std::sync::Arc<purna_core::asset::MeshAsset>>,
    maps: Vec<SurfaceMap>,
}
impl Look {
    fn is_plain(&self) -> bool {
        self.asset.is_none() && self.maps.is_empty()
    }
    fn key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        if self.is_plain() {
            return 0;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.asset
            .as_ref()
            .map_or(0, |a| std::sync::Arc::as_ptr(a) as usize)
            .hash(&mut h);
        for map in &self.maps {
            map.file.hash(&mut h);
            map.image.as_ref().map(std::sync::Arc::as_ptr).hash(&mut h);
            map.face.hash(&mut h);
            map.repeat.map(f32::to_bits).hash(&mut h);
            map.rotation.map(f32::to_bits).hash(&mut h);
            map.tiles.map(|v| v.map(f32::to_bits)).hash(&mut h);
            map.offset.map(f32::to_bits).hash(&mut h);
            map.tint.map(f32::to_bits).hash(&mut h);
            map.overlay.hash(&mut h);
        }
        h.finish()
    }
}
#[derive(Default)]
struct World {
    looks: Vec<Look>,
    /// Last CPU-skinned geometry per slot, so an unchanged pose keeps its allocation.
    poses: std::collections::HashMap<usize, (PoseKey, Geometry)>,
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
    reflection: Vec<[f32; 2]>,
    geometry: Vec<Option<Geometry>>,
    /// Local half extents of each slot's mesh.
    half: Vec<Vec3>,
    /// Clip-wide bound of the geometry that is currently skinned.
    posed: Option<(Geometry, Vec3)>,
    light: [f32; 4],
    /// Fog colour (rgb, unused) followed by start, end, atmosphere density (negative: none).
    fog: [f32; 8],
    /// Horizon (rgb, star amount), zenith (rgb, sun cosine), cloud colour, cloud (edge, strength).
    sky: [f32; 16],
    local: Vec<[f32; 12]>,
}
impl World {
    fn extract(model: &DataModel) -> Self {
        let mut out = Self::default();
        let number = |id, key, def| match model.property(id, key) {
            Some(Number(x)) => *x as f32,
            _ => def,
        };
        out.environment(model);
        let mut parts = Vec::new();
        let mut stack = vec![model.service(C::Workspace)];
        while let Some(id) = stack.pop() {
            stack.extend_from_slice(model.children(id));
            if matches!(model.class(id), Some(C::SurfaceLight))
                && out.local.len() < 8
                && model.property(id, "Enabled") == Some(&Bool(true))
            {
                if let Some(lamp) = effects::surface_light(model, id) {
                    out.light_owners.extend(model.parent(id));
                    out.local.push(lamp);
                }
            }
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
            if !model.class(id).is_some_and(|c| c.is_base_part()) {
                continue;
            }
            parts.push(id);
        }
        extraction::run(model, &parts, |id, row| out.insert(model, id, row));
        out.terrain(model);
        out.revision = model.revision();
        out.hierarchy = model.tree_revision();
        out.tree = spatial::Tree::build(
            &(0..out.ids.len())
                .map(|i| out.slot_bounds(i))
                .collect::<Vec<_>>(),
        );
        out
    }
    /// Sun and fog: cheap to refresh, independent of the number of parts.
    fn environment(&mut self, model: &DataModel) {
        self.environment_values(model);
        if model.property(model.service(C::Lighting), "FogEnabled") == Some(&Bool(false)) {
            // Start and end beyond the far plane, and no atmosphere density.
            self.fog[4..8].copy_from_slice(&[1e9, 2e9, -1., 0.]);
        }
    }
    fn environment_values(&mut self, model: &DataModel) {
        let number = |id, key, def| match model.property(id, key) {
            Some(Number(x)) => *x as f32,
            _ => def,
        };
        let light = model.service(C::Lighting);
        let angle = (number(light, "ClockTime", 14.) - 12.) * std::f32::consts::PI / 12.;
        self.light = [
            -0.64 * angle.sin(),
            angle.cos(),
            0.47,
            number(light, "Brightness", 2.).clamp(0., 6.) * 0.5,
        ];
        let atmosphere = model
            .children(light)
            .iter()
            .copied()
            .find(|&i| model.class(i) == Some(C::Atmosphere));
        let (source, key, fallback) = match atmosphere {
            Some(id) => (id, "Color", [0.7843, 0.6667, 0.4235]),
            None => (light, "FogColor", [0.75; 3]),
        };
        let [r, g, b] = match model.property(source, key) {
            Some(Color3(c)) => *c,
            _ => fallback,
        };
        let start = number(light, "FogStart", 0.).max(0.);
        let end = number(light, "FogEnd", 100_000.).max(0.);
        let density = atmosphere.map_or(-1., |id| number(id, "Density", 0.395).clamp(0., 1.));
        self.fog = [r, g, b, 0., start, end, density, 0.];
        self.sky = effects::sky(model, self.light[1]);
    }
    /// One slot per terrain material. They share the Terrain id and are not in `slots`; any
    /// terrain change rebuilds the world.
    fn terrain(&mut self, model: &DataModel) {
        let Some(id) = purna_core::terrain::find(model) else {
            return;
        };
        for (material, geometry) in purna_core::terrain::meshes(model, id).iter() {
            let [r, g, b] = purna_core::terrain::color(*material);
            self.ids.push(id);
            self.looks.push(Look::default());
            self.transforms.push(Mat4::IDENTITY);
            self.colors.push([r, g, b, 1.]);
            self.materials.push(f32::from(*material));
            self.reflection.push([0.; 2]);
            self.shapes.push(0);
            self.half.push(half_extent(geometry));
            self.geometry.push(Some(geometry.clone()));
            self.enabled.push(true);
            self.casts.push(true);
            self.normals.push(Mat4::IDENTITY);
        }
    }
    /// The MeshPart's vertices at its `AnimationClip`/`AnimationTime`, when it has that clip.
    fn posed_geometry(
        &mut self,
        model: &DataModel,
        id: InstanceId,
        slot: usize,
    ) -> Option<Geometry> {
        let asset = model.asset(id)?;
        let rig = asset.rig.as_ref()?;
        let text = |key| match model.property(id, key) {
            Some(Text(t)) => t.as_str(),
            _ => "",
        };
        let clip = text("AnimationClip");
        let (layer_text, ik_text) = (text("AnimationLayers"), text("AnimationIK"));
        let blended = !layer_text.is_empty() || !ik_text.is_empty();
        if clip.is_empty() && !blended {
            return None;
        }
        let time = match model.property(id, "AnimationTime") {
            Some(Number(t)) => *t as f32,
            _ => 0.,
        };
        let vector = |key| match model.property(id, key) {
            Some(Vector3(v)) => glam::Vec3::from_array(*v),
            _ => glam::Vec3::ZERO,
        };
        let label = if blended {
            // IK targets are in world space, so the part transform is part of the pose.
            format!(
                "{clip}|{layer_text}|{ik_text}|{}|{}|{}",
                vector("Position"),
                vector("Rotation"),
                vector("Size")
            )
        } else {
            clip.to_string()
        };
        let key = (
            std::sync::Arc::as_ptr(asset) as usize,
            label,
            time.to_bits(),
        );
        if let Some((found, geometry)) = self.poses.get(&slot) {
            if *found == key {
                return Some(geometry.clone());
            }
        }
        let geometry: Geometry = std::sync::Arc::new(if blended {
            let mut layers = purna_core::anim::parse_layers(layer_text);
            if layers.is_empty() && !clip.is_empty() {
                layers.push(purna_core::anim::Layer {
                    priority: 0.,
                    weight: 1.,
                    time,
                    clip: clip.to_string(),
                });
            }
            let r = vector("Rotation") * (std::f32::consts::PI / 180.);
            let turn = glam::Quat::from_euler(glam::EulerRot::XYZ, r.x, r.y, r.z);
            let (position, size) = (
                vector("Position"),
                vector("Size").max(glam::Vec3::splat(0.01)),
            );
            let goals = purna_core::anim::parse_ik(ik_text);
            let goals: Vec<_> = goals
                .iter()
                .map(|g| purna_render::blend::Goal {
                    bone: &g.bone,
                    target: turn.inverse() * (glam::Vec3::from_array(g.target) - position) / size,
                    weight: g.weight,
                })
                .collect();
            purna_render::blend::pose_blended(rig, &layers, &goals)?
        } else {
            purna_render::animation::pose(rig, clip, time)?
        });
        self.poses.insert(slot, (key, geometry.clone()));
        Some(geometry)
    }
    fn insert(&mut self, model: &DataModel, id: InstanceId, row: extraction::Components) {
        let slot = self.ids.len();
        self.ids.push(id);
        self.looks.push(Look::default());
        self.slots.insert(id, slot);
        self.transforms.push(Mat4::IDENTITY);
        self.colors.push([0.; 4]);
        self.materials.push(0.);
        self.reflection.push([0.; 2]);
        self.shapes.push(0);
        self.geometry.push(None);
        self.half.push(UNIT);
        self.enabled.push(true);
        self.casts.push(true);
        self.normals.push(Mat4::IDENTITY);
        self.refresh(model, id, slot, row);
    }
    fn sync(&mut self, m: &DataModel) {
        if self.revision == m.revision() {
            return;
        }
        let Some(changes) = m.changed_since(self.revision) else {
            self.rebuild(m);
            return;
        };
        let structural = self.hierarchy != m.tree_revision();
        let append_only = m.only_part_appends_since(self.hierarchy);
        let ws = m.service(C::Workspace);
        // Only direct leaf Parts can change membership on this fast path.
        // Lighting and Atmosphere edits (a script animating fog) must not rebuild the world.
        if changes.iter().any(|&id| {
            matches!(
                m.class(id),
                Some(C::Lighting | C::Atmosphere | C::Sky | C::Clouds)
            )
        }) {
            self.environment(m);
        }
        if changes.iter().any(|&id| {
            matches!(
                m.class(id),
                Some(
                    C::PointLight
                        | C::SpotLight
                        | C::SurfaceLight
                        | C::Terrain
                        | C::SurfaceAppearance
                        | C::Texture
                        | C::Decal
                )
            ) || self.light_owners.contains(&id)
                || (structural
                    && !append_only
                    && id != ws
                    && !matches!(m.class(id), Some(C::Lighting))
                    && (m.class(id) != Some(C::Part)
                        || m.parent(id) != Some(ws)
                        || !m.children(id).is_empty()))
        }) {
            self.rebuild(m);
            return;
        }
        let dense = changes.len() > self.ids.len() / 4;
        let mut dirty = Vec::with_capacity(changes.len());
        for id in changes {
            let id = if m.class(id).is_some_and(C::is_visual_mesh) {
                m.parent(id).unwrap_or(id)
            } else {
                id
            };
            if let Some(&slot) = self.slots.get(&id) {
                if dense
                    && m.motion_only_since(id, self.revision)
                    && m.class(id) == Some(C::Part)
                    && m.children(id).is_empty()
                    && m.asset(id).is_none()
                {
                    let vec = |key| Vec3::from(purna_core::gui::vector(m, id, key));
                    let r = vec("Rotation") * (std::f32::consts::PI / 180.);
                    let rotation = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
                    let scale = vec("Size")
                        .abs()
                        .clamp(Vec3::splat(0.001), Vec3::splat(1e6));
                    self.set_transform(
                        slot,
                        Mat4::from_scale_rotation_translation(scale, rotation, vec("Position")),
                    );
                    self.tree.leaf(slot, self.slot_bounds(slot));
                } else {
                    dirty.push(id);
                }
            } else if structural && m.class(id) == Some(C::Part) && m.parent(id) == Some(ws) {
                dirty.push(id);
            }
        }
        extraction::run(m, &dirty, |id, row| {
            if let Some(&slot) = self.slots.get(&id) {
                self.refresh(m, id, slot, row);
                let b = self.slot_bounds(slot);
                if dense {
                    self.tree.leaf(slot, b)
                } else {
                    self.tree.update(slot, b)
                }
            } else {
                self.insert(m, id, row);
                self.tree.append(self.slot_bounds(self.ids.len() - 1));
            }
        });
        if dense {
            self.tree.refit()
        }
        self.tree.compact();
        self.revision = m.revision();
        self.hierarchy = m.tree_revision();
    }
    fn rebuild(&mut self, m: &DataModel) {
        let posed = self.posed.take();
        *self = Self::extract(m);
        self.pose(posed);
    }
    fn local_half(&self, i: usize) -> Vec3 {
        match (&self.geometry[i], &self.posed) {
            (Some(g), Some((p, half))) if std::sync::Arc::ptr_eq(g, p) => self.half[i].max(*half),
            _ => self.half[i],
        }
    }
    /// Change which geometry is skinned and refit the affected leaves.
    fn pose(&mut self, posed: Option<(Geometry, Vec3)>) {
        let old = std::mem::replace(&mut self.posed, posed);
        for i in 0..self.ids.len() {
            let touched = |p: &Option<(Geometry, Vec3)>| matches!((&self.geometry[i], p), (Some(g), Some((p, _))) if std::sync::Arc::ptr_eq(g, p));
            if touched(&old) || touched(&self.posed) {
                let b = self.slot_bounds(i);
                self.tree.update(i, b);
            }
        }
    }
    fn bounds_under(&self, i: usize, m: Mat4) -> (Vec3, Vec3) {
        let h = self.local_half(i);
        (
            m.w_axis.truncate(),
            (m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z).truncate(),
        )
    }
    fn slot_bounds(&self, i: usize) -> (Vec3, Vec3) {
        self.bounds_under(i, self.transforms[i])
    }
    /// Slots whose mesh reaches into the frustum, using the matrices that will be drawn.
    fn visible(&self, vp: Mat4, display: &[Option<(Mat4, Mat4)>]) -> Vec<usize> {
        let mut list = self.tree.visible(vp);
        list.retain(|&i| {
            let model = display
                .get(i)
                .copied()
                .flatten()
                .map_or(self.transforms[i], |d| d.0);
            self.enabled[i] && self.colors[i][3] > 0. && visible(vp * model, self.local_half(i))
        });
        list
    }
    fn set_transform(&mut self, slot: usize, m: Mat4) {
        let old = self.transforms[slot];
        if old.x_axis != m.x_axis || old.y_axis != m.y_axis || old.z_axis != m.z_axis {
            self.normals[slot] = Mat4::from_cols(m.x_axis, m.y_axis, m.z_axis, glam::Vec4::W)
                .inverse()
                .transpose();
        }
        self.transforms[slot] = m;
    }
    fn refresh(
        &mut self,
        model: &DataModel,
        id: InstanceId,
        slot: usize,
        row: extraction::Components,
    ) {
        let m = row.transform;
        self.enabled[slot] = row.enabled;
        self.casts[slot] = row.casts;
        self.colors[slot] = row.color;
        self.materials[slot] = row.material;
        self.shapes[slot] = row.shape;
        self.reflection[slot] = row.reflection;
        self.looks[slot] = row.look;
        self.set_transform(slot, m);
        let posed = self.posed_geometry(model, id, slot);
        let geometry = posed.as_ref().or_else(|| model.geometry(id));
        let same = match (&self.geometry[slot], geometry) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.half[slot] = geometry.map_or(UNIT, |g| half_extent(g));
            self.geometry[slot] = geometry.cloned();
        }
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
impl World {
    fn pick(&self, eye: Vec3, dir: Vec3, skip: Option<InstanceId>) -> Option<(InstanceId, f32)> {
        self.ray_hit(eye, dir, skip, 0.)
    }
    fn occludes(&self, eye: Vec3, point: Vec3) -> bool {
        let ray = point - eye;
        let distance = ray.length();
        distance > 0.001
            && self
                .ray_hit(eye, ray / distance, None, 0.99)
                .is_some_and(|(_, t)| t < distance - 0.001)
    }
    fn ray_hit(
        &self,
        eye: Vec3,
        dir: Vec3,
        skip: Option<InstanceId>,
        alpha: f32,
    ) -> Option<(InstanceId, f32)> {
        self.tree
            .ray(eye, dir, |slot, _| {
                if !self.enabled[slot]
                    || self.colors[slot][3] <= alpha
                    || Some(self.ids[slot]) == skip
                {
                    return None;
                }
                let positions = self.geometry[slot]
                    .as_deref()
                    .unwrap_or_else(|| &mesh::PRIMITIVES[self.shapes[slot]].positions);
                mesh::hit(positions, self.transforms[slot], eye, dir)
            })
            .map(|(i, t)| (self.ids[i], t))
    }
}
/// Closest visible Workspace triangle along the ray at the committed pose.
pub fn pick(
    m: &DataModel,
    eye: Vec3,
    dir: Vec3,
    skip: Option<InstanceId>,
) -> Option<(InstanceId, f32)> {
    World::extract(m).pick(eye, dir, skip)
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
        if m.class(id) == Some(C::Water) && source.is_none() {
            // A volume should surround small props, never balance on them.
            let mut stack = vec![m.service(C::Workspace)];
            let mut floors = vec![];
            let mut spawns = vec![];
            while let Some(part) = stack.pop() {
                stack.extend_from_slice(m.children(part));
                if part == id || matches!(m.property(part, "Visible"), Some(Bool(false))) {
                    continue;
                }
                let Some((center, h)) = bounds(m, part) else {
                    continue;
                };
                if m.class(part) == Some(C::SpawnLocation) {
                    spawns.push((center, h));
                } else if m.class(part) != Some(C::Water)
                    && m.property(part, "Anchored") == Some(&Bool(true))
                    && m.property(part, "CanCollide") != Some(&Bool(false))
                {
                    floors.push((center, h));
                }
            }
            let axis = if dir.x.abs() > dir.z.abs() { 0 } else { 2 };
            for (center, h) in spawns {
                let delta = (pos - center).abs();
                if delta.x < h.x + half.x + 2.
                    && delta.z < h.z + half.z + 2.
                    && delta.y < half.y * 2. + h.y + 2.
                {
                    pos[axis] = center[axis] + dir[axis].signum() * (h[axis] + half[axis] + 2.);
                }
            }
            let floor = floors
                .into_iter()
                .filter_map(|(center, h)| {
                    let delta = (pos - center).abs();
                    let y = center.y + h.y;
                    (delta.x <= h.x && delta.z <= h.z && y <= pos.y + 0.01).then_some(y)
                })
                .max_by(f32::total_cmp)
                .unwrap_or(0.);
            pos.y = floor + half.y;
            return m.set_property(id, "Position", Vector3(pos.to_array()));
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

#[test]
fn mesh_children_change_render_shape_without_modifying_physics_size() {
    let mut m = DataModel::new();
    let p = m.create(C::Part, m.service(C::Workspace)).unwrap();
    m.set_property(p, "Size", Vector3([2.; 3])).unwrap();
    let mut world = World::extract(&m);
    for (class, shape) in [(C::BlockMesh, 0), (C::CylinderMesh, 2), (C::SpecialMesh, 1)] {
        let mesh = m.create(class, p).unwrap();
        world.sync(&m);
        let i = world.slots[&p];
        assert_eq!(world.shapes[i], shape);
        m.set_property(mesh, "Scale", Vector3([3., 1., 1.]))
            .unwrap();
        world.sync(&m);
        assert_eq!(world.transforms[i].x_axis.length(), 6.);
        assert_eq!(m.property(p, "Size"), Some(&Vector3([2.; 3])));
        m.destroy(mesh).unwrap();
        world.sync(&m);
        assert_eq!(world.transforms[world.slots[&p]].x_axis.length(), 2.);
    }
}

fn visual_mesh(m: &DataModel, id: InstanceId) -> Option<InstanceId> {
    m.children(id).iter().copied().find(|&child| {
        m.class(child).is_some_and(C::is_visual_mesh)
            && purna_core::gui::flag(m, child, "Enabled", true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_wall_hides_particles_but_glass_does_not() {
        let mut m = DataModel::new();
        let wall = m.create(C::Part, m.service(C::Workspace)).unwrap();
        m.set_property(wall, "Position", Vector3([100., 100., 100.]))
            .unwrap();
        let eye = Vec3::new(100., 100., 110.);
        let target = Vec3::new(100., 100., 90.);
        assert!(World::extract(&m).occludes(eye, target));
        assert!(!World::extract(&m).occludes(eye, eye - Vec3::Z));
        m.set_property(wall, "Transparency", Number(0.5)).unwrap();
        assert!(!World::extract(&m).occludes(eye, target));
    }
    #[test]
    fn frustum() {
        let c = Camera::default();
        let vp = c.matrix(2.);
        assert!(visible(vp, UNIT));
        assert!(!visible(
            vp * Mat4::from_translation(c.eye - c.forward() * 10.),
            UNIT
        ));
        assert_eq!(World::extract(&DataModel::new()).visible(vp, &[]).len(), 2);
    }
    #[test]
    fn lighting_edit_in_the_same_batch_as_a_new_part() -> Result<(), purna_core::CoreError> {
        let mut d = DataModel::new();
        let mut world = World::extract(&d);
        d.create(C::Part, d.service(C::Workspace))?;
        d.set_property(d.service(C::Lighting), "FogEnd", Number(90.))?;
        world.sync(&d);
        assert_eq!(world.ids.len(), World::extract(&d).ids.len());
        assert_eq!(world.fog[5], 90.);
        Ok(())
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
        assert_eq!(World::extract(&d).visible(vp, &[]).len(), 2);
        Ok(())
    }
    #[test]
    fn parallel_scene_updates_match_serial_components() -> Result<(), purna_core::CoreError> {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let mut ids = Vec::new();
        for i in 0..1100 {
            let id = m.create(C::Part, ws)?;
            m.set_property(id, "Position", Vector3([i as f32, 0., 0.]))?;
            ids.push(id);
        }
        let mut w = World::extract(&m);
        let order = w.ids.clone();
        for (i, &id) in ids.iter().enumerate() {
            assert_eq!(w.transforms[w.slots[&id]].w_axis.x, i as f32);
            m.set_property(id, "Rotation", Vector3([0., i as f32, 0.]))?;
            m.set_property(id, "CastShadow", Bool(i % 2 == 0))?;
        }
        w.sync(&m);
        assert_eq!(w.ids, order);
        for (i, &id) in ids.iter().enumerate() {
            let slot = w.slots[&id];
            let row = extraction::Components::read(&m, id);
            assert_eq!(w.transforms[slot], row.transform);
            assert_eq!(w.casts[slot], i % 2 == 0);
        }
        Ok(())
    }

    #[test]
    fn appended_part_and_nested_motion_preserve_render_columns() -> Result<(), purna_core::CoreError>
    {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let group = m.create(C::Model, ws)?;
        let id = m.create(C::Part, group)?;
        let mut w = World::extract(&m);
        let slot = w.slots[&id];
        for i in 1..=3 {
            m.create(C::Part, ws)?;
            if i == 2 {
                m.set_property(id, "Color", Color3([0.2, 0.4, 0.9]))?;
            }
            m.publish_motion(id, [[i as f32, 1., 0.], [0., 30., 0.], [0.; 3], [0.; 3]]);
            assert_eq!(m.motion_only_since(id, w.revision), i != 2);
            w.sync(&m);
            let row = extraction::Components::read(&m, id);
            assert_eq!(slot, w.slots[&id]);
            assert_eq!(w.transforms[slot], row.transform);
            assert_eq!(w.colors[slot], row.color);
        }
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
                .visible(vp, &[])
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

#[test]
fn water_shaders_are_valid_wgsl() {
    for source in [
        include_str!("scene.wgsl"),
        &ocean::shader_source(1),
        &ocean::shader_source(4),
        include_str!("ocean_fft.wgsl"),
        include_str!("ocean_mip.wgsl"),
        include_str!("ocean_ripple.wgsl"),
    ] {
        let module = purna_gfx::wgpu::naga::front::wgsl::parse_str(source);
        assert!(module.is_ok(), "{module:?}");
    }
}

#[test]
fn water_placement_avoids_spawn_and_rests_on_baseplate() {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    let spawn = m.child(ws, "SpawnLocation").unwrap();
    let id = m.create(C::Water, ws).unwrap();
    Camera::default().place(&mut m, id, None).unwrap();
    let (p, h) = bounds(&m, id).unwrap();
    let (s, r) = bounds(&m, spawn).unwrap();
    assert!((p.y - h.y).abs() < 0.001);
    assert!((s.x - p.x).abs() >= h.x + r.x || (s.z - p.z).abs() >= h.z + r.z);
}
