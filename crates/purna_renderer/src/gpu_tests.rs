//! Offscreen pixel tests. They run on any Vulkan/GL/DX12 adapter (Mesa lavapipe is enough) and are
//! skipped without one unless `PURNA_REQUIRE_GPU` is set.
use super::*;
use purna_core::Value;
use purna_gfx::wgpu::*;

pub(crate) struct Gpu {
    pub d: Device,
    pub q: Queue,
    // Release only after the device and queue. Concurrent adapter teardown can
    // crash the software Vulkan driver even between unrelated offscreen tests.
    _exclusive: std::sync::MutexGuard<'static, ()>,
}
pub(crate) fn gpu() -> Option<Gpu> {
    static DEVICE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let exclusive = DEVICE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let instance = Instance::default();
    let found = pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
        .and_then(|a| {
            let features = purna_gfx::device_features(&a);
            pollster::block_on(a.request_device(
                &DeviceDescriptor {
                    required_features: features,
                    ..Default::default()
                },
                None,
            ))
            .ok()
        });
    if found.is_none() {
        assert!(
            std::env::var_os("PURNA_REQUIRE_GPU").is_none(),
            "no adapter"
        );
        eprintln!("SKIPPED GPU test: no adapter");
    }
    found.map(|(d, q)| Gpu {
        d,
        q,
        _exclusive: exclusive,
    })
}
/// Draw and read the colour target back as tightly packed RGBA.
pub(crate) fn render(
    g: &Gpu,
    r: &mut Renderer,
    m: &DataModel,
    camera: Camera,
    size: [u32; 2],
) -> Vec<[u8; 4]> {
    r.resize(&g.d, size);
    r.draw(&g.d, &g.q, m, camera, false, false).unwrap();
    let row = (size[0] * 4).next_multiple_of(256);
    let buffer = g.d.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(row) * u64::from(size[1]),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let texture = r.color_texture(&g.d);
    let mut enc = g.d.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    g.q.submit([enc.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    g.d.poll(Maintain::Wait);
    let data = buffer.slice(..).get_mapped_range();
    data.chunks(row as usize)
        .flat_map(|line| line[..size[0] as usize * 4].as_chunks::<4>().0.to_vec())
        .collect()
}

fn red(p: [u8; 4]) -> bool {
    u16::from(p[0]) > u16::from(p[1]) * 2 && u16::from(p[0]) > u16::from(p[2]) * 2 && p[0] > 40
}

/// Camera at the origin looking down +Z, no default scenery in the way.
fn test_camera() -> Camera {
    Camera {
        eye: Vec3::ZERO,
        fov: 1.05,
        yaw: 0.,
        pitch: 0.,
        distance: 10.,
    }
}
fn empty_scene() -> DataModel {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    for child in m.children(ws).to_vec() {
        if m.class(child).is_some_and(|c| c.is_base_part()) {
            m.destroy(child).unwrap();
        }
    }
    m
}
fn red_part(m: &mut DataModel, class: C, pos: [f32; 3], size: [f32; 3]) -> InstanceId {
    let id = m.create(class, m.service(C::Workspace)).unwrap();
    m.set_property(id, "Position", Value::Vector3(pos)).unwrap();
    m.set_property(id, "Size", Value::Vector3(size)).unwrap();
    m.set_property(id, "Color", Value::Color3([1., 0., 0.]))
        .unwrap();
    m.set_property(id, "CastShadow", Value::Bool(false))
        .unwrap();
    id
}

/// A long bar whose centre is far outside the frustum but whose tip reaches into the picture.
/// Every screen edge and several aspect ratios; opaque (GPU culled) and transparent (CPU culled).
#[test]
fn parts_with_only_a_tip_on_screen_are_drawn() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let mut failures = vec![];
    for size in [[320u32, 180], [180, 320], [480, 160]] {
        let aspect = size[0] as f32 / size[1] as f32;
        let half_y = 10. * (1.05f32 / 2.).tan();
        let half_x = half_y * aspect;
        for alpha in [0.0, 0.3] {
            for (sx, sy) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                let mut m = empty_scene();
                // The bar ends 1.5 studs inside the edge and extends 40 studs outwards.
                let (hx, hy) = (half_x - 1.5, half_y - 1.5);
                let pos = [sx * (hx + 20.), sy * (hy + 20.), 10.];
                let bar = [
                    if sx != 0. { 40. } else { 1. },
                    if sy != 0. { 40. } else { 1. },
                    0.2,
                ];
                let id = red_part(&mut m, C::Part, pos, bar);
                m.set_property(id, "Transparency", Value::Number(alpha))
                    .unwrap();
                let mut r = Renderer::new(&g.d);
                let image = render(&g, &mut r, &m, camera, size);
                if !image.iter().any(|&p| red(p)) {
                    failures.push((size, alpha, sx, sy));
                }
            }
        }
    }
    assert!(failures.is_empty(), "culled although visible: {failures:?}");
}

/// Many parts through incremental sync, compared pixel for pixel with a fresh renderer.
#[test]
fn many_parts_edits_match_a_fresh_renderer() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let size = [256, 144];
    let mut m = empty_scene();
    let ids: Vec<_> = (0..300)
        .map(|i| {
            let (x, y) = ((i % 20) as f32 * 2. - 19., (i / 20) as f32 * 2. - 14.);
            red_part(&mut m, C::Part, [x, y, 18. + (i % 7) as f32], [1.; 3])
        })
        .collect();
    let mut kept = Renderer::new(&g.d);
    render(&g, &mut kept, &m, camera, size);
    for step in 0..4 {
        for (i, &id) in ids.iter().enumerate().skip(step).step_by(9) {
            let x = (i % 37) as f32 - 18.;
            m.set_property(id, "Position", Value::Vector3([x, step as f32 * 3., 16.]))
                .unwrap();
        }
        red_part(
            &mut m,
            C::Part,
            [-12. + step as f32 * 8., -8., 14.],
            [2.; 3],
        );
        let a = render(&g, &mut kept, &m, camera, size);
        let b = render(&g, &mut Renderer::new(&g.d), &m, camera, size);
        let diff = a
            .iter()
            .zip(&b)
            .filter(|(a, b)| red(**a) != red(**b))
            .count();
        assert!(diff < 8, "step {step}: {diff} pixels differ");
    }
}

