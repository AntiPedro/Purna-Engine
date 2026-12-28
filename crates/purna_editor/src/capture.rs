//! Headless egui render and texture readback. No native window or display server.
use super::*;
use wgpu::*;
pub(super) fn save(path: &str, view: &str) -> purna_gfx::Result<()> {
    render(path, view, 10000, false, &mut Vec::new())
}
pub(super) fn benchmark() -> Result<()> {
    let mut results = Vec::new();
    for (n, moving) in [
        (100, false),
        (1000, false),
        (5000, false),
        (10000, false),
        (1000, true),
    ] {
        render("", "bench", n, moving, &mut results)?;
        let json = serde_json::to_string_pretty(&results)?;
        std::fs::write("bench-result.json", &json)?;
        std::fs::write("bench-result.txt",format!("Purna Engine Studio | 1440x810 offscreen | 5 warmup + 300 measured frames per case\nWall time includes device wait, no swapchain. CPU submission includes egui. GPU timestamps exclude egui; null = unavailable. Motion = scripted transforms, not physics. Extra SpawnLocation in every case.\n{json}\n"))?;
    }
    Ok(())
}
/// Focused offscreen probes. Never overwrite historical benchmark data.
pub(super) fn catch_up() -> Result<()> {
    let mut results = Vec::new();
    render("", "static-probe", 10000, false, &mut results)?;
    render("", "play-probe", 1700, false, &mut results)
}
fn spawn_scene() -> Result<DataModel> {
    let mut model = DataModel::new();
    let script = model.create(C::Script, model.service(C::ServerScriptService))?;
    model.set_property(
        script,
        "Source",
        Value::Text(
            r#"#include <Purna.hpp>
void Update(float dt) {
    Instance::New("Part", purna::workspace());
}
"#
            .into(),
        ),
    )?;
    Ok(model)
}

pub(super) fn prepare_spawn() -> Result<()> {
    let model = spawn_scene()?;
    for (name, source) in purna_script::Runtime::play_sources(&model, false)? {
        purna_script::compile_cpp(&name, &source)?;
    }
    Ok(())
}

pub(super) fn spawn_probe(rate: Option<String>) -> Result<()> {
    let hz = rate.as_deref().unwrap_or("240").parse::<usize>()?;
    if !matches!(hz, 60 | 120 | 240) {
        return Err("Expected 60, 120 or 240 Hz".into());
    }
    render("", "spawn-probe", hz, false, &mut Vec::new())
}

