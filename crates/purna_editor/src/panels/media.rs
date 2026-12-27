//! Assign project-embedded artwork without replacing the selected object.
use super::*;
use std::path::{Path, PathBuf};
pub(super) fn texture_key(m: &DataModel, id: InstanceId) -> Option<&'static str> {
    match m.class(id)? {
        C::Texture | C::Decal => Some("Texture"),
        C::SurfaceAppearance => Some("ColorMap"),
        _ if m.property(id, "TextureId").is_some() => Some("TextureId"),
        _ => None,
    }
}
#[cfg(windows)]
fn choose_native(model: bool, dir: &Path) -> std::io::Result<Option<PathBuf>> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::{
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::Controls::Dialogs::*,
    };
    let directory: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let filter: Vec<u16> = if model {
        "3D (*.glb, *.gltf, *.obj)\0*.glb;*.gltf;*.obj\0\0"
    } else {
        "PNG, JPEG, WebP\0*.png;*.jpg;*.jpeg;*.webp\0\0"
    }
    .encode_utf16()
    .collect();
    let mut path = vec![0u16; 32768];
    // SAFETY: the UTF-16 buffers live through the synchronous Windows call.
    unsafe {
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            // An owner on the render thread would disable the editor during shell enumeration.
            lpstrInitialDir: directory.as_ptr(),
            lpstrFilter: filter.as_ptr(),
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as u32,
            nFilterIndex: 1,
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        let status = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        if status < 0 {
            return Err(std::io::Error::other(format!("COM {status:#x}")));
        }
        let opened = GetOpenFileNameW(&mut dialog);
        let code = if opened == 0 {
            CommDlgExtendedError()
        } else {
            0
        };
        CoUninitialize();
        if opened == 0 {
            return if code == 0 {
                Ok(None)
            } else {
                Err(std::io::Error::other(format!("File dialog error {code}")))
            };
        }
    }
    let len = path.iter().position(|&v| v == 0).unwrap_or(path.len());
    Ok(Some(std::ffi::OsString::from_wide(&path[..len]).into()))
}
fn is_model(p: &Path) -> bool {
    p.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "obj" | "glb" | "gltf"))
}
enum Loaded {
    Model(PathBuf, Box<purna_render::import::Geometry>),
    Image(String, Vec<u8>),
}
type Outcome = std::result::Result<Option<Loaded>, String>;
pub(super) struct Job {
    target: Option<InstanceId>,
    selection: Option<InstanceId>,
    extra: Vec<InstanceId>,
    result: std::sync::mpsc::Receiver<Outcome>,
}
fn decode_image(path: &Path) -> Result<(String, Vec<u8>)> {
    let bytes = std::fs::read(path)?;
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()?
        .into_dimensions()?;
    if u64::from(w) * u64::from(h) > 16_777_216 {
        return Err("Image exceeds 16 megapixels".into());
    }
    image::load_from_memory(&bytes)?;
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid file name")?;
    Ok((name.to_owned(), bytes))
}
pub(super) struct Browser {
    id: InstanceId,
    model: bool,
    path: String,
    root: PathBuf,
    entries: Vec<(bool, PathBuf)>,
    error: String,
}
impl Browser {
    fn navigate(&mut self, dir: &Path) {
        match std::fs::read_dir(dir) {
            Err(e) => self.error = e.to_string(),
            Ok(files) => {
                self.entries = files
                    .flatten()
                    .filter_map(|f| {
                        let p = f.path();
                        let folder = f.file_type().ok()?.is_dir();
                        let image = p.extension().and_then(|s| s.to_str()).is_some_and(|s| {
                            matches!(
                                s.to_ascii_lowercase().as_str(),
                                "png" | "jpg" | "jpeg" | "webp"
                            )
                        });
                        (folder || if self.model { is_model(&p) } else { image })
                            .then_some((!folder, p))
                    })
                    .collect();
                self.entries.sort();
                self.root = dir.to_owned();
                self.path = dir.display().to_string();
                self.error.clear();
            }
        }
    }
}
impl Editor {
    #[cfg(windows)]
    fn browse(&mut self, id: InstanceId, model: bool) {
        let root = Path::new(self.filename())
            .parent()
            .unwrap_or(Path::new("."))
            .to_owned();
        self.begin_media(Some(id), model, move || choose_native(model, &root));
    }
    #[cfg(not(windows))]
    fn browse(&mut self, id: InstanceId, model: bool) {
        let mut picker = Browser {
            id,
            model,
            path: String::new(),
            root: PathBuf::new(),
            entries: Vec::new(),
            error: String::new(),
        };
        let dir = Path::new(self.filename())
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        picker.navigate(&dir.canonicalize().unwrap_or_else(|_| dir.to_owned()));
        self.panes.media = Some(picker);
    }
    fn set_image(
        &mut self,
        id: InstanceId,
        name: &str,
        bytes: Option<std::sync::Arc<Vec<u8>>>,
    ) -> Result<()> {
        if self.play.is_some() || self.compiling.is_some() {
            return Err("Stop Play first".into());
        }
        let mut m = self.model.clone();
        for &item in std::iter::once(&id).chain(&self.history.extra) {
            if m.locked(item) {
                return Err("Selection contains a locked object".into());
            }
            let key = texture_key(&m, item)
                .ok_or("Select a Part, MeshPart, Texture, Decal or SurfaceAppearance")?;
            m.set_property(item, key, Value::Text(name.into()))?;
            if let Some(data) = &bytes {
                m.set_texture_image(item, data.clone())?;
            }
        }
        self.model = m;
        self.panes.texture_input = None;
        self.session.dirty = true;
        Ok(())
    }
    pub(super) fn assign_image(&mut self, path: &Path, id: InstanceId) -> Result<()> {
        let (name, bytes) = decode_image(path)?;
        self.set_image(id, &name, Some(bytes.into()))
    }
    pub(super) fn queue_asset(&mut self, path: PathBuf, target: Option<InstanceId>, model: bool) {
        self.begin_media(target, model, move || Ok(Some(path)));
    }