/// Imported geometry is not guaranteed to fit the unit box (hand edited or older files).
#[test]
fn mesh_vertices_outside_the_unit_box_are_not_culled() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let mut m = empty_scene();
    // Centre is off screen to the right; one long triangle reaches back to the middle.
    let id = red_part(&mut m, C::MeshPart, [14., 0., 10.], [1.; 3]);
    let tri = [[-15., 0.5, 0.], [0., -0.5, 0.], [0., 0.5, 0.]];
    let both: Vec<_> = tri.iter().chain(tri.iter().rev()).copied().collect();
    m.set_geometry(id, both.into()).unwrap();
    let image = render(&g, &mut Renderer::new(&g.d), &m, camera, [320, 180]);
    assert!(image.iter().any(|&p| red(p)), "mesh tip was culled");
}

/// Random rotated boxes, cameras and edits: anything with a surface point inside the frustum
/// must survive the hierarchy and box tests.
#[test]
fn fuzzed_visibility_is_conservative() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut rand = move |lo: f32, hi: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        lo + (hi - lo) * (seed % 100_000) as f32 / 100_000.
    };
    let mut m = empty_scene();
    let mut ids = vec![];
    for _ in 0..200 {
        let pos = [rand(-60., 60.), rand(-30., 30.), rand(-60., 60.)];
        let size = [rand(0.2, 40.), rand(0.2, 6.), rand(0.2, 6.)];
        let id = red_part(&mut m, C::Part, pos, size);
        let rot = [rand(-180., 180.), rand(-180., 180.), rand(-180., 180.)];
        m.set_property(id, "Rotation", Value::Vector3(rot)).unwrap();
        ids.push(id);
    }
    let mut world = World::extract(&m);
    for round in 0..40 {
        for k in 0..5 {
            let id = ids[(round * 7 + k * 31) % ids.len()];
            let pos = [rand(-60., 60.), rand(-30., 30.), rand(-60., 60.)];
            m.set_property(id, "Position", Value::Vector3(pos)).unwrap();
            let size = [rand(0.2, 40.), rand(0.2, 6.), rand(0.2, 6.)];
            m.set_property(id, "Size", Value::Vector3(size)).unwrap();
        }
        ids.push(red_part(
            &mut m,
            C::Part,
            [rand(-20., 20.), 0., rand(-20., 20.)],
            [2.; 3],
        ));
        world.sync(&m);
        let camera = Camera {
            eye: Vec3::new(rand(-20., 20.), rand(-10., 10.), rand(-20., 20.)),
            fov: rand(0.4, 2.),
            yaw: rand(-std::f32::consts::PI, std::f32::consts::PI),
            pitch: rand(-1.4, 1.4),
            distance: 10.,
        };
        let vp = camera.matrix(rand(0.4, 3.));
        let seen: std::collections::HashSet<_> = world.visible(vp, &[]).into_iter().collect();
        for (slot, matrix) in world.transforms.iter().enumerate() {
            let inside = (0..6 * 36).any(|i| {
                let (face, u, v) = (
                    i / 36,
                    (i % 6) as f32 / 5. - 0.5,
                    (i / 6 % 6) as f32 / 5. - 0.5,
                );
                let side = if face % 2 == 0 { 0.5 } else { -0.5 };
                let p = match face / 2 {
                    0 => Vec3::new(side, u, v),
                    1 => Vec3::new(u, side, v),
                    _ => Vec3::new(u, v, side),
                };
                let c = vp * *matrix * p.extend(1.);
                c.w > 0.1 && c.x.abs() < c.w && c.y.abs() < c.w && c.z > 0. && c.z < c.w
            });
            assert!(!inside || seen.contains(&slot), "round {round} slot {slot}");
        }
    }
}

/// A posed (skinned) or interpolated object must be culled by what is drawn, not by where the
/// committed Part is.
#[test]
fn interpolated_pose_entering_the_screen_is_drawn() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    for alpha in [0.0, 0.3] {
        let mut m = empty_scene();
        let id = red_part(&mut m, C::Part, [40., 0., 10.], [1.; 3]);
        m.set_property(id, "Transparency", Value::Number(alpha))
            .unwrap();
        let mut r = Renderer::new(&g.d);
        r.presentation(&m, std::iter::once((id, [0., 0., 10.], [0., 0., 0., 1.])));
        let image = render(&g, &mut r, &m, camera, [320, 180]);
        assert!(image.iter().any(|&p| red(p)), "alpha {alpha}");
    }
}

#[test]
fn skinned_bounds_cover_the_whole_clip() {
    let clip = purna_render::animation::Animation::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/hinge.gltf"
    )))
    .unwrap();
    let half = clip.half_extent().unwrap();
    let mut widest = Vec3::ZERO;
    for step in 0..97 {
        let pose = clip.palette(step as f32 * 0.0413).unwrap();
        for [p, j, w] in &clip.influences {
            let p = Vec3::new(p[0], p[1], p[2]);
            let q = (0..4).fold(Vec3::ZERO, |q, i| {
                q + pose[j[i] as usize].transform_point3(p) * w[i]
            });
            widest = widest.max(q.abs());
        }
    }
    assert!(widest.cmple(half + 1e-4).all(), "{widest} outside {half}");
    // The bend really does leave the unit box that culling used to assume.
    assert!(widest.max_element() > 0.5, "{widest}");
}

fn close(a: [u8; 4], rgb: [f32; 3]) -> bool {
    (0..3).all(|i| (f32::from(a[i]) - rgb[i] * 255.).abs() <= 3.)
}

