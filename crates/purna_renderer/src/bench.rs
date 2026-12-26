//! Frame cost at 100 / 1 000 / 10 000 parts. Run with
//! `cargo test --release -p purna_renderer frame_cost -- --ignored --nocapture`.
use super::gpu_tests::gpu;
use super::*;
use purna_core::Value;
use std::time::Instant;

fn scene(count: usize) -> (DataModel, Vec<InstanceId>) {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    let side = (count as f32).sqrt().ceil() as usize;
    let ids = (0..count)
        .map(|i| {
            let id = m.create(C::Part, ws).unwrap();
            let p = [
                (i % side) as f32 * 3. - side as f32 * 1.5,
                1.,
                (i / side) as f32 * 3. - side as f32 * 1.5,
            ];
            m.set_property(id, "Position", Value::Vector3(p)).unwrap();
            m.set_property(id, "Size", Value::Vector3([1.; 3])).unwrap();
            m.set_property(id, "Shape", Value::Enum(i % 3)).unwrap();
            id
        })
        .collect();
    (m, ids)
}
fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))?
                .trim()
                .trim_end_matches(" kB")
                .parse::<f64>()
                .ok()
        })
        .map_or(f64::NAN, |kb| kb / 1024.)
}

#[test]
#[ignore = "benchmark"]
fn frame_cost() {
    let Some(g) = gpu() else { return };
    println!("| parts | case | CPU draw ms | sync/cull/shadow/encode | GPU ms | draws | RSS MB |");
    for count in [100, 1000, 10000] {
        let (mut m, ids) = scene(count);
        let mut r = Renderer::new(&g.d);
        r.resize(&g.d, [1280, 720]);
        for case in ["idle", "camera", "1% move", "all move", "lighting"] {
            let mut camera = Camera {
                eye: Vec3::new(0., 40., -90.),
                fov: 1.05,
                yaw: 0.,
                pitch: -0.4,
                distance: 16.,
            };
            let frames = if count == 10000 { 12 } else { 30 };
            let (mut cpu, mut gpu_ms, mut parts) = (0., 0., [0.; 4]);
            for frame in 0..frames + 2 {
                match case {
                    "camera" => camera.rotate(0.01, 0., false),
                    "1% move" | "all move" => {
                        let step = if case == "all move" { 1 } else { 100 };
                        for &id in ids.iter().step_by(step) {
                            let Some(Value::Vector3(mut p)) = m.property(id, "Position").cloned()
                            else {
                                continue;
                            };
                            p[1] = 1. + (frame as f32 * 0.3).sin();
                            m.set_property(id, "Position", Value::Vector3(p)).unwrap();
                        }
                    }
                    "lighting" => {
                        let light = m.service(C::Lighting);
                        m.set_property(light, "FogEnd", Value::Number(500. + f64::from(frame)))
                            .unwrap();
                    }
                    _ => {}
                }
                let start = Instant::now();
                r.draw(&g.d, &g.q, &m, camera, true, false).unwrap();
                let submit = start.elapsed().as_secs_f64() * 1000.;
                let wait = Instant::now();
                g.d.poll(purna_gfx::wgpu::Maintain::Wait);
                if frame >= 2 {
                    cpu += submit;
                    gpu_ms += wait.elapsed().as_secs_f64() * 1000.;
                    for (sum, v) in parts.iter_mut().zip(r.cpu_ms) {
                        *sum += v;
                    }
                }
            }
            let n = f64::from(frames);
            let [a, b, c, d] = parts.map(|v| v / n);
            println!(
                "| {count} | {case} | {:.2} | {a:.2}/{b:.2}/{c:.2}/{d:.2} | {:.1} | {} | {:.0} |",
                cpu / n,
                gpu_ms / n,
                r.submitted[0],
                rss_mb()
            );
        }
    }
}

#[test]
#[ignore = "benchmark"]
fn imported_mesh_cost() {
    let Some(g) = gpu() else { return };
    let mut m = DataModel::new();
    let id = m.create(C::MeshPart, m.service(C::Workspace)).unwrap();
    let tri = [[-0.5, -0.5, 0.], [0.5, -0.5, 0.], [0., 0.5, 0.]];
    let mesh: Vec<[f32; 3]> = (0..99_999).map(|i| tri[i % 3]).collect();
    m.set_geometry(id, mesh.into()).unwrap();
    let mut r = Renderer::new(&g.d);
    r.resize(&g.d, [320, 180]);
    let mut camera = Camera::default();
    let mut cpu = 0.;
    for frame in 0..22 {
        camera.rotate(0.002, 0., false);
        let start = Instant::now();
        r.draw(&g.d, &g.q, &m, camera, false, false).unwrap();
        if frame >= 2 {
            cpu += start.elapsed().as_secs_f64() * 1000.;
        }
        g.d.poll(purna_gfx::wgpu::Maintain::Wait);
    }
    println!(
        "| mesh 33k tris, camera moving | CPU draw ms {:.2} |",
        cpu / 20.
    );
}