fn render(
    path: &str,
    view: &str,
    count: usize,
    moving: bool,
    results: &mut Vec<serde_json::Value>,
) -> Result<()> {
    let mut ids = Vec::new();
    let mut times = Vec::new();
    let mut cpu_sum = 0.;
    let mut stages = [0.; 4];
    let mut waits = 0.;
    let mut gpu = [0.; 2];
    let mut gpu_samples = 0u32;
    let mut draws = [0; 2];
    let mut ui_ms = 0.;
    let mut render_ms = 0.;
    const W: u32 = 1440;
    const H: u32 = 810;
    let instance = Instance::new(&InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
        .ok_or("No headless adapter")?;
    eprintln!("Capture adapter: {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(
        &DeviceDescriptor {
            required_features: purna_gfx::device_features(&adapter),
            ..Default::default()
        },
        None,
    ))?;
    let ctx = egui::Context::default();
    theme::apply(&ctx, false);
    let mut editor = Editor::default();
    let mut dock = layout();
    let spawn = view == "spawn-probe";
    let mut samples = Vec::new();
    let dynamic = view == "play-probe" || spawn;
    let probe = dynamic || view == "static-probe";
    match view {
        "spawn-probe" => {
            editor.model = spawn_scene()?;
            editor.model.set_property(
                editor.model.service(C::Workspace),
                "PhysicsHz",
                Value::Number(count as f64),
            )?;
            if purna_script::Runtime::play_sources(&editor.model, false)?
                .iter()
                .any(|(_, src)| !purna_script::is_cpp_ready(src))
            {
                return Err("Use the precompiled spawn probe cache from the Windows build".into());
            }
        }
        "bench" | "play-probe" | "static-probe" => {
            let ws = editor.model.service(C::Workspace);
            for i in 0..count - usize::from(!moving && !dynamic) {
                let id = editor.model.create(C::Part, ws)?;
                ids.push(id);
                if dynamic {
                    editor
                        .model
                        .set_property(id, "Anchored", Value::Bool(false))?;
                }
                editor.model.set_property(
                    id,
                    "Position",
                    Value::Vector3([
                        (i % 100) as f32 * 1.5 - 75.,
                        if dynamic { 60. } else { 0.5 },
                        (i / 100) as f32 * 1.5 - count as f32 * 0.0075,
                    ]),
                )?;
                editor
                    .model
                    .set_property(id, "Size", Value::Vector3([1.; 3]))?;
            }
        }
        "lights" => {
            editor.insert(C::Part)?;
            let ws = editor.model.service(C::Workspace);
            for (class, x, rgb) in [
                (C::PointLight, -4., [1., 0.32, 0.15]),
                (C::SpotLight, 4., [0.12, 0.45, 1.]),
            ] {
                let id = editor.model.create(class, ws)?;
                editor
                    .model
                    .set_property(id, "Position", Value::Vector3([x, 5., 0.]))?;
                editor.model.set_property(id, "Color", Value::Color3(rgb))?;
            }
            editor.selection = None;
        }
        "coin" => {
            editor.model = purna_core::games::example(1)?;
            editor.control("Play")?;
        }
        "play" => editor.control("Play")?,
        "baseplate" => {
            editor.selection = editor
                .model
                .child(editor.model.service(C::Workspace), "Baseplate")
        }
        "gizmo" => {
            editor.insert(C::Part)?;
            editor.insert(C::Part)?;
            editor.bar.tool = "Move";
        }
        "script" => editor.open_starter("Avatar"),
        "insert" => editor.insert_at(
            editor.model.service(C::ServerScriptService),
            egui::pos2(1180., 341.),
        ),
        "home" | "stats" | "msaa" | "post" | "skin0" | "skin1" => {}
        _ => return Err("Expected home, script, stats or insert".into()),
    }
    if dynamic {
        editor.control("Play")?;
    }
    let format = TextureFormat::Rgba8Unorm;
    let size = Extent3d {
        width: W,
        height: H,
        depth_or_array_layers: 1,
    };
    let tex = device.create_texture(&TextureDescriptor {
        label: Some("Studio capture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let x4 = matches!(view, "msaa" | "post");
    let post = view == "post";
    let skin = match view {
        "skin0" => Some(0.),
        "skin1" => Some(1.),
        _ => None,
    };
    let bench = view == "bench" || probe;
    let stats = view != "script";
    let view = tex.create_view(&Default::default());
    let mut renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);
    editor.viewport = viewport::Viewport::new(&device, &mut renderer);
    if let Some(t) = skin {
        let id = editor.import_model(std::path::Path::new("assets/hinge.gltf"))?;
        editor
            .model
            .set_property(id, "Position", Value::Vector3([0., 4., 0.]))?;
        editor.viewport.camera.frame(&editor.model, id);
        editor
            .model
            .set_property(id, "AnimationTime", Value::Number(t))?;
        editor.selection = None;
    }
    editor.viewport.stats = stats;
    editor.viewport.x4 = x4;
    editor.viewport.bloom = post;
    editor.viewport.grade = post;
    if spawn {
        editor.viewport.camera.eye = purna_renderer::Vec3::new(0., 12., -40.);
    } else if bench {
        editor.viewport.camera.eye = purna_renderer::Vec3::new(0., 55., -105.);
        editor.viewport.camera.rotate(0.6055, 0.2, false);
    }
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [W, H],
        pixels_per_point: 1.,
    };
    let spawn_target = if spawn {
        let n = std::env::var("PURNA_SPAWN_PARTS")
            .unwrap_or_else(|_| "1560".into())
            .parse::<usize>()?;
        if !(1560..=5800).contains(&n) || !n.is_multiple_of(2) {
            return Err("PURNA_SPAWN_PARTS must be even, 1560..5800".into());
        }
        n
    } else {
        0
    };
    for frame in 0..if spawn {
        spawn_target / 2
    } else if probe {
        35
    } else if path.is_empty() {
        305
    } else if bench {
        15
    } else {
        6
    } {
        let begin = std::time::Instant::now();
        if moving {
            for (i, &id) in ids.iter().enumerate() {
                editor.model.set_property(
                    id,
                    "Position",
                    Value::Vector3([
                        (i % 100) as f32 * 1.5 - 75.,
                        1.5 + (frame as f32 * 0.08 + i as f32).sin(),
                        (i / 100) as f32 * 1.5 - 7.5,
                    ]),
                )?;
            }
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(W as f32, H as f32),
            )),
            time: Some(frame as f64 / if probe { 60. } else { 10. }),
            ..Default::default()
        };
        let ui_start = std::time::Instant::now();
        let out = ctx.run(input, |ctx| editor.frame(ctx, &mut dock));
        let draw_start = std::time::Instant::now();
        editor.render_scene(&device, &queue, &mut renderer)?;
        let draw_time = draw_start.elapsed().as_secs_f64() * 1000.;
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, data) in &out.textures_delta.set {
            renderer.update_texture(&device, &queue, *id, data)
        }
        let mut enc = device.create_command_encoder(&Default::default());
        let cmds = renderer.update_buffers(&device, &queue, &mut enc, &jobs, &screen);
        {
            let pass = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        queue.submit(cmds.into_iter().chain([enc.finish()]));
        if bench {
            let cpu = begin.elapsed().as_secs_f64() * 1000.;
            let waiting = std::time::Instant::now();
            device.poll(Maintain::Wait);
            let end = std::time::Instant::now();
            editor.viewport.record_frame(
                end,
                Some((end - begin).as_secs_f64() * 1000.),
                editor.play.is_some(),
            );
            if spawn {
                let elapsed = begin.elapsed().as_secs_f64() * 1000.;
                let sim = &editor.play.as_ref().ok_or("Play failed")?.sim;
                let ws = editor.model.service(C::Workspace);
                let parts = editor.model.children(ws).len();
                samples.push((
                    sim.ticks,
                    parts,
                    elapsed,
                    sim.frame_ms[0],
                    sim.frame_ms[1],
                    draw_time,
                    sim.phase_ms,
                    draw_start.duration_since(ui_start).as_secs_f64() * 1000.
                        - sim.frame_ms.iter().sum::<f64>(),
                    waiting.duration_since(draw_start).as_secs_f64() * 1000. - draw_time,
                    end.duration_since(waiting).as_secs_f64() * 1000.,
                ));
                if frame % 100 == 99 {
                    eprintln!(
                        "spawn frame={frame} ticks={} children={parts} physics={:.2}",
                        sim.ticks, sim.frame_ms[0]
                    );
                }
            }
            if frame >= 5 {
                waits += waiting.elapsed().as_secs_f64() * 1000.;
                times.push(begin.elapsed().as_secs_f64() * 1000.);
                cpu_sum += cpu;
                render_ms += draw_time;
                ui_ms += cpu - draw_time - draw_start.duration_since(begin).as_secs_f64() * 1000.
                    + draw_start.duration_since(ui_start).as_secs_f64() * 1000.;
                if let Some(scene) = editor.viewport.metrics() {
                    draws = scene.submitted;
                    for (dst, t) in stages.iter_mut().zip(scene.cpu_ms) {
                        *dst += t;
                    }
                    if let Some([a, b]) = scene.passes {
                        gpu[0] += a;
                        gpu[1] += b;
                        gpu_samples += 1;
                    }
                }
            }
        }
        for id in out.textures_delta.free {
            renderer.free_texture(&id)
        }
    }
    if bench {
        if spawn {
            let sim = &editor.play.as_ref().ok_or("Play stopped")?.sim;
            let ws = editor.model.service(C::Workspace);
            let spawned = editor
                .model
                .children(ws)
                .iter()
                .filter(|&&id| {
                    editor.model.class(id) == Some(C::Part)
                        && editor.model.property(id, "Anchored") != Some(&Value::Bool(true))
                })
                .count();
            let hz = editor.model.physics_hz();
            if sim.physics_steps() != sim.ticks * u64::from(hz) / 120 || spawned as u64 != sim.ticks
            {
                return Err(format!(
                    "Unexpected cadence: {hz} Hz, {} ticks, {} steps, {spawned} parts",
                    sim.ticks,
                    sim.physics_steps()
                )
                .into());
            }
            if sim.has_errors() || spawned < 1500 || spawned != spawn_target {
                return Err(format!("Spawn failed: {spawned}, {:?}", sim.output).into());
            }
            std::fs::write(
                "spawn-result.json",
                serde_json::to_vec(
                    &serde_json::json!({"adapter":adapter.get_info().name,"spawned":spawned,"physics_hz":hz,"physics_steps":sim.physics_steps(),"columns":["ticks","children","frame_ms","physics_ms","other_sim_ms","draw_ms","phases","editor_ms","submit_ms","wait_ms"],"phases":["sync","controllers","rapier","contacts","publish","client","server","post","events"],"samples":samples}),
                )?,
            )?;
            return Ok(());
        }
        if dynamic && !ids.iter().all(|&id|matches!(editor.model.property(id,"Position"),Some(Value::Vector3(p)) if p[1]<60.)) {
            return Err("Not all 1700 Parts fell during Play".into());
        }
        times.sort_by(f64::total_cmp);
        let n = times.len() as f64;
        let info = adapter.get_info();
        let gpu_mean = |value: f64| (gpu_samples > 0).then(|| value / f64::from(gpu_samples));
        let mut result = serde_json::json!({
          "gpu":info.name,"backend":format!("{:?}",info.backend),"driver":info.driver_info,
          "process_rss_mib":rss(),"parts":ids.len()+1,"moving":if moving || dynamic {ids.len()}else{0},
          "frames":times.len(),"mean_ms":times.iter().sum::<f64>()/n,
          "p95_ms":times[(n*0.95).ceil() as usize-1],"p99_ms":times[(n*0.99).ceil() as usize-1],
          "cpu_submit_ms":cpu_sum/n,"cpu_render_ms":render_ms/n,"cpu_egui_and_submit_ms":ui_ms/n,
          "cpu_sync_ms":stages[0]/n,"cpu_culling_ms":stages[1]/n,"cpu_shadow_ms":stages[2]/n,
          "cpu_scene_encode_ms":stages[3]/n,"present_ms":null,"device_wait_ms":waits/n,
          "gpu_samples":gpu_samples,"gpu_shadow_ms":gpu_mean(gpu[0]),"gpu_scene_ms":gpu_mean(gpu[1]),
          "gpu_ms":gpu_mean(gpu[0]+gpu[1]),"draw_calls_last":draws[0],"triangles_last":draws[1]});
        if probe {
            result["indirect"] = serde_json::json!(editor
                .viewport
                .metrics()
                .is_some_and(|scene| scene.uses_indirect()));
            result["offscreen_fps"] = serde_json::json!(1000. * n / times.iter().sum::<f64>());
            result["play_ticks"] =
                serde_json::json!(editor.play.as_ref().map(|state| state.sim.ticks));
        }
        println!("{result}");
        results.push(result);
        if path.is_empty() {
            return Ok(());
        }
    }
    let stride = (4 * W).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(stride * H),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([enc.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    let _ = device.poll(Maintain::Wait);
    rx.recv()??;
    let bytes = slice.get_mapped_range();
    let rgba: Vec<u8> = bytes
        .chunks_exact(stride as usize)
        .flat_map(|line| line[..4 * W as usize].iter().copied())
        .collect();
    image::save_buffer(path, &rgba, W, H, image::ColorType::Rgba8)?;
    Ok(())
}

#[cfg(not(windows))]
fn rss() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|s| s.starts_with("VmRSS:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<f64>().ok()? / 1024.)
}
#[cfg(windows)]
fn rss() -> Option<f64> {
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("(Get-Process -Id {}).WorkingSet64", std::process::id()),
        ])
        .output()
        .ok()?;
    Some(
        std::str::from_utf8(&output.stdout)
            .ok()?
            .trim()
            .parse::<f64>()
            .ok()?
            / 1048576.,
    )
}