/// FogColor/Start/End and Atmosphere reach the shader, apply on the next frame through incremental
/// sync, and treat opaque, transparent and sky pixels alike.
#[test]
fn fog_follows_lighting_and_atmosphere() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let size = [160, 90];
    let centre = 45 * 160 + 80;
    let horizon = 45 * 160 + 2;
    let green = [0.1, 0.8, 0.2];
    for alpha in [0.0, 0.5] {
        let mut m = empty_scene();
        let part = red_part(&mut m, C::Part, [0., 0., 50.], [20., 20., 1.]);
        m.set_property(part, "Transparency", Value::Number(alpha))
            .unwrap();
        let light = m.service(C::Lighting);
        let mut r = Renderer::new(&g.d);
        let clear = render(&g, &mut r, &m, camera, size);
        assert!(red(clear[centre]) || alpha > 0., "{:?}", clear[centre]);
        m.set_property(light, "FogColor", Value::Color3(green))
            .unwrap();
        m.set_property(light, "FogStart", Value::Number(10.))
            .unwrap();
        m.set_property(light, "FogEnd", Value::Number(40.)).unwrap();
        let fogged = render(&g, &mut r, &m, camera, size);
        assert!(
            close(fogged[centre], green),
            "{alpha}: {:?}",
            fogged[centre]
        );
        assert!(close(fogged[horizon], green), "sky: {:?}", fogged[horizon]);
        // Beyond the part's distance the surface is untouched.
        m.set_property(light, "FogStart", Value::Number(500.))
            .unwrap();
        m.set_property(light, "FogEnd", Value::Number(900.))
            .unwrap();
        let far = render(&g, &mut r, &m, camera, size);
        if alpha == 0. {
            assert!(far[centre][1].abs_diff(clear[centre][1]) <= 2);
        }
        let air = m.create(C::Atmosphere, light).unwrap();
        m.set_property(air, "Color", Value::Color3(green)).unwrap();
        m.set_property(air, "Density", Value::Number(1.)).unwrap();
        let hazy = render(&g, &mut r, &m, camera, size);
        assert!(hazy[centre][1] > far[centre][1], "atmosphere ignored");
        m.set_property(air, "Density", Value::Number(0.)).unwrap();
        let none = render(&g, &mut r, &m, camera, size);
        if alpha == 0. {
            assert!(none[centre][1].abs_diff(clear[centre][1]) <= 2);
        }
    }
}

/// Cached shadow maps must give the same picture as freshly drawn ones.
#[test]
fn reused_shadow_maps_match_a_fresh_renderer() {
    let Some(g) = gpu() else { return };
    let mut m = DataModel::new();
    for i in 0..40 {
        let pos = [(i % 8) as f32 * 3. - 10., 2., (i / 8) as f32 * 3.];
        let id = red_part(&mut m, C::Part, pos, [1., 3., 1.]);
        m.set_property(id, "CastShadow", Value::Bool(true)).unwrap();
    }
    let mut camera = Camera::default();
    let mut kept = Renderer::new(&g.d);
    let size = [256, 144];
    for step in 0..6 {
        camera.rotate(0.013, 0.002, false);
        camera.translate(Vec3::new(0.11, 0., 0.07));
        if step == 3 {
            let light = m.service(C::Lighting);
            m.set_property(light, "ClockTime", Value::Number(10.))
                .unwrap();
        }
        let a = render(&g, &mut kept, &m, camera, size);
        let b = render(&g, &mut Renderer::new(&g.d), &m, camera, size);
        let diff = a.iter().zip(&b).filter(|(a, b)| a != b).count();
        assert!(diff < 16, "step {step}: {diff} pixels differ");
    }
}

#[test]
fn mirror_sees_an_offscreen_object_and_updates_after_removal() {
    let Some(g) = gpu() else { return };
    let mut r = Renderer::new(&g.d);
    let mut m = empty_scene();
    let mirror = red_part(&mut m, C::Part, [0., 0., 6.], [8., 8., 0.25]);
    m.set_property(mirror, "Color", Value::Color3([0.15; 3]))
        .unwrap();
    m.set_property(mirror, "Reflectance", Value::Number(1.))
        .unwrap();
    let behind = red_part(&mut m, C::Part, [0., 0., -4.], [5., 5., 2.]);
    let center =
        |r: &mut Renderer, m: &DataModel| render(&g, r, m, test_camera(), [64, 64])[32 * 64 + 32];
    let reflected = center(&mut r, &m);
    assert!(red(reflected), "{reflected:?}");
    m.set_property(behind, "Shape", Value::Enum(2)).unwrap();
    assert!(red(center(&mut r, &m)));
    m.set_property(behind, "Material", Value::Enum(6)).unwrap();
    assert!(red(center(&mut r, &m)));
    m.set_property(
        m.service(C::Lighting),
        "EnvironmentSpecularScale",
        Value::Number(0.),
    )
    .unwrap();
    assert!(!red(center(&mut r, &m)));
    m.set_property(
        m.service(C::Lighting),
        "EnvironmentSpecularScale",
        Value::Number(1.),
    )
    .unwrap();
    m.set_property(mirror, "Reflectance", Value::Number(0.))
        .unwrap();
    assert!(!red(center(&mut r, &m)));
    m.set_property(mirror, "Reflectance", Value::Number(1.))
        .unwrap();
    m.set_property(
        m.service(C::Lighting),
        "ReflectionSamples",
        Value::Number(5.),
    )
    .unwrap();
    m.set_property(mirror, "ReflectionRoughness", Value::Number(0.2))
        .unwrap();
    assert!(red(center(&mut r, &m)));
    m.destroy(behind).unwrap();
    assert!(!red(center(&mut r, &m)));
}

#[test]
fn exposure_and_mapper_change_the_same_surface() {
    let Some(g) = gpu() else { return };
    let mut r = Renderer::new(&g.d);
    let mut m = empty_scene();
    red_part(&mut m, C::Part, [0., 0., 6.], [8., 8., 1.]);
    let fx = m
        .create(C::ColorGradingEffect, m.service(C::Lighting))
        .unwrap();
    let sample = |r: &mut Renderer, m: &DataModel| {
        render(&g, r, m, test_camera(), [64, 64])[32 * 64 + 32][0]
    };
    let before = sample(&mut r, &m);
    m.set_property(fx, "Exposure", Value::Number(-6.)).unwrap();
    m.set_property(fx, "TonemapperPreset", Value::Enum(1))
        .unwrap();
    assert!(sample(&mut r, &m) < before);
    m.set_property(fx, "Enabled", Value::Bool(false)).unwrap();
    assert_eq!(sample(&mut r, &m), before);
}