/// Frame time of each graphics switch against the defaults, one change at a time.
#[test]
#[ignore = "benchmark"]
fn frame_cost_of_graphics_options() {
    let Some(g) = gpu() else { return };
    let (mut m, _) = scene(1000);
    let light = m.service(C::Lighting);
    let mut r = Renderer::new(&g.d);
    r.resize(&g.d, [1280, 720]);
    println!("| graphics option (1000 parts, 1280x720) | frame ms |");
    let cases = [
        ("defaults", "ShadowQuality", Value::Enum(2)),
        ("shadows low", "ShadowQuality", Value::Enum(1)),
        ("shadows off", "ShadowQuality", Value::Enum(0)),
        (
            "ambient occlusion on",
            "AmbientOcclusion",
            Value::Bool(true),
        ),
        ("fog off", "FogEnabled", Value::Bool(false)),
        ("reflections off", "ReflectionsEnabled", Value::Bool(false)),
        ("indirect light on", "IndirectLighting", Value::Bool(true)),
    ];
    for (label, key, value) in cases {
        let before = m.property(light, key).cloned();
        m.set_property(light, key, value).unwrap();
        let mut total = 0.;
        for frame in 0..32 {
            let mut camera = Camera {
                eye: Vec3::new(0., 40., -90.),
                fov: 1.05,
                yaw: 0.,
                pitch: -0.4,
                distance: 16.,
            };
            // Move the camera a little so that shadows are redrawn every frame.
            camera.rotate(0.002 * frame as f32, 0., false);
            let start = Instant::now();
            r.draw(&g.d, &g.q, &m, camera, false, false).unwrap();
            g.d.poll(purna_gfx::wgpu::Maintain::Wait);
            if frame >= 2 {
                total += start.elapsed().as_secs_f64() * 1000.;
            }
        }
        println!("| {label} | {:.2} |", total / 30.);
        // Back to the value it had; every option above has a stored default.
        if let Some(before) = before {
            m.set_property(light, key, before).unwrap();
        }
    }
}

/// A wide world: boxes, spheres and cylinders spread over 1200 x 1200 studs.
#[test]
#[ignore = "benchmark"]
fn big_world_cost() {
    let Some(g) = gpu() else { return };
    let (mut m, ids) = scene(10000);
    for (i, &id) in ids.iter().enumerate() {
        let p = [
            (i % 100) as f32 * 12. - 600.,
            1.,
            (i / 100) as f32 * 12. - 600.,
        ];
        m.set_property(id, "Position", Value::Vector3(p)).unwrap();
        m.set_property(id, "Size", Value::Vector3([3.; 3])).unwrap();
    }
    let mut r = Renderer::new(&g.d);
    r.resize(&g.d, [1280, 720]);
    let mut camera = Camera {
        eye: Vec3::new(0., 40., -600.),
        fov: 1.05,
        yaw: 0.,
        pitch: -0.15,
        distance: 16.,
    };
    println!("| big world, 10000 parts | CPU draw ms | GPU ms | triangles | RSS MB |");
    let lighting = m.service(C::Lighting);
    let workspace = m.service(C::Workspace);
    m.set_property(workspace, "StreamingTargetRadius", Value::Number(300.))
        .unwrap();
    for (label, detail, streaming) in [
        ("full detail", false, false),
        ("level of detail", true, false),
        ("level of detail, streaming 300", true, true),
    ] {
        m.set_property(workspace, "StreamingEnabled", Value::Bool(streaming))
            .unwrap();
        m.set_property(lighting, "LevelOfDetail", Value::Bool(detail))
            .unwrap();
        let (mut cpu, mut gpu_ms) = (0., 0.);
        for frame in 0..10 {
            camera.rotate(0.01, 0., false);
            let start = Instant::now();
            r.draw(&g.d, &g.q, &m, camera, false, false).unwrap();
            let submit = start.elapsed().as_secs_f64() * 1000.;
            let wait = Instant::now();
            g.d.poll(purna_gfx::wgpu::Maintain::Wait);
            if frame >= 2 {
                cpu += submit;
                gpu_ms += wait.elapsed().as_secs_f64() * 1000.;
            }
        }
        println!(
            "| {label} | {:.2} | {:.1} | {} | {:.0} |",
            cpu / 8.,
            gpu_ms / 8.,
            r.triangles(),
            rss_mb()
        );
    }
}
