//! Read-only render components. Workers never mutate entity slots or spatial indices.
use super::*;
use rayon::prelude::*;

pub(super) struct Components {
    pub transform: Mat4,
    pub enabled: bool,
    pub casts: bool,
    pub color: [f32; 4],
    pub reflection: [f32; 2],
    pub material: f32,
    pub shape: usize,
    pub look: Look,
}

impl Components {
    pub(super) fn read(model: &DataModel, id: InstanceId) -> Self {
        let vec = |key| match model.property(id, key) {
            Some(Vector3(x)) => Vec3::from(*x),
            _ => Vec3::ZERO,
        };
        let r = vec("Rotation") * (std::f32::consts::PI / 180.);
        let mesh = visual_mesh(model, id);
        let rotation = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
        let scale = mesh.map_or(Vec3::ONE, |child| {
            Vec3::from(purna_core::gui::vector(model, child, "Scale"))
        });
        let offset = mesh.map_or(Vec3::ZERO, |child| {
            Vec3::from(purna_core::gui::vector(model, child, "Offset"))
        });
        let m = Mat4::from_scale_rotation_translation(
            (vec("Size") * scale)
                .abs()
                .clamp(Vec3::splat(0.001), Vec3::splat(1e6)),
            rotation,
            vec("Position") + rotation * offset,
        );
        let alpha = match model.property(id, "Transparency") {
            Some(Number(v)) => 1. - (*v as f32).clamp(0., 1.),
            _ => 1.,
        };
        let enabled = model.property(id, "Visible") != Some(&Bool(false));
        let casts = model.property(id, "CastShadow") != Some(&Bool(false));
        let [mut r, mut g, mut b] = match model.property(id, "Color") {
            Some(Color3(c)) => *c,
            _ => [0.9, 0.91, 0.92],
        };
        let mut look = Look {
            asset: model.asset(id).cloned(),
            ..Default::default()
        };
        let appearance = model
            .children(id)
            .iter()
            .copied()
            .find(|&c| model.class(c) == Some(C::SurfaceAppearance));
        if let Some(Color3(c)) = appearance.and_then(|a| model.property(a, "Color")) {
            [r, g, b] = [r * c[0], g * c[1], b * c[2]];
        }
        if let Some(map) = SurfaceMap::read(model, id, "TextureId")
            .or_else(|| appearance.and_then(|a| SurfaceMap::read(model, a, "ColorMap")))
        {
            look.maps.push(map);
        }
        let mut decals: Vec<_> = model
            .children(id)
            .iter()
            .copied()
            .filter(|&c| matches!(model.class(c), Some(C::Texture | C::Decal)))
            .collect();
        decals.sort_by(|&a, &b| {
            purna_core::gui::number(model, a, "ZIndex", 1.)
                .total_cmp(&purna_core::gui::number(model, b, "ZIndex", 1.))
        });
        for child in decals {
            if let Some(map) =
                SurfaceMap::read(model, child, "Texture").filter(|map| map.tint[3] > 0.)
            {
                look.maps.push(map);
            }
        }
        if let Some(child) = mesh {
            let tint = purna_core::gui::vector(model, child, "VertexColor");
            r *= tint[0];
            g *= tint[1];
            b *= tint[2];
        }
        let reflection =
            ["Reflectance", "ReflectionRoughness"].map(|key| match model.property(id, key) {
                Some(Number(v)) => v.clamp(0., 1.) as f32,
                _ => 0.,
            });
        // 100 is not an atlas layer: scene.wgsl draws it as animated water.
        let material = match model.property(id, "Material") {
            _ if model.class(id) == Some(C::Water) => 100.,
            Some(Enum(n)) => *n as f32,
            _ => 0.,
        };
        let mut shape = match model.property(id, "Shape") {
            Some(Enum(n)) if *n < 5 => *n,
            _ => 0,
        };
        if let Some(child) = mesh {
            shape = match model.class(child) {
                Some(C::CylinderMesh) => 2,
                Some(C::SpecialMesh) => purna_core::gui::choice(model, child, "MeshType", 1).min(4),
                _ => 0,
            };
        }

        Self {
            transform: m,
            enabled,
            casts,
            color: [r, g, b, alpha],
            reflection,
            material,
            shape,
            look,
        }
    }
}

/// Ordered batches bound temporary memory even for large imports.
pub(super) fn run(
    model: &DataModel,
    ids: &[InstanceId],
    mut apply: impl FnMut(InstanceId, Components),
) {
    let mut rows = Vec::new();
    for batch in ids.chunks(4096) {
        if batch.len() < 512 {
            for &id in batch {
                apply(id, Components::read(model, id));
            }
        } else {
            batch
                .par_iter()
                .with_min_len(128)
                .map(|&id| Components::read(model, id))
                .collect_into_vec(&mut rows);
            for (&id, row) in batch.iter().zip(rows.drain(..)) {
                apply(id, row);
            }
        }
    }
}

#[test]
fn parallel_scene_cost() {
    use std::time::Instant;
    let mut model = DataModel::new();
    let parent = model.service(C::Workspace);
    let ids: Vec<_> = (0..8193)
        .map(|_| model.create(C::Part, parent).unwrap())
        .collect();
    let measure = |parallel: bool| {
        let start = Instant::now();
        let mut digest = Vec::with_capacity(ids.len());
        let mut consume = |id: InstanceId, row: Components| {
            std::hint::black_box(row);
            digest.push(id);
        };
        if parallel {
            run(&model, &ids, &mut consume);
        } else {
            for &id in &ids {
                consume(id, Components::read(&model, id));
            }
        }
        (start.elapsed().as_secs_f64() * 1000., digest)
    };
    measure(true);
    let mut serial = [0.; 5];
    let mut parallel = [0.; 5];
    for i in 0..5 {
        let (a, x) = measure(false);
        let (b, y) = measure(true);
        assert_eq!(x, y);
        serial[i] = a;
        parallel[i] = b;
    }
    serial.sort_by(f64::total_cmp);
    parallel.sort_by(f64::total_cmp);
    eprintln!(
        "EXTRACT_REPORT parts={} workers={} serial_ms={:.3} scheduled_ms={:.3}",
        ids.len(),
        rayon::current_num_threads(),
        serial[2],
        parallel[2]
    );
}