/// Particles respect the depth buffer: a wall in front hides them, one behind does not.
#[test]
fn particles_are_depth_tested_against_the_scene() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let size = [160, 90];
    let centre = 45 * 160 + 80;
    let mut m = empty_scene();
    let wall = red_part(&mut m, C::Part, [0., 0., 50.], [20., 20., 1.]);
    let mut r = Renderer::new(&g.d);
    let towards = (Vec3::new(0., 0., 50.) - camera.eye).normalize();
    let sprite = |distance: f32| Sprite {
        position: (camera.eye + towards * distance).to_array(),
        radius: distance * 0.1,
        color: [0, 255, 0, 255],
        rotation: 0.,
        shape: crate::DISC,
        glow: 0.,
        texture: None,
    };
    let reach = camera.eye.distance(Vec3::new(0., 0., 50.));
    let green = |p: [u8; 4]| p[1] > 200 && p[0] < 60;
    r.sprites = vec![sprite(reach * 0.5)];
    let image = render(&g, &mut r, &m, camera, size);
    assert!(green(image[centre]), "{:?}", image[centre]);
    r.sprites = vec![sprite(reach * 1.5)];
    let image = render(&g, &mut r, &m, camera, size);
    assert!(red(image[centre]), "{:?}", image[centre]);
    // Against the open sky the far sprite is still there.
    m.destroy(wall).unwrap();
    let image = render(&g, &mut r, &m, camera, size);
    assert!(green(image[centre]), "{:?}", image[centre]);
}

/// Each graphics switch changes the picture on its own, and only where it should.
#[test]
fn graphics_options_change_the_picture() {
    let Some(g) = gpu() else { return };
    let camera = test_camera();
    let size = [160, 90];
    let centre = 45 * 160 + 80;
    let mut m = empty_scene();
    let part = red_part(&mut m, C::Part, [0., 0., 50.], [20., 20., 1.]);
    m.set_property(part, "Color", Value::Color3([0.5, 0.5, 0.5]))
        .unwrap();
    let light = m.service(C::Lighting);
    m.set_property(light, "FogColor", Value::Color3([0., 1., 0.]))
        .unwrap();
    m.set_property(light, "FogStart", Value::Number(0.))
        .unwrap();
    m.set_property(light, "FogEnd", Value::Number(10.)).unwrap();
    let mut r = Renderer::new(&g.d);
    let fogged = render(&g, &mut r, &m, camera, size)[centre];
    m.set_property(light, "FogEnabled", Value::Bool(false))
        .unwrap();
    let clear = render(&g, &mut r, &m, camera, size)[centre];
    assert!(fogged[1] > 200 && clear != fogged, "{fogged:?} {clear:?}");
    m.set_property(light, "IndirectLighting", Value::Bool(true))
        .unwrap();
    let bounced = render(&g, &mut r, &m, camera, size)[centre];
    let sum = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(sum(bounced) > sum(clear), "{clear:?} {bounced:?}");
    // A flat wall facing the camera has no creases for occlusion to darken.
    m.set_property(light, "AmbientOcclusion", Value::Bool(true))
        .unwrap();
    let flat = render(&g, &mut r, &m, camera, size)[centre];
    assert!(
        sum(flat).abs_diff(sum(bounced)) <= 3,
        "{bounced:?} {flat:?}"
    );
    // A block standing in front of the wall gets a darker seam around it.
    red_part(&mut m, C::Part, [0., 0., 49.], [3., 3., 1.]);
    let with = render(&g, &mut r, &m, camera, size);
    m.set_property(light, "AmbientOcclusion", Value::Bool(false))
        .unwrap();
    let without = render(&g, &mut r, &m, camera, size);
    let darker = with
        .iter()
        .zip(&without)
        .filter(|(a, b)| sum(**a) + 8 < sum(**b))
        .count();
    assert!(darker > 0, "no pixel was occluded");
}

#[test]
fn diffuse_bounce_sees_an_offscreen_emitter_without_mirrors() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let lighting = m.service(C::Lighting);
    m.set_property(lighting, "IndirectLighting", Value::Bool(true))
        .unwrap();
    m.set_property(lighting, "ReflectionsEnabled", Value::Bool(false))
        .unwrap();
    let wall = red_part(&mut m, C::Part, [0., 0., 6.], [8., 8., 1.]);
    m.set_property(wall, "Color", Value::Color3([0.6; 3]))
        .unwrap();
    let mut r = Renderer::new(&g.d);
    let mut pixel = |m: &DataModel| render(&g, &mut r, m, test_camera(), [96, 64])[32 * 96 + 48];
    let before = pixel(&m);
    let glow = red_part(&mut m, C::Part, [0., 0., -2.], [8., 8., 1.]);
    m.set_property(glow, "Material", Value::Enum(6)).unwrap();
    let after = pixel(&m);
    assert!(
        after[0] > before[0] && after[1].abs_diff(before[1]) <= 1,
        "{before:?} {after:?}"
    );
}

#[test]
fn toggling_play_streaming_invalidates_prepared_view() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let ws = m.service(C::Workspace);
    m.set_property(ws, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    m.set_property(ws, "StreamingTargetRadius", Value::Number(64.))
        .unwrap();
    red_part(&mut m, C::Part, [0., 0., 100.], [20., 20., 1.]);
    let mut r = Renderer::new(&g.d);
    let mut centre = |streaming| {
        r.streaming = streaming;
        render(&g, &mut r, &m, test_camera(), [96, 64])[32 * 96 + 48]
    };
    let edit = centre(false);
    assert_ne!(edit, centre(true));
    assert_eq!(edit, centre(false));
}

#[test]
fn project_texture_reaches_the_screen_without_source_file() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let part = red_part(&mut m, C::Part, [0., 0., 6.], [6., 6., 1.]);
    m.set_property(part, "Color", Value::Color3([1.; 3]))
        .unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    m.set_property(part, "TextureId", Value::Text("embedded.png".into()))
        .unwrap();
    m.set_texture_image(part, bytes.into_inner().into())
        .unwrap();
    let m = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    let mut r = Renderer::new(&g.d);
    let pixel = render(&g, &mut r, &m, test_camera(), [96, 64])[32 * 96 + 48];
    assert!(
        pixel[1] > pixel[0].saturating_add(40) && pixel[1] > pixel[2],
        "{pixel:?}"
    );
}

