//! Native standalone host and single-file packager. No Studio dependency.
use purna_runtime::audio;
mod hud;
mod parity;
use purna_core::{ClassName as C, DataModel, Value};
use purna_gfx::{
    wgpu,
    winit::{
        event::{MouseButton, MouseScrollDelta, WindowEvent},
        keyboard::{KeyCode, PhysicalKey},
    },
    Client, Graphics, Result,
};
use purna_renderer::{Camera, Renderer};
use purna_runtime::{Input, Mode, Play};
use std::{collections::HashSet, env, fs, io::Write, sync::OnceLock, time::Instant};
static PROJECT: OnceLock<String> = OnceLock::new();
/// Scene only (no compiled scripts).
const MAGIC: &[u8] = b"PURNAPK1";
/// Scene preceded by the compiled WebAssembly of its C++ scripts.
const MAGIC_WASM: &[u8] = b"PURNAPK2";
/// Split `...payload | u64 length` from the end of `data`.
fn take(data: &[u8]) -> Result<(&[u8], &[u8])> {
    let (content, len) = data
        .split_at_checked(data.len().checked_sub(8).ok_or("Bad header")?)
        .ok_or("Bad trailer")?;
    let size = usize::try_from(u64::from_le_bytes(len.try_into()?))?;
    Ok(content.split_at(content.len().checked_sub(size).ok_or("Truncated package")?))
}
fn append(out: &mut Vec<u8>, payload: &[u8]) {
    out.extend_from_slice(payload);
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
}
/// Trailer of a packaged game: compiled modules, scene, magic.
fn package(scene: &str, modules: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut blob = vec![];
    for (key, wasm) in modules {
        append(&mut blob, wasm);
        blob.extend_from_slice(&key.to_le_bytes());
    }
    let mut out = vec![];
    append(&mut out, &blob);
    append(&mut out, scene.as_bytes());
    out.extend_from_slice(MAGIC_WASM);
    out
}
/// Register the modules of a PURNAPK2 package.
fn load_modules(data: &[u8]) -> Result<()> {
    let Some(data) = data.strip_suffix(MAGIC_WASM) else {
        return Ok(());
    };
    let mut blob = take(take(data)?.0)?.1;
    while !blob.is_empty() {
        let (rest, key) = blob
            .split_at_checked(blob.len().checked_sub(8).ok_or("Bad module")?)
            .ok_or("Bad module")?;
        let (rest, wasm) = take(rest)?;
        purna_script::preload_cpp(u64::from_le_bytes(key.try_into()?), wasm.to_vec());
        blob = rest;
    }
    Ok(())
}
fn project(data: &[u8]) -> Result<Option<&str>> {
    let Some(data) = data
        .strip_suffix(MAGIC)
        .or_else(|| data.strip_suffix(MAGIC_WASM))
    else {
        return Ok(None);
    };
    Ok(Some(std::str::from_utf8(take(data)?.1)?))
}
/// A `.purna` project, or a folder of `*.server.cpp` / `*.client.cpp` files.
fn load(path: &std::path::Path) -> Result<String> {
    if path.is_dir() {
        let model = purna_core::games::from_cpp_dir(path).map_err(|e| e.to_string())?;
        Ok(model.to_purna()?)
    } else {
        Ok(fs::read_to_string(path)?)
    }
}
/// Copy the images and sounds of a game folder next to its package, never overwriting.
fn copy_assets(from: &std::path::Path, out: &std::path::Path, scene: &str) -> Result<()> {
    let to = match out.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => std::path::Path::new("."),
    };
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let asset = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "wav" | "ogg" | "csv"
            )
        });
        let Some(name) = path.file_name().filter(|_| asset) else {
            continue;
        };
        if !entry.file_type()?.is_file() {
            continue;
        }
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        {
            let Some(n) = name.to_str() else { continue };
            if !scene.contains(&format!(r#"\"{n}\""#)) && !scene.contains(&format!("\"{n}\"")) {
                continue;
            }
        }
        if !to.join(name).exists() {
            fs::copy(&path, to.join(name))?;
        }
    }
    Ok(())
}
// Keep native player binaries (including signed Mach-O files) byte-for-byte intact.
fn player_data(exe: &std::path::Path) -> Result<Vec<u8>> {
    if exe.file_stem().is_some_and(|s| s == "PurnaGame") && exe.with_extension("purnapkg").is_file()
    {
        let bytes = fs::read(exe.with_extension("purnapkg"))?;
        if !bytes.ends_with(MAGIC_WASM) || project(&bytes)?.is_none() {
            return Err("Invalid PurnaGame.purnapkg".into());
        }
        return Ok(bytes);
    }
    Ok(fs::read(exe)?)
}
fn main() -> Result<()> {
    let exe = env::current_exe()?;
    let data = player_data(&exe)?;
    let args: Vec<_> = env::args_os().skip(1).collect();
    // Packaged games ship compiled modules and must never fetch a toolchain.
    if project(&data)?.is_none() {
        purna_script::allow_sdk_download();
    }
    if args.first().is_some_and(|a| a == "sdk") {
        let dir = purna_script::ensure_wasi_sdk()?;
        println!("wasi-sdk: {}", dir.display());
        return Ok(());
    }
    // Headless multiplayer: `serve [addr] [project.purna] [seconds]` and `join [addr]`.
    if let Some(command @ ("serve" | "join")) = args.first().and_then(|a| a.to_str()) {
        let addr = args
            .get(1)
            .and_then(|a| a.to_str())
            .unwrap_or("127.0.0.1:7777");
        if command == "join" {
            return purna_runtime::net::join(addr);
        }
        let model = match args
            .get(2)
            .map(std::path::Path::new)
            .filter(|p| p.as_os_str() != "demo")
        {
            Some(path) => DataModel::from_purna(&load(path)?)?,
            None => purna_runtime::net::demo_scene()?,
        };
        let seconds = args.get(3).and_then(|a| a.to_str()?.parse().ok());
        return purna_runtime::net::serve(addr, model, seconds.unwrap_or(f32::MAX));
    }
    let scene = if let Some(text) = project(&data)? {
        load_modules(&data)?;
        text.to_owned()
    } else if let Some(command @ ("run" | "stats" | "--check")) =
        args.first().and_then(|a| a.to_str())
    {
        let path = args.get(1).ok_or(
            "purna stats project.purna | run project.purna [frames] | --check project.purna",
        )?;
        let mut model = DataModel::from_purna(&load(path.as_ref())?)?;
        if command == "stats" {
            let mut stack = vec![model.root()];
            let mut counts = std::collections::BTreeMap::new();
            while let Some(id) = stack.pop() {
                if let Some(class) = model.class(id) {
                    *counts.entry(class.name()).or_insert(0usize) += 1;
                }
                stack.extend_from_slice(model.children(id));
            }
            println!("Instances: {}", model.len());
            for (class, n) in counts {
                println!("{class}: {n}");
            }
            return Ok(());
        }
        let frames = if command == "--check" {
            6
        } else {
            args.get(2)
                .map(|n| n.to_string_lossy().parse::<u32>())
                .transpose()?
                .unwrap_or(60)
        };
        if !(1..=36000).contains(&frames) {
            return Err("frames must be in 1..=36000".into());
        }
        let mut sim = Play::start(&mut model, Mode::Test)?;
        for _ in 0..frames {
            sim.advance(&mut model, 1. / 60., &Input::default());
            let failed = sim.has_errors();
            for (ctx, line) in sim.output.drain(..) {
                println!("{ctx} {line:?}");
            }
            if failed {
                return Err("simulation failed".into());
            }
        }
        println!("Simulation ticks: {}", sim.ticks);
        return Ok(());
    } else if args.first().is_some_and(|a| a == "parity") {
        parity::report();
        return Ok(());
    } else if args.first().is_some_and(|a| a == "build" || a == "pack") {
        let source = std::path::PathBuf::from(
            args.get(1)
                .ok_or("purna build project.purna|folder [output]")?,
        );
        let text = load(&source)?;
        // Compile now so the player never needs wasi-sdk.
        let model = DataModel::from_purna(&text)?;
        let modules = purna_script::cpp_sources(&model)?
            .iter()
            .map(|(name, source)| {
                purna_script::compile_cpp(name, source)
                    .map(|wasm| (purna_script::module_key(source), wasm))
                    .map_err(|e| format!("{name}: {e}"))
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let out = args.get(2).cloned().unwrap_or_else(|| {
            if cfg!(windows) {
                "game.exe".into()
            } else {
                "game".into()
            }
        });
        let portable = args[0] == "pack";
        if portable
            && std::path::Path::new(&out)
                .extension()
                .is_none_or(|e| e != "purnapkg")
        {
            return Err("purna pack project.purna output.purnapkg".into());
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&out)?;
        if !portable {
            file.write_all(&data)?;
        }
        file.write_all(&package(&text, &modules))?;
        file.sync_all()?;
        if !portable {
            fs::set_permissions(&out, fs::metadata(exe)?.permissions())?;
        }
        if source.is_dir() {
            copy_assets(&source, out.as_ref(), &text)?;
        }
        return Ok(());
    } else if args.first().is_some_and(|a| a == "example") {
        let index = args
            .get(1)
            .ok_or("example index 0..5")?
            .to_string_lossy()
            .parse::<usize>()?;
        if index >= 6 {
            return Err("example index 0..5".into());
        }
        let text = purna_core::games::example(index)?.to_purna()?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(args.get(2).ok_or("output.purna")?)?;
        file.write_all(text.as_bytes())?;
        return Ok(());
    } else {
        load(
            args.first()
                .ok_or(
                    "purna game.purna|folder | parity | run game [frames] | stats game | build game [output] | sdk | example 0..5 output.purna",
                )?
                .as_ref(),
        )?
    };
    // `Image` and `SoundId` paths are relative to the game: beside the package or the project.
    let base = if project(&data)?.is_some() {
        exe.parent().map(std::path::Path::to_path_buf)
    } else {
        args.first().map(std::path::Path::new).and_then(|p| {
            if p.is_dir() {
                Some(p.to_path_buf())
            } else {
                p.parent().map(std::path::Path::to_path_buf)
            }
        })
    };
    drop(data);
    DataModel::from_purna(&scene)?;
    if let Some(base) = base.filter(|b| !b.as_os_str().is_empty()) {
        env::set_current_dir(base)?;
    }
    PROJECT.set(scene).map_err(|_| "already loaded")?;
    purna_gfx::run::<Game>("Purna")
}
struct Game {
    model: DataModel,
    play: Play,
    scene: Renderer,
    camera: Camera,
    blit: wgpu::util::TextureBlitter,
    last: Instant,
    keys: HashSet<KeyCode>,
    mouse: [f32; 2],
    cursor: Option<[f32; 2]>,
    looking: bool,
    /// Left button held (Tool activation).
    held: bool,
    frames_left: Option<u8>,
    hud: hud::Hud,
    audio: audio::Audio,
    pointer: hud::Mouse,
    typed: Vec<String>,
}
impl Client for Game {
    fn srgb() -> bool {
        true
    }
    fn init(g: &Graphics) -> Result<Self> {
        let mut model = DataModel::from_purna(PROJECT.get().ok_or("Missing project")?)?;
        let play = Play::start(&mut model, Mode::Test)?;
        Ok(Self {
            model,
            play,
            scene: {
                let mut scene = Renderer::new(&g.device);
                scene.stream_textures();
                scene.interactive_water(true);
                scene
            },
            camera: Default::default(),
            blit: wgpu::util::TextureBlitter::new(&g.device, g.format()),
            last: Instant::now(),
            keys: HashSet::new(),
            mouse: [0.; 2],
            hud: hud::Hud::new(g),
            audio: audio::Audio::default(),
            pointer: Default::default(),
            typed: Vec::new(),
            cursor: None,
            looking: false,
            held: false,
            frames_left: env::args_os().nth(1).filter(|s| s == "--smoke").map(|_| 3),
        })
    }
    fn finished(&self) -> bool {
        self.frames_left == Some(0)
    }
    fn event(&mut self, g: &Graphics, e: &WindowEvent) {
        match e {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state.is_pressed() {
                        if self.play.focus().is_some() {
                            let piece = match k {
                                KeyCode::Backspace => Some("\u{8}"),
                                KeyCode::Escape => Some("\u{1b}"),
                                KeyCode::Enter | KeyCode::NumpadEnter => Some("\r"),
                                _ => event.text.as_deref(),
                            };
                            self.typed.extend(piece.map(str::to_owned));
                        }
                        self.keys.insert(k);
                    } else {
                        self.keys.remove(&k);
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.looking = false;
                self.held = false;
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                if state.is_pressed() {
                    self.pointer.pressed = true;
                    self.held = true;
                } else {
                    self.pointer.released = true;
                    self.held = false;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let [x, y] = match delta {
                    MouseScrollDelta::LineDelta(x, y) => [x * 40., y * 40.],
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(g.window.scale_factor());
                        [p.x, p.y]
                    }
                };
                self.pointer.wheel[0] += x;
                self.pointer.wheel[1] += y;
            }
            WindowEvent::CursorLeft { .. } => self.pointer.at = None,
            WindowEvent::MouseInput {
                button: MouseButton::Right,
                state,
                ..
            } => {
                self.looking = state.is_pressed();
                if !state.is_pressed() {
                    self.pointer.secondary = true;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = [position.x as f32, position.y as f32];
                let logical = position.to_logical::<f32>(g.window.scale_factor());
                self.pointer.at = Some([logical.x, logical.y]);
                if let Some(old) = self.cursor.replace(p).filter(|_| self.looking) {
                    for j in 0..2 {
                        self.mouse[j] += p[j] - old[j];
                    }
                }
            }
            _ => {}
        }
    }
    fn draw(&mut self, g: &Graphics, target: &wgpu::TextureView) -> Result<()> {
        use KeyCode::*;
        let typing = hud::type_text(&mut self.play, &mut self.model, &mut self.typed);
        let mut input = Input {
            keys: [
                (KeyW, "W"),
                (KeyA, "A"),
                (KeyS, "S"),
                (KeyD, "D"),
                (Space, "Space"),
                (ArrowUp, "Up"),
                (ArrowDown, "Down"),
                (ArrowLeft, "Left"),
                (ArrowRight, "Right"),
                (ShiftLeft, "LeftShift"),
                (ControlLeft, "LeftControl"),
                (KeyE, "E"),
                (KeyB, "B"),
                (KeyC, "C"),
                (KeyG, "G"),
                (KeyH, "H"),
                (KeyI, "I"),
                (KeyJ, "J"),
                (KeyK, "K"),
                (KeyL, "L"),
                (KeyM, "M"),
                (KeyN, "N"),
                (KeyO, "O"),
                (KeyP, "P"),
                (KeyQ, "Q"),
                (KeyT, "T"),
                (KeyU, "U"),
                (KeyV, "V"),
                (KeyX, "X"),
                (KeyY, "Y"),
                (KeyZ, "Z"),
                (Digit0, "0"),
                (Enter, "Enter"),
                (Tab, "Tab"),
                (KeyF, "F"),
                (KeyR, "R"),
                (Digit1, "1"),
                (Digit2, "2"),
                (Digit3, "3"),
                (Digit4, "4"),
                (Digit5, "5"),
                (Digit6, "6"),
                (Digit7, "7"),
                (Digit8, "8"),
                (Digit9, "9"),
                (Backspace, "Backspace"),
            ]
            .into_iter()
            .filter_map(|(key, name)| self.keys.contains(&key).then_some(name))
            .collect(),
            mouse: std::mem::take(&mut self.mouse),
        };
        if typing {
            input.keys.clear();
        } else if self.held {
            input.keys.push("MouseButton1");
        }
        let now = Instant::now();
        self.play.advance(
            &mut self.model,
            now.duration_since(self.last).as_secs_f64(),
            &input,
        );
        self.last = now;
        for (ctx, msg) in self.play.output.drain(..) {
            eprintln!("{ctx}: {msg:?}")
        }
        if let Some(Value::Text(text)) = self
            .model
            .child(self.model.service(C::StarterGui), "HUD")
            .and_then(|id| self.model.property(id, "Text"))
        {
            g.window.set_title(text);
        }
        self.camera.follow(&self.model);
        self.audio.set_listener(self.camera.eye.to_array());
        self.audio.sync(&self.model);
        if self.play.canvas().is_none() {
            let size = g.window.inner_size();
            self.scene.resize(&g.device, [size.width, size.height]);
            self.scene.sprites = purna_hud::particle_sprites(
                &self.model,
                &purna_hud::EffectSource::Play(&self.play),
                self.camera,
            );
            self.scene
                .draw(&g.device, &g.queue, &self.model, self.camera, false, false)?;
            let mut enc = g.device.create_command_encoder(&Default::default());
            self.blit
                .copy(&g.device, &mut enc, self.scene.view(), target);
            g.queue.submit([enc.finish()]);
        }
        self.hud.frame(
            g,
            target,
            &mut self.play,
            &mut self.model,
            self.camera,
            &mut self.pointer,
            &self.scene,
        );
        if let Some(remaining) = &mut self.frames_left {
            *remaining = remaining.saturating_sub(1);
        }
        g.window.request_redraw();
        Ok(())
    }
}
#[test]
fn package_boundaries() -> Result<()> {
    let mut bytes = b"binaryscene".to_vec();
    bytes.extend(5u64.to_le_bytes());
    bytes.extend(MAGIC);
    assert_eq!(project(&bytes)?, Some("scene"));
    assert!(project(MAGIC).is_err());
    Ok(())
}

#[test]
fn package_carries_scene_and_modules() {
    let source = "// C++\n// shipped with the package, never compiled";
    let key = purna_script::module_key(source);
    let mut file = b"player executable".to_vec();
    file.extend(package(
        "scene text",
        &[(key, vec![0, 97, 115, 109]), (7, vec![1])],
    ));
    assert_eq!(project(&file).unwrap(), Some("scene text"));
    assert!(!purna_script::is_cpp_ready(source));
    load_modules(&file).unwrap();
    assert!(purna_script::is_cpp_ready(source));
    assert_eq!(
        purna_script::compile_cpp("Shipped", source).unwrap(),
        [0, 97, 115, 109]
    );
}

#[test]
fn portable_player_recovers_scene_and_rejects_invalid_sidecar() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("purna-portable-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let exe = dir.join("PurnaGame.exe");
    let file = exe.with_extension("purnapkg");
    fs::write(&file, package("mobile scene", &[]))?;
    assert_eq!(project(&player_data(&exe)?)?, Some("mobile scene"));
    fs::write(&file, b"bad data")?;
    assert!(player_data(&exe).is_err());
    fs::remove_file(file)?;
    fs::remove_dir(dir)?;
    Ok(())
}