    fn begin_media(
        &mut self,
        target: Option<InstanceId>,
        model: bool,
        choose: impl FnOnce() -> std::io::Result<Option<PathBuf>> + Send + 'static,
    ) {
        if self.panes.media_job.is_some() {
            return;
        }
        let (tx, result) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("studio-media".into())
            .spawn(move || {
                let load = || -> Outcome {
                    let Some(path) = choose().map_err(|e| e.to_string())? else {
                        return Ok(None);
                    };
                    let item = if model {
                        let mesh = purna_render::import::load(&path)?;
                        Loaded::Model(path, Box::new(mesh))
                    } else {
                        let (name, bytes) = decode_image(&path).map_err(|e| e.to_string())?;
                        Loaded::Image(name, bytes)
                    };
                    Ok(Some(item))
                };
                let _ = tx.send(load());
            });
        if let Err(e) = worker {
            self.panes.error(e.to_string());
            return;
        }
        self.panes.media_job = Some(Job {
            target,
            selection: self.selection,
            extra: self.history.extra.clone(),
            result,
        });
    }
    fn poll_media(&mut self, ctx: &egui::Context) {
        let Some(job) = self.panes.media_job.take() else {
            return;
        };
        if job.selection != self.selection
            || job.extra != self.history.extra
            || self.play.is_some()
            || self.compiling.is_some()
        {
            return;
        }
        let result = match job.result.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.panes.media_job = Some(job);
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                return;
            }
            Err(_) => Err("Media worker stopped".into()),
            Ok(Err(e)) => Err(e.into()),
            Ok(Ok(None)) => return,
            Ok(Ok(Some(Loaded::Model(path, mesh)))) => {
                self.apply_model(&path, job.target, *mesh).map(|_| ())
            }
            Ok(Ok(Some(Loaded::Image(name, bytes)))) => match job.target {
                Some(id) => self.set_image(id, &name, Some(bytes.into())),
                None => Err("Select an object before dropping a texture".into()),
            },
        };
        self.result(result);
    }
    pub(super) fn import_texture_path(&mut self, id: InstanceId, text: &str) -> Result<()> {
        let path = Path::new(text.trim().trim_matches('"').trim());
        let root = Path::new(self.filename())
            .parent()
            .unwrap_or(Path::new("."));
        let file = root.join(path);
        if !file.is_file() {
            return Err(format!("{} · {}", tr("Image not found"), file.display()).into());
        }
        self.assign_image(&file, id)
    }
    pub(super) fn media_controls(&mut self, ui: &mut Ui, id: InstanceId, class: C, multiple: bool) {
        if class == C::Water
            || texture_key(&self.model, id).is_none()
            || self
                .history
                .extra
                .iter()
                .any(|&i| texture_key(&self.model, i).is_none())
        {
            return;
        }
        if self.panes.media_job.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(tr("Waiting for file"));
                if ui.button(tr("Cancel")).clicked() {
                    self.panes.media_job = None;
                }
            });
            return;
        }
        ui.add_enabled_ui(!self.model.locked(id), |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                if class == C::MeshPart && !multiple {
                    let label = self.model.geometry(id).map_or_else(
                        || tr("Assign model").to_owned(),
                        |g| format!("{} · {} △", tr("Replace model"), g.len() / 3),
                    );
                    if ui.button(label).clicked() {
                        self.browse(id, true);
                    }
                    ui.collapsing(tr("Paste model path"), |ui| {
                        let (owner, path) =
                            self.panes.model_path.get_or_insert((id, String::new()));
                        if *owner != id {
                            *owner = id;
                            path.clear();
                        }
                        ui.add(
                            egui::TextEdit::singleline(path)
                                .desired_width(ui.available_width())
                                .hint_text("GLB / glTF / OBJ"),
                        );
                        let file = PathBuf::from(path.trim().trim_matches('"'));
                        if ui
                            .add_enabled(is_model(&file), egui::Button::new(tr("Open")))
                            .clicked()
                        {
                            self.begin_media(Some(id), true, move || Ok(Some(file)));
                        }
                    });
                    if let Ok(attrs) = self.model.attributes(id) {
                        if let Some(Value::Text(name)) = attrs.get("StudioMeshFile") {
                            ui.weak(name);
                        }
                    }
                    ui.checkbox(&mut self.panes.fit_model, tr("Use model dimensions"));
                }
                let key = texture_key(&self.model, id).unwrap();
                let current = match self.model.property(id, key) {
                    Some(Value::Text(s)) => s.clone(),
                    _ => String::new(),
                };
                if let Some(asset) = self.model.asset(id).filter(|a| !a.textures.is_empty()) {
                    ui.weak(format!(
                        "{} · {}",
                        tr("Model textures"),
                        asset.textures.len()
                    ));
                }
                ui.strong(format!("{} · PNG / JPG / WebP", tr("Texture")));
                if ui
                    .add_sized(
                        [ui.available_width(), 27.],
                        egui::Button::new(tr("Apply texture")),
                    )
                    .clicked()
                {
                    self.browse(id, false);
                }
                let (_, mut draft, mut error) = self
                    .panes
                    .texture_input
                    .take()
                    .filter(|t| t.0 == id)
                    .unwrap_or((id, String::new(), String::new()));
                let response = ui.add(
                    TextEdit::singleline(&mut draft)
                        .hint_text(tr("Paste file path"))
                        .desired_width(f32::INFINITY),
                );
                let mut apply =
                    response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal_wrapped(|ui| {
                    apply |= ui
                        .add_enabled(
                            !draft.is_empty() || !current.is_empty(),
                            egui::Button::new(tr("Embed image")),
                        )
                        .clicked();
                    if ui.small_button(tr("Clear texture")).clicked() {
                        let r = self.set_image(id, "", None);
                        self.result(r);
                        draft.clear();
                        error.clear();
                    }
                });
                if apply {
                    match self
                        .import_texture_path(id, if draft.is_empty() { &current } else { &draft })
                    {
                        Ok(()) => {
                            draft.clear();
                            error.clear();
                        }
                        Err(e) => error = e.to_string(),
                    }
                }
                if !error.is_empty() {
                    ui.colored_label(theme::pal().red, &error);
                }
                self.panes.texture_input = Some((id, draft, error));
                if let Some(Value::Text(name)) = self.model.property(id, key) {
                    if !name.is_empty() {
                        let state = if self.model.texture_image(id).is_some() {
                            "Embedded"
                        } else {
                            "External file"
                        };
                        ui.label(format!("{} · {name}", tr(state)));
                    }
                }
            });
        });
    }
    pub(crate) fn media_dialog(&mut self, ctx: &egui::Context) {
        self.poll_media(ctx);
        if self.play.is_some() || self.compiling.is_some() {
            self.panes.media = None;
            return;
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(path) = dropped {
            let id = self.selection;
            let model = is_model(&path);
            let target = if model {
                id.filter(|&i| {
                    self.model.class(i) == Some(C::MeshPart) && self.history.extra.is_empty()
                })
            } else {
                id
            };
            if self.panes.media_job.is_none() {
                self.begin_media(target, model, move || Ok(Some(path)));
                ctx.request_repaint();
            }
            self.panes.media = None;
            return;
        }
        let Some(mut picker) = self.panes.media.take() else {
            return;
        };
        if self.selection != Some(picker.id) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return;
        }
        let mut chosen = None;
        let mut close = false;
        egui::Modal::new("choose-media".into()).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 50.).clamp(200., 510.));
            ui.heading(tr(if picker.model {
                "Assign model"
            } else {
                "Apply texture"
            }));
            ui.horizontal_wrapped(|ui| {
                if let Some(parent) = picker.root.parent() {
                    if ui.button("↑").clicked() {
                        chosen = Some(parent.to_owned());
                    }
                }
                if ui.button(tr("Project files")).clicked() {
                    chosen = Some(
                        Path::new(self.filename())
                            .parent()
                            .filter(|p| !p.as_os_str().is_empty())
                            .unwrap_or(Path::new("."))
                            .to_owned(),
                    );
                }
                if let Some(home) =
                    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
                {
                    let home = PathBuf::from(home);
                    for name in ["Desktop", "Downloads", "Pictures"] {
                        if ui.button(name).clicked() {
                            chosen = Some(home.join(name));
                        }
                    }
                }
            });
            let response =
                ui.add(TextEdit::singleline(&mut picker.path).desired_width(f32::INFINITY));
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                chosen = Some(PathBuf::from(picker.path.trim().trim_matches('"')));
            }
            ScrollArea::vertical()
                .id_salt(&picker.root)
                .max_height(ctx.screen_rect().height() * 0.48)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (file, path) in &picker.entries {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if ui
                            .selectable_label(
                                false,
                                format!("{}  {name}", if *file { "  " } else { "▸" }),
                            )
                            .clicked()
                        {
                            chosen = Some(path.clone());
                        }
                    }
                });
            if !picker.error.is_empty() {
                ui.colored_label(theme::pal().red, &picker.error);
            }
            ui.horizontal(|ui| {
                if ui.button(tr("Open")).clicked() {
                    chosen = Some(PathBuf::from(picker.path.trim().trim_matches('"')));
                }
                close = ui.button(tr("Cancel")).clicked();
            });
        });
        if let Some(path) = chosen {
            if path.is_dir() {
                picker.navigate(&path.canonicalize().unwrap_or(path));
            } else {
                let result = if picker.model {
                    self.load_model_into(&path, Some(picker.id)).map(|_| ())
                } else {
                    self.assign_image(&path, picker.id)
                };
                match result {
                    Ok(()) => return,
                    Err(e) => picker.error = e.to_string(),
                }
            }
        }
        if !close {
            self.panes.media = Some(picker);
        }
    }
}
#[test]
fn model_assignment_keeps_identity_children_and_transform() -> Result<()> {
    let mut e = Editor::default();
    let id = e.model.create(C::MeshPart, e.model.service(C::Workspace))?;
    let child = e.model.create(C::Script, id)?;
    e.model
        .set_property(id, "Position", Value::Vector3([4.; 3]))?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("panel.obj");
    std::fs::write(&path, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")?;
    e.model.begin_edit();
    assert_eq!(e.load_model_into(&path, Some(id))?, id);
    assert_eq!(e.model.parent(child), Some(id));
    assert_eq!(
        e.model.property(id, "Position"),
        Some(&Value::Vector3([4.; 3]))
    );
    assert_eq!(e.model.geometry(id).unwrap().len(), 3);
    e.model.end_edit().apply(&mut e.model);
    assert!(e.model.geometry(id).is_none());
    Ok(())
}

#[test]
fn pasted_texture_path_embeds_and_survives_missing_source() -> Result<()> {
    let mut e = Editor::default();
    let id = e.model.create(C::Part, e.model.service(C::Workspace))?;
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("green tile.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0u8, 255, 0, 255])).save(&file)?;
    e.import_texture_path(id, &format!(r#""{}""#, file.display()))?;
    drop(dir);
    assert!(e.import_texture_path(id, "not-a-texture.png").is_err());
    let m = DataModel::from_purna(&e.model.to_purna()?)?;
    let part = m
        .children(m.service(C::Workspace))
        .iter()
        .copied()
        .find(|&i| m.texture_image(i).is_some())
        .unwrap();
    assert_eq!(
        m.property(part, "TextureId"),
        Some(&Value::Text("green tile.png".into()))
    );
    Ok(())
}

#[test]
fn delayed_picker_does_not_block_frames_or_change_another_selection() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let first = e.model.create(C::MeshPart, ws)?;
    let second = e.model.create(C::MeshPart, ws)?;
    e.select(Some(first), false);
    let (send, receive) = std::sync::mpsc::channel();
    e.begin_media(Some(first), true, move || {
        Ok(receive.recv().unwrap_or(None))
    });
    let ctx = egui::Context::default();
    e.poll_media(&ctx);
    assert!(e.panes.media_job.is_some());
    e.select(Some(second), false);
    e.poll_media(&ctx);
    assert!(e.panes.media_job.is_none());
    send.send(None).unwrap();
    assert!(e.model.geometry(first).is_none() && e.model.geometry(second).is_none());
    Ok(())
}
#[test]
fn background_model_is_applied_only_when_polled() -> Result<()> {
    let mut e = Editor::default();
    let id = e.model.create(C::MeshPart, e.model.service(C::Workspace))?;
    e.select(Some(id), false);
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("triangle.obj");
    std::fs::write(&file, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n")?;
    e.begin_media(Some(id), true, move || Ok(Some(file)));
    assert!(e.model.geometry(id).is_none());
    let ctx = egui::Context::default();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while e.panes.media_job.is_some() && std::time::Instant::now() < until {
        e.poll_media(&ctx);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(e.model.geometry(id).unwrap().len(), 3);
    Ok(())
}