#[test]
fn water_draws_moving_waves() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let water = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(water, "Position", Value::Vector3([0., -12., 40.]))
        .unwrap();
    let mut r = Renderer::new(&g.d);
    let camera = Camera {
        pitch: -0.25,
        ..test_camera()
    };
    let first = render(&g, &mut r, &m, camera, [640, 360]);
    std::thread::sleep(std::time::Duration::from_millis(600));
    let second = render(&g, &mut r, &m, camera, [640, 360]);
    assert_ne!(first, second, "waves did not move");
    let _ = image::save_buffer(
        std::env::temp_dir().join("purna_water.png"),
        &second.concat(),
        640,
        360,
        image::ExtendedColorType::Rgba8,
    );
}

#[test]
fn water_refracts_the_floor_below() {
    let Some(g) = gpu() else { return };
    let camera = Camera {
        pitch: -0.7,
        ..test_camera()
    };
    let shot = |color: [f32; 3], x4: bool| {
        let mut m = empty_scene();
        let workspace = m.service(C::Workspace);
        let water = m.create(C::Water, workspace).unwrap();
        m.set_property(water, "Position", Value::Vector3([0., -12., 30.]))
            .unwrap();
        let floor = m.create(C::Part, workspace).unwrap();
        for (key, value) in [
            ("Size", Value::Vector3([60., 1., 60.])),
            ("Position", Value::Vector3([0., -8., 30.])),
            ("Color", Value::Color3(color)),
            ("Anchored", Value::Bool(true)),
        ] {
            m.set_property(floor, key, value).unwrap();
        }
        let mut r = Renderer::quality(&g.d, x4);
        render(&g, &mut r, &m, camera, [640, 360]).concat()
    };
    for x4 in [false, true] {
        let red = shot([1., 0.1, 0.1], x4);
        let white = shot([1., 1., 1.], x4);
        assert_ne!(red, white, "floor is not visible through water, x4 {x4}");
        let name = format!("purna_refraction_{x4}.png");
        let _ = image::save_buffer(
            std::env::temp_dir().join(name),
            &white,
            640,
            360,
            image::ExtendedColorType::Rgba8,
        );
    }
}

#[test]
fn water_inserted_like_a_part_survives_resizes() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let water = m.create(C::Water, m.service(C::Workspace)).unwrap();
    let camera = Camera {
        pitch: -0.4,
        ..test_camera()
    };
    camera.place(&mut m, water, None).unwrap();
    for x4 in [false, true] {
        let mut r = Renderer::quality(&g.d, x4);
        for bloom in [false, true, false] {
            r.bloom = bloom;
            for size in [[640, 360], [1143, 431], [64, 64]] {
                render(&g, &mut r, &m, camera, size);
            }
        }
    }
}

#[test]
fn water_editor_preview_is_immediate_without_ocean_setup() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let camera = Camera {
        pitch: -0.25,
        ..test_camera()
    };
    let mut r = Renderer::new(&g.d);
    r.interactive_water(false);
    let dry = render(&g, &mut r, &m, camera, [128, 96]);
    let lake = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(lake, "Position", Value::Vector3([0., -6., 16.]))
        .unwrap();
    let wet = render(&g, &mut r, &m, camera, [128, 96]);
    assert_ne!(dry, wet);
    assert!(!r.water_loading());
    assert!(!r.ocean_ready());
    assert!(r.water_visible());
    m.destroy(lake).unwrap();
    assert_eq!(dry, render(&g, &mut r, &m, camera, [128, 96]));
    assert!(!r.water_visible());
    let second = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(second, "Position", Value::Vector3([0., -6., 16.]))
        .unwrap();
    r.interactive_water(true);
    let preview = render(&g, &mut r, &m, camera, [128, 96]);
    assert_ne!(preview, dry);
    assert!(r.water_loading());
    // Stopping Play with the edit preview disabled must not leave a loading banner.
    r.interactive_water(false);
    assert!(!r.water_loading());
    r.interactive_water(true);
    assert!(r.water_loading());
    let started = std::time::Instant::now();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
    while r.water_loading() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
        render(&g, &mut r, &m, camera, [128, 96]);
    }
    assert!(r.ocean_ready() && !r.water_failed());
    eprintln!("water ready after {:?}", started.elapsed());
    r.interactive_water(false);
    assert_ne!(render(&g, &mut r, &m, camera, [128, 96]), dry);
}

#[test]
fn water_volume_has_a_visible_side_below_the_surface() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let mut r = Renderer::new(&g.d);
    let dry = render(&g, &mut r, &m, test_camera(), [96, 64]);
    let water = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(water, "Position", Value::Vector3([0., 0., 12.]))
        .unwrap();
    for detailed in [false, true] {
        r.interactive_water(false);
        if detailed {
            r = Renderer::new(&g.d);
        }
        let wet = render(&g, &mut r, &m, test_camera(), [96, 64]);
        assert_ne!(wet[32 * 96 + 48], dry[32 * 96 + 48]);
    }
}

#[test]
fn water_preview_moves_and_obeys_zero_wave_height() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(id, "Position", Value::Vector3([0., -6., 16.]))
        .unwrap();
    let camera = Camera {
        pitch: -0.25,
        ..test_camera()
    };
    let mut r = Renderer::new(&g.d);
    r.interactive_water(false);
    m.water.advance(0.2);
    let a = render(&g, &mut r, &m, camera, [128, 96]);
    m.water.advance(0.7);
    assert_ne!(a, render(&g, &mut r, &m, camera, [128, 96]));
    m.set_property(id, "WaveHeight", Value::Number(0.)).unwrap();
    let flat = render(&g, &mut r, &m, camera, [128, 96]);
    m.water.advance(0.5);
    let still = render(&g, &mut r, &m, camera, [128, 96]);
    // Compare the centre, away from the scrolling side-wall caustics.
    assert_eq!(flat[48 * 128 + 64], still[48 * 128 + 64]);
}

#[test]
fn water_camera_inside_attenuates_red_and_clears_on_exit() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    red_part(&mut m, C::Part, [0., 0., 12.], [8., 8., 1.]);
    let mut r = Renderer::new(&g.d);
    r.interactive_water(false);
    let eye = test_camera();
    let center = 32 * 96 + 48;
    let dry = render(&g, &mut r, &m, eye, [96, 64])[center];
    let lake = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(lake, "Position", Value::Vector3([0.; 3]))
        .unwrap();
    m.set_property(lake, "Size", Value::Vector3([64., 20., 64.]))
        .unwrap();
    let wet = render(&g, &mut r, &m, eye, [96, 64])[center];
    assert!(wet[0] < dry[0] && wet[2] > dry[2], "{dry:?} {wet:?}");
    m.set_property(lake, "UnderwaterVisibility", Value::Number(3.))
        .unwrap();
    let murky = render(&g, &mut r, &m, eye, [96, 64])[center];
    assert!(murky[0] < wet[0]);
    m.set_property(lake, "Position", Value::Vector3([100., 0., 0.]))
        .unwrap();
    assert_eq!(dry, render(&g, &mut r, &m, eye, [96, 64])[center]);
}
#[test]
fn water_large_surface_review() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let ws = m.service(C::Workspace);
    let lake = m.create(C::Water, ws).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3([0., -4., 0.])),
        ("Size", Value::Vector3([110., 8., 115.])),
        ("WaveHeight", Value::Number(1.5)),
        ("FoamAmount", Value::Number(1.8)),
    ] {
        m.set_property(lake, name, value).unwrap();
    }
    let floor = m.create(C::Part, ws).unwrap();
    m.set_property(floor, "Position", Value::Vector3([0., -9., 0.]))
        .unwrap();
    m.set_property(floor, "Size", Value::Vector3([200., 2., 200.]))
        .unwrap();
    for x in [-13., 4., 15.] {
        red_part(&mut m, C::Part, [x, -3., 18.], [3., 15., 3.]);
    }
    let mut r = Renderer::new(&g.d);
    m.water.advance(2.5);
    for (name, y, z, pitch) in [("surface", 28., -49., -0.61), ("inside", -3., -6., 0.03)] {
        let camera = Camera {
            eye: Vec3::new(0., y, z),
            pitch,
            ..test_camera()
        };
        let pixels = render(&g, &mut r, &m, camera, [640, 360]);
        assert!(pixels.windows(2).any(|p| p[0] != p[1]));
        image::save_buffer(
            std::env::temp_dir().join(format!("purna_{name}.png")),
            &pixels.concat(),
            640,
            360,
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn water_flow_outside_source_draws_and_drains() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let lake = m.create(C::Water, m.service(C::Workspace)).unwrap();
    m.set_property(lake, "Position", Value::Vector3([40., 2., 10.]))
        .unwrap();
    let mut r = Renderer::new(&g.d);
    r.interactive_water(false);
    let camera = Camera {
        eye: Vec3::new(0., 6., 0.),
        pitch: -0.45,
        ..test_camera()
    };
    let dry = render(&g, &mut r, &m, camera, [96, 64]);
    m.water.flows.insert(
        lake,
        purna_core::water::FlowGrid {
            falls: vec![],
            foam: vec![0.; 4],
            origin: [-4., 6.],
            step: [4.; 2],
            width: 2,
            bed: vec![0.; 4],
            depth: vec![1.; 4],
            velocity: vec![[0., 2.]; 4],
            sill: vec![[0.; 2]; 4],
            source: ([40., 2., 10.], [4.; 3], 48.),
            elapsed: 0.,
            refresh: 0.,
        },
    );
    m.water.flow_revision += 1;
    let wet = render(&g, &mut r, &m, camera, [96, 64]);
    assert_ne!(dry[32 * 96 + 48], wet[32 * 96 + 48]);
    m.water.flows.get_mut(&lake).unwrap().depth.fill(0.);
    m.water.flow_revision += 1;
    assert_eq!(dry, render(&g, &mut r, &m, camera, [96, 64]));
}

#[test]
fn indirect_side_bounce_responds_to_range_and_emitter_motion() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let light = m.service(C::Lighting);
    m.set_property(light, "IndirectLighting", Value::Bool(true))
        .unwrap();
    m.set_property(light, "IndirectSamples", Value::Number(5.))
        .unwrap();
    let wall = red_part(&mut m, C::Part, [0., 0., 6.], [8., 8., 1.]);
    m.set_property(wall, "Color", Value::Color3([0.6; 3]))
        .unwrap();
    let glow = red_part(&mut m, C::Part, [6., 0., -0.5], [2., 5., 2.]);
    m.set_property(glow, "Material", Value::Enum(6)).unwrap();
    let mut r = Renderer::new(&g.d);
    let mut pixel = |m: &DataModel| render(&g, &mut r, m, test_camera(), [96, 64])[32 * 96 + 48][0];
    let near = pixel(&m);
    m.set_property(light, "IndirectRadius", Value::Number(2.))
        .unwrap();
    let short = pixel(&m);
    assert!(near > short, "near {near} short {short}");
    m.set_property(light, "IndirectRadius", Value::Number(32.))
        .unwrap();
    m.set_property(glow, "Position", Value::Vector3([80., 0., -0.5]))
        .unwrap();
    assert_eq!(pixel(&m), short);
}

#[test]
fn mesh_clusters_keep_pixels_and_reduce_visible_triangles() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = red_part(&mut m, C::MeshPart, [0., 0., 8.], [1.; 3]);
    let mut corners = Vec::new();
    for i in -256..256 {
        let x = i as f32 * 0.2;
        let t = [[x, -1., 0.], [x + 0.19, -1., 0.], [x, 1., 0.]];
        corners.extend(t);
        corners.extend(t.into_iter().rev());
    }
    m.set_geometry(id, corners.into()).unwrap();
    let l = m.service(C::Lighting);
    let mut r = Renderer::new(&g.d);
    for x in [0., 30., -30.] {
        let camera = Camera {
            eye: Vec3::new(x, 0., 0.),
            ..test_camera()
        };
        m.set_property(l, "ClusterCulling", Value::Bool(false))
            .unwrap();
        let full = render(&g, &mut r, &m, camera, [128, 96]);
        let total = r.submitted[1];
        assert!(full.iter().any(|&p| red(p)));
        m.set_property(l, "ClusterCulling", Value::Bool(true))
            .unwrap();
        let compact = render(&g, &mut r, &m, camera, [128, 96]);
        assert_eq!(
            full.iter().filter(|&&p| red(p)).count(),
            compact.iter().filter(|&&p| red(p)).count()
        );
        assert!(full == compact);
        assert!(r.submitted[1] < total, "{} / {}", r.submitted[1], total);
    }
}

#[test]
fn project_texture_rotation_and_offset_refresh_cached_mesh() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = red_part(&mut m, C::Part, [0., 0., 6.], [6., 6., 1.]);
    m.set_property(id, "Color", Value::Color3([1.; 3])).unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_fn(32, 32, |x, _| {
        if x < 16 {
            image::Rgba([255, 0, 0, 255])
        } else {
            image::Rgba([0, 255, 0, 255])
        }
    })
    .write_to(&mut bytes, image::ImageFormat::Png)
    .unwrap();
    m.set_property(id, "TextureId", Value::Text("split.png".into()))
        .unwrap();
    m.set_texture_image(id, bytes.into_inner().into()).unwrap();
    let mut r = Renderer::new(&g.d);
    let mut frame = |m: &DataModel| render(&g, &mut r, m, test_camera(), [96, 64]);
    let original = frame(&m);
    m.set_property(id, "TextureRotation", Value::Number(90.))
        .unwrap();
    let rotated = frame(&m);
    let changes = |a: &[[u8; 4]], b: &[[u8; 4]]| {
        a.iter()
            .zip(b)
            .filter(|(x, y)| red(**x) != red(**y))
            .count()
    };
    assert!(changes(&original, &rotated) > 300);
    m.set_property(id, "TextureOffsetU", Value::Number(0.5))
        .unwrap();
    let saved = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    assert!(changes(&rotated, &frame(&saved)) > 300);
}

/// Moving camera, dense planar mesh with a single material. Includes GPU readback.
/// Timings are diagnostic only; shared CI runners have no stable time budget.
#[test]
fn mesh_clusters_dense_camera_cost() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = red_part(&mut m, C::MeshPart, [0., 0., 8.], [6., 6., 1.]);
    m.set_property(id, "CastShadow", Value::Bool(true)).unwrap();
    let mut data = Vec::with_capacity(2550864);
    let point = |x: usize, y: usize| [x as f32 / 652. - 0.5, y as f32 / 652. - 0.5, 0.];
    for y in 0..652 {
        for x in 0..652 {
            let (a, b, c, d) = (
                point(x, y),
                point(x + 1, y),
                point(x, y + 1),
                point(x + 1, y + 1),
            );
            data.extend([a, c, b, b, c, d]);
        }
    }
    m.set_geometry(id, data.into()).unwrap();
    let mut r = Renderer::new(&g.d);
    let mut times = vec![];
    let mut prep = vec![];
    for i in 0..8 {
        let camera = Camera {
            eye: Vec3::new(i as f32 * 0.01, 0., 0.),
            ..test_camera()
        };
        let start = std::time::Instant::now();
        let frame = render(&g, &mut r, &m, camera, [480, 320]);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if i > 1 {
            times.push(ms);
            prep.push(r.cpu_ms.iter().sum::<f64>());
        }
        assert!(red(frame[160 * 480 + 240]));
    }
    assert!(
        r.reused_static_geometry,
        "camera motion rebuilt unchanged geometry"
    );
    assert!(r.submitted[1] < 150_000, "dense mesh did not simplify");
    times.sort_by(f64::total_cmp);
    prep.sort_by(f64::total_cmp);
    eprintln!(
        "DENSE_REPORT triangles={} prep_ms={:.3} readback_frame_ms={:.3}",
        r.submitted[1],
        (prep[2] + prep[3]) * 0.5,
        (times[2] + times[3]) * 0.5
    );
}

#[test]
fn mesh_clusters_cached_ranges_match_fresh_after_visibility_changes() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    red_part(&mut m, C::Part, [0., 0., 9.], [2.; 3]);
    let mesh = red_part(&mut m, C::MeshPart, [8., 0., 9.], [2.; 3]);
    m.set_geometry(
        mesh,
        vec![[-1., -1., 0.], [0., 1., 0.], [1., -1., 0.]].into(),
    )
    .unwrap();
    let mut kept = Renderer::new(&g.d);
    for x in [0., 0.1, 7., 25., 7., 0.] {
        let camera = Camera {
            eye: Vec3::new(x, 0., 0.),
            ..test_camera()
        };
        let frame = render(&g, &mut kept, &m, camera, [96, 64]);
        let expected = render(&g, &mut Renderer::new(&g.d), &m, camera, [96, 64]);
        assert!(frame == expected, "camera x={x}");
    }
}

#[test]
fn project_texture_normal_map_changes_lighting_after_reopen() {
    use purna_core::asset::{MeshAsset, Section};
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = red_part(&mut m, C::MeshPart, [0., 0., 6.], [1.; 3]);
    let tri = [[-3., -3., 0.], [3., -3., 0.], [0., 3., 0.]];
    let vertices: Vec<_> = tri.iter().chain(tri.iter().rev()).copied().collect();
    let uvs = vertices
        .iter()
        .map(|[x, y, _]| [x / 6. + 0.5, y / 6. + 0.5])
        .collect();
    m.set_geometry(id, vertices.into()).unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([128, 250, 160, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let mut asset = MeshAsset {
        uvs,
        sections: vec![Section {
            count: 6,
            roughness: 1.,
            ..Default::default()
        }],
        textures: vec![bytes.into_inner().into()],
        rig: None,
    };
    let mut r = Renderer::new(&g.d);
    m.set_asset(id, asset.clone()).unwrap();
    let flat = render(&g, &mut r, &m, test_camera(), [96, 64]);
    asset.sections[0].normal_texture = Some(0);
    m.set_asset(id, asset).unwrap();
    let reopened = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    let mapped = render(
        &g,
        &mut Renderer::new(&g.d),
        &reopened,
        test_camera(),
        [96, 64],
    );
    assert_ne!(flat[32 * 96 + 48], mapped[32 * 96 + 48]);
}

/// A white, rough triangle facing the camera, drawn with the given material and images.
/// Returns the centre pixel after a save and reload, using a new renderer.
fn material_pixel(
    g: &Gpu,
    images: &[image::RgbaImage],
    section: purna_core::asset::Section,
) -> [u8; 4] {
    use purna_core::asset::{MeshAsset, Section};
    let mut m = empty_scene();
    let id = red_part(&mut m, C::MeshPart, [0., 0., 6.], [1.; 3]);
    m.set_property(id, "Color", Value::Color3([1.; 3])).unwrap();
    let tri = [[-3., -3., 0.], [3., -3., 0.], [0., 3., 0.]];
    let vertices: Vec<_> = tri.iter().chain(tri.iter().rev()).copied().collect();
    let uvs = vertices
        .iter()
        .map(|[x, y, _]| [x / 6. + 0.5, y / 6. + 0.5])
        .collect();
    m.set_geometry(id, vertices.into()).unwrap();
    let textures = images
        .iter()
        .map(|image| {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            bytes.into_inner().into()
        })
        .collect();
    let asset = MeshAsset {
        uvs,
        sections: vec![Section {
            count: 6,
            roughness: 1.,
            ..section
        }],
        textures,
        rig: None,
    };
    m.set_asset(id, asset).unwrap();
    let reopened = DataModel::from_purna(&m.to_purna().unwrap()).unwrap();
    render(
        g,
        &mut Renderer::new(&g.d),
        &reopened,
        test_camera(),
        [96, 64],
    )[32 * 96 + 48]
}

fn solid(pixel: [u8; 4]) -> image::RgbaImage {
    image::RgbaImage::from_pixel(4, 4, image::Rgba(pixel))
}

#[test]
fn material_emissive_factor_and_map_add_their_own_light() {
    use purna_core::asset::Section;
    let Some(g) = gpu() else { return };
    let dark = Section {
        color: [0., 0., 0., 1.],
        ..Default::default()
    };
    let off = material_pixel(&g, &[], dark.clone());
    let green = Section {
        emissive: [0., 1., 0.],
        ..dark.clone()
    };
    let lit = material_pixel(&g, &[], green);
    assert!(lit[1] > off[1].saturating_add(60), "{off:?} {lit:?}");
    // The map filters the factor; its alpha does not matter.
    let mapped = material_pixel(
        &g,
        &[solid([0, 0, 255, 0])],
        Section {
            emissive: [1.; 3],
            emissive_texture: Some(0),
            ..dark
        },
    );
    assert!(mapped[2] > off[2].saturating_add(60), "{off:?} {mapped:?}");
    assert!(mapped[2] > mapped[1].saturating_add(60), "{mapped:?}");
}

#[test]
fn material_occlusion_dims_indirect_light_by_its_strength() {
    use purna_core::asset::Section;
    let Some(g) = gpu() else { return };
    let black = [solid([0, 0, 0, 255])];
    let shaded = |strength| {
        material_pixel(
            &g,
            &black,
            Section {
                occlusion_texture: Some(0),
                occlusion_strength: strength,
                ..Default::default()
            },
        )
    };
    let open = material_pixel(&g, &black, Section::default());
    let full = shaded(1.);
    let half = shaded(0.5);
    assert_eq!(shaded(0.), open);
    assert!(
        full[0] < half[0] && half[0] < open[0],
        "{full:?} {half:?} {open:?}"
    );
}

#[test]
fn material_normal_scale_weakens_the_normal_map() {
    use purna_core::asset::Section;
    let Some(g) = gpu() else { return };
    let bent = [solid([128, 250, 160, 255])];
    let scaled = |normal_scale| {
        material_pixel(
            &g,
            &bent,
            Section {
                normal_texture: Some(0),
                normal_scale,
                ..Default::default()
            },
        )
    };
    let flat = material_pixel(&g, &bent, Section::default());
    assert_eq!(scaled(0.), flat);
    assert_ne!(scaled(1.), flat);
    assert_ne!(scaled(0.25), scaled(1.));
}

#[test]
fn material_maps_follow_their_own_uv_transforms() {
    use purna_core::asset::{Section, UvTransforms};
    let Some(g) = gpu() else { return };
    // Left half red, right half blue; the centre of the triangle has u = 0.5.
    let halves = image::RgbaImage::from_fn(8, 8, |x, _| {
        image::Rgba(if x < 4 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        })
    });
    let images = [halves];
    let pixel = |color: f32, emissive: f32| {
        // Zero scale pins a map to one texel column, chosen by the offset.
        let column = |u| [[0., 0., u], [0., 1., 0.]];
        material_pixel(
            &g,
            &images,
            Section {
                texture: Some(0),
                emissive: [0.5; 3],
                emissive_texture: Some(0),
                uv_transforms: Some(UvTransforms {
                    color: column(color),
                    emissive: column(emissive),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
    };
    let red = pixel(0.25, 0.25);
    let blue = pixel(0.75, 0.75);
    let mixed = pixel(0.25, 0.75);
    assert!(red[0] > red[2].saturating_add(60), "{red:?}");
    assert!(blue[2] > blue[0].saturating_add(60), "{blue:?}");
    // Albedo keeps the red column while the glow reads the blue one.
    assert!(mixed[2] > red[2].saturating_add(30), "{red:?} {mixed:?}");
    assert!(mixed[0] > blue[0].saturating_add(30), "{blue:?} {mixed:?}");
}

#[test]
fn project_texture_async_first_frame_falls_back_then_matches_sync() {
    let Some(g) = gpu() else { return };
    let mut m = empty_scene();
    let id = red_part(&mut m, C::Part, [0., 0., 6.], [6., 6., 1.]);
    m.set_property(id, "Color", Value::Color3([1.; 3])).unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 255, 0, 255]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    m.set_property(id, "TextureId", Value::Text("green.png".into()))
        .unwrap();
    m.set_texture_image(id, bytes.into_inner().into()).unwrap();
    let sample = |r: &mut Renderer| render(&g, r, &m, test_camera(), [96, 64])[32 * 96 + 48];
    let expected = sample(&mut Renderer::new(&g.d));
    let mut r = Renderer::new(&g.d);
    r.stream_textures();
    assert_ne!(sample(&mut r), expected);
    let start = std::time::Instant::now();
    while sample(&mut r) != expected {
        assert!(start.elapsed().as_secs() < 10, "texture never became ready");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
