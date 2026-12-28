use super::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy)]
pub(super) enum Pending {
    Open,
    Recover,
    Example(usize),
    Template(usize),
    Starter(usize),
    Close,
}
#[derive(Default)]
pub(super) struct Session {
    pub dirty: bool,
    pub(super) recovery: Option<Recovery>,
    pub pending: Option<Pending>,
    pub exit: bool,
    error: String,
    pub file: String,
    pub assets: purna_runtime::audio::Assets,
    pub choose: Option<bool>,
    pub target: String,
    /// Existing project that "Save As" has already warned about replacing.
    replace: String,
}
#[derive(Default)]
pub(super) struct Recovery {
    dir: PathBuf,
    current: Option<PathBuf>,
    saved_revision: Option<u64>,
    next: Option<std::time::Instant>,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Snapshot {
    file: String,
    starter: Option<usize>,
    scene: String,
}
impl Recovery {
    pub(super) fn new() -> Self {
        Self {
            dir: path().with_file_name("Recovery"),
            ..Default::default()
        }
    }
    fn clear(&mut self) {
        if let Some(file) = self.current.take() {
            let _ = fs::remove_file(file);
        }
        self.saved_revision = None;
        self.next = None;
    }
    fn write(
        &mut self,
        m: &DataModel,
        file: String,
        assets: purna_runtime::audio::Assets,
    ) -> Result<()> {
        if self.saved_revision == Some(m.revision()) {
            return Ok(());
        }
        fs::create_dir_all(&self.dir)?;
        let starter = if assets.is_empty() {
            None
        } else {
            (0..purna_core::templates::STARTERS.len())
                .find(|&i| purna_core::templates::starter(i).is_ok_and(|s| s.files == assets))
        };
        let bytes = serde_json::to_vec(&Snapshot {
            file,
            starter,
            scene: m.to_purna()?,
        })?;
        if let Some(path) = &self.current {
            atomic(path, &bytes)?;
        } else {
            let mut tmp = tempfile::Builder::new()
                .prefix("studio-")
                .suffix(".recovery")
                .tempfile_in(&self.dir)?;
            tmp.write_all(&bytes)?;
            tmp.as_file().sync_all()?;
            self.current = Some(tmp.into_temp_path().keep()?);
        }
        self.saved_revision = Some(m.revision());
        Ok(())
    }
}
impl Editor {
    pub(super) fn backup(&mut self, force: bool) {
        if self.play.is_some() || !self.session.dirty {
            return;
        }
        let file = self.filename().to_owned();
        let Some(state) = &mut self.session.recovery else {
            return;
        };
        let now = std::time::Instant::now();
        if !force && state.next.is_some_and(|n| now < n) {
            return;
        }
        state.next = Some(now + std::time::Duration::from_secs(30));
        if let Err(err) = state.write(&self.model, file, self.session.assets) {
            self.panes.error(format!("Recovery: {err}"));
        }
    }
    pub(super) fn recovery_menu(&mut self, ui: &mut Ui) {
        let Some(state) = &self.session.recovery else {
            return;
        };
        let mut files: Vec<_> = fs::read_dir(&state.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                e.path().extension().is_some_and(|s| s == "recovery")
                    && Some(&e.path()) != state.current.as_ref()
            })
            .map(|e| (e.metadata().and_then(|m| m.modified()).ok(), e.path()))
            .collect();
        files.sort_by_key(|e| std::cmp::Reverse(e.0));
        if files.is_empty() {
            ui.weak(tr("No recovery copies"));
        }
        for (stamp, path) in files {
            let age = stamp
                .and_then(|t| t.elapsed().ok())
                .map_or(0, |d| d.as_secs() / 60);
            let Some(snapshot) = fs::read(&path)
                .ok()
                .and_then(|data| serde_json::from_slice::<Snapshot>(&data).ok())
            else {
                continue;
            };
            if ui
                .button(format!("{} ({age} min)", snapshot.file))
                .clicked()
            {
                self.session.target = path.to_string_lossy().into_owned();
                let result = self.request(Pending::Recover);
                self.result(result);
                ui.close_menu();
                break;
            }
        }
    }
    fn clear_backup(&mut self) {
        if let Some(state) = &mut self.session.recovery {
            state.clear();
        }
    }
}
/// Copy the images and sounds `scene` names from the folder of `from` to the folder of `to`.
/// A different file of the same name is never replaced; nothing is copied in that case.
fn copy_assets(scene: &str, from: &Path, to: &Path) -> Result<()> {
    let folder = |p: &Path| {
        p.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_owned()
    };
    let (from, to) = (folder(from), folder(to));
    if from.canonicalize()? == to.canonicalize()? {
        return Ok(());
    }
    let mut missing = vec![];
    for entry in fs::read_dir(&from)? {
        let entry = entry?;
        let path = entry.path();
        let media = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["png", "jpg", "jpeg", "wav", "ogg", "csv"]
                .iter()
                .any(|k| e.eq_ignore_ascii_case(k))
        });
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !media
            || !scene.contains(name)
            || !entry.file_type()?.is_file()
            || (path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
                && !scene.contains(&format!(r#"\"{name}\""#))
                && !scene.contains(&format!("\"{name}\"")))
        {
            continue;
        }
        let out = to.join(name);
        if !out.exists() {
            missing.push((path.clone(), out));
        } else if fs::read(&out)? != fs::read(&path)? {
            return Err(format!("{name} already exists. Save in a separate folder.").into());
        }
    }
    for (source, out) in missing {
        fs::copy(source, out)?;
    }
    Ok(())
}
/// Portable projects retain embedded bytes. Publish editable copies beside the
/// project, without overwriting unrelated images or following a folder symlink.
fn publish_textures(m: &DataModel, dir: &Path) -> Result<()> {
    let folder = dir.join("Textures");
    let mut stack = vec![m.root()];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(m.children(id));
        let embedded = m.texture_image(id).into_iter();
        let materials = m.asset(id).into_iter().flat_map(|a| a.textures.iter());
        for image in embedded.chain(materials) {
            if !seen.insert(std::sync::Arc::as_ptr(image)) {
                continue;
            }
            fs::create_dir_all(&folder)?;
            if folder.symlink_metadata()?.file_type().is_symlink() {
                return Err("Textures must be a project directory".into());
            }
            let ext = if image.starts_with(b"RIFF") {
                "webp"
            } else if image.starts_with(&[255, 216]) {
                "jpg"
            } else {
                "png"
            };
            let source = ["TextureId", "Texture", "ColorMap"]
                .into_iter()
                .find_map(|key| match m.property(id, key) {
                    Some(Value::Text(s)) if !s.is_empty() => Path::new(s).file_stem()?.to_str(),
                    _ => None,
                });
            let stem = source
                .unwrap_or("material")
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
                .take(64)
                .collect::<String>();
            let stem = if stem.is_empty() { "image" } else { &stem };
            for n in 0..=10000 {
                let name = if n == 0 {
                    format!("{stem}.{ext}")
                } else {
                    format!("{stem}-{n}.{ext}")
                };
                let out = folder.join(name);
                if let Ok(meta) = out.symlink_metadata() {
                    if meta.is_file()
                        && meta.len() == image.len() as u64
                        && fs::read(&out)? == **image
                    {
                        break;
                    }
                    if n == 10000 {
                        return Err("Too many conflicting texture names".into());
                    }
                    continue;
                }
                let mut temp = tempfile::NamedTempFile::new_in(&folder)?;
                temp.write_all(image)?;
                temp.persist_noclobber(out)?;
                break;
            }
        }
    }
    Ok(())
}
fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub(super) fn install_panic_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let log = path().with_file_name("last-panic.txt");
        if let Some(dir) = log.parent() {
            if fs::create_dir_all(dir).is_ok() {
                let location = info
                    .location()
                    .map_or_else(|| "unknown".to_owned(), |l| l.to_string());
                let _ = fs::write(
                    log,
                    format!(
                        "Studio {}\n{}\n{}\n",
                        env!("CARGO_PKG_VERSION"),
                        location,
                        std::backtrace::Backtrace::force_capture()
                    ),
                );
            }
        }
        previous(info);
    }));
}
pub(super) fn path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Purna Engine Studio")
        .join("dock-v1.ron")
}
fn read_layout(file: &Path) -> Result<DockState<Panel>> {
    let dock: DockState<Panel> = ron::from_str(&fs::read_to_string(file)?)?;
    if dock.find_tab(&Panel::Scene).is_none() {
        return Err("Missing scene tab".into());
    }
    Ok(dock)
}
pub(super) fn restore() -> DockState<Panel> {
    read_layout(&path()).unwrap_or_else(|_| layout())
}
fn store(dock: &DockState<Panel>) -> Result<()> {
    let file = path();
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    atomic(&file, layout_text(dock)?.as_bytes())
}
fn layout_text(dock: &DockState<Panel>) -> Result<String> {
    let mut clean = dock.clone();
    while let Some(pos) = {
        let t = clean
            .iter_all_tabs()
            .find_map(|(_, t)| matches!(t, Panel::Script(_)).then_some(*t));
        t.and_then(|t| clean.find_tab(&t))
    } {
        clean.remove_tab(pos);
    }
    Ok(ron::to_string(&clean)?)
}
impl Drop for Studio {
    fn drop(&mut self) {
        if let Err(e) = store(&self.dock) {
            eprintln!("Dock: {e}")
        }
    }
}
/// Card-style frame shared by every modal dialog.
fn modal_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(22))
}
impl Editor {
    pub(super) fn filename(&self) -> &str {
        if self.session.file.is_empty() {
            FILE
        } else {
            &self.session.file
        }
    }
    pub(super) fn picker(&mut self, ctx: &egui::Context) {
        let Some(save) = self.session.choose else {
            return;
        };
        egui::Modal::new("picker".into())
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                ui.heading(if save {
                    tr("Save As")
                } else {
                    tr("Open project")
                });
                ui.set_width(420.);
                ui.add_space(4.);
                ui.add(
                    egui::TextEdit::singleline(&mut self.session.target)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(10, 7)),
                );
                let path = PathBuf::from(&self.session.target);
                let dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                egui::ScrollArea::vertical()
                    .max_height(240.)
                    .show(ui, |ui| {
                        if let Ok(entries) = fs::read_dir(dir) {
                            for item in entries.flatten() {
                                let path = item.path();
                                if path.extension().is_some_and(|e| e == "purna")
                                    && ui
                                        .selectable_label(false, item.file_name().to_string_lossy())
                                        .clicked()
                                {
                                    self.session.target = path.display().to_string();
                                }
                            }
                        }
                    });
                if save && !self.session.replace.is_empty() {
                    ui.colored_label(
                        theme::pal().red,
                        tr("That project already exists. Press Save again to replace it."),
                    );
                }
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if kit::button(ui, tr("Cancel"), None, kit::Kind::Outline).clicked() {
                        self.session.choose = None;
                        self.session.replace.clear();
                    }
                    if kit::button(
                        ui,
                        if save { tr("Save") } else { tr("Open") },
                        None,
                        kit::Kind::Primary,
                    )
                    .clicked()
                    {
                        if !self.session.target.ends_with(".purna") {
                            self.session.target.push_str(".purna");
                        }
                        let result = if save {
                            let target = self.session.target.clone();
                            self.save_as(&target).map(|saved| {
                                if saved {
                                    self.session.choose = None;
                                }
                            })
                        } else {
                            self.session.choose = None;
                            self.request(Pending::Open)
                        };
                        if result.is_err() {
                            self.session.choose = None;
                        }
                        self.result(result);
                    }
                });
            });
    }
    pub(super) fn save(&mut self) -> Result<()> {
        if self.play.is_some() {
            return Err("Stop Play before saving".into());
        }
        let data = self.model.to_purna()?;
        let path = Path::new(self.filename());
        let dir = path.parent().unwrap_or(Path::new("."));
        for &(name, bytes) in self.session.assets {
            let asset = dir.join(name);
            if asset.exists() {
                if asset.metadata()?.len() != bytes.len() as u64 || fs::read(&asset)? != bytes {
                    return Err(format!("{name} already exists. Save in a separate folder.").into());
                }
                continue;
            }
            let mut tmp = tempfile::NamedTempFile::new_in(if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            })?;
            tmp.write_all(bytes)?;
            tmp.persist_noclobber(asset)?;
        }
        publish_textures(&self.model, dir)?;
        atomic(path, data.as_bytes())?;
        // Once a canvas starter is saved, its files belong to the project.
        // Subsequent edits to the map or sheet must win over the template.
        if self
            .session
            .assets
            .iter()
            .any(|(name, _)| name.ends_with(".csv"))
        {
            self.session.assets = &[];
        }
        self.clear_backup();
        self.mark_saved();
        self.session.dirty = false;
        Ok(())
    }
    /// Save under a new name. Returns `false`, leaving every file untouched, the first time the
    /// name belongs to another file; asking again replaces it. Images and sounds the project
    /// uses follow it to another folder.
    pub(super) fn save_as(&mut self, target: &str) -> Result<bool> {
        let (from, to) = (PathBuf::from(self.filename()), PathBuf::from(target));
        let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if to.exists() && !same(&from, &to) && self.session.replace != target {
            self.session.replace = target.into();
            return Ok(false);
        }
        self.session.replace.clear();
        if self.play.is_some() {
            return Err("Stop Play before saving".into());
        }
        if from.is_file() {
            copy_assets(&self.model.to_purna()?, &from, &to)?;
        }
        let old = std::mem::replace(&mut self.session.file, target.into());
        let result = self.save();
        if result.is_err() {
            self.session.file = old;
        }
        result.map(|()| true)
    }
    pub(super) fn request(&mut self, op: Pending) -> Result<()> {
        self.control("Stop")?;
        if self.session.dirty {
            self.session.pending = Some(op);
            Ok(())
        } else {
            self.perform(op)
        }
    }
    fn perform(&mut self, op: Pending) -> Result<()> {
        match op {
            Pending::Open
            | Pending::Recover
            | Pending::Example(_)
            | Pending::Template(_)
            | Pending::Starter(_) => {
                let mut assets: purna_runtime::audio::Assets = &[];
                let (mut model, path) = if let Pending::Recover = op {
                    let backup: Snapshot =
                        serde_json::from_slice(&fs::read(&self.session.target)?)?;
                    if let Some(i) = backup.starter {
                        assets = purna_core::templates::starter(i)?.files;
                    }
                    let copy = Path::new(&backup.file).with_extension("recovered.purna");
                    (
                        DataModel::from_purna(&backup.scene)?,
                        copy.to_string_lossy().into_owned(),
                    )
                } else if let Pending::Starter(i) = op {
                    let starter = purna_core::templates::starter(i)?;
                    assets = starter.files;
                    (
                        starter.model,
                        format!("{}.purna", purna_core::templates::STARTERS[i]),
                    )
                } else if let Pending::Template(i) = op {
                    let (name, t) = purna_core::templates::ALL[i];
                    (t.instantiate()?, format!("{name}.purna"))
                } else if let Pending::Example(i) = op {
                    (
                        purna_core::games::example(i)?,
                        format!("{}.purna", purna_core::games::NAMES[i]),
                    )
                } else {
                    let path = if self.session.target.is_empty() {
                        FILE.to_string()
                    } else {
                        self.session.target.clone()
                    };
                    (DataModel::from_purna(&fs::read_to_string(&path)?)?, path)
                };
                if matches!(op, Pending::Template(_) | Pending::Starter(_)) {
                    model.set_property(
                        model.service(C::Workspace),
                        "PhysicsHz",
                        Value::Number(60.),
                    )?;
                }
                self.clear_backup();
                self.session.assets = assets;
                self.session.file = if matches!(op, Pending::Open) || !Path::new(&path).exists() {
                    path
                } else {
                    (2u64..)
                        .map(|i| format!("{}-{i}.purna", path.trim_end_matches(".purna")))
                        .find(|name| !Path::new(name).exists())
                        .unwrap()
                };
                self.model = model;
                self.history = Default::default();
                self.panes = Default::default();
                self.panes.reset = true;
                self.query.clear();
                self.selection = None;
                self.session.dirty = false;
                if !matches!(op, Pending::Open) {
                    self.new_unsaved_project();
                }
            }
            Pending::Close => {
                self.clear_backup();
                self.session.exit = true;
            }
        }
        Ok(())
    }
    pub(super) fn confirm(&mut self, ctx: &egui::Context) {
        let Some(op) = self.session.pending else {
            return;
        };
        egui::Modal::new("changes".into())
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                ui.heading(if tr("Save") == "Save" {
                    format!("Save changes to {}?", self.filename())
                } else {
                    format!("{} kaydedilsin mi?", self.filename())
                });
                ui.label(tr("Unsaved changes will be lost."));
                if !self.session.error.is_empty() {
                    ui.colored_label(theme::pal().red, &self.session.error);
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    let save = kit::button(ui, tr("Save"), None, kit::Kind::Primary).clicked();
                    let discard =
                        kit::button(ui, tr("Discard"), None, kit::Kind::Outline).clicked();
                    if kit::button(ui, tr("Cancel"), None, kit::Kind::Ghost).clicked()
                        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        self.session.pending = None;
                        self.session.error.clear();
                        return;
                    }
                    if save || discard {
                        let result =
                            if save { self.save() } else { Ok(()) }.and_then(|()| self.perform(op));
                        match result {
                            Ok(()) => {
                                self.session.pending = None;
                                self.session.error.clear();
                            }
                            Err(e) => self.session.error = e.to_string(),
                        }
                    }
                });
            });
    }
}
fn bundle_folder(source: &Path) -> Result<tempfile::TempDir> {
    let prefix = format!(
        "{}-build-",
        source.file_stem().unwrap_or_default().to_string_lossy()
    );
    Ok(tempfile::Builder::new()
        .prefix(&prefix)
        .tempdir_in(source.parent().ok_or("Missing project folder")?)?)
}
fn stage_media(source: &Path, out: &Path) -> Result<()> {
    let text = fs::read_to_string(source)?;
    let root = source.parent().ok_or("Missing project folder")?;
    let dest = out.parent().ok_or("Missing destination folder")?;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        let media = path.extension().and_then(|s| s.to_str()).is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "wav" | "ogg" | "csv"
            )
        });
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !media {
            continue;
        }
        // Only complete file names in project values and escaped C++ string literals.
        if text.contains(&format!("\"{name}\"")) || text.contains(&format!(r#"\"{name}\""#)) {
            fs::copy(&path, dest.join(name))?;
        }
    }
    Ok(())
}
fn export_path(source: &Path) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1u64.. {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("-{n}")
        };
        let out = source.with_file_name(format!("{stem}{suffix}{}", std::env::consts::EXE_SUFFIX));
        if !out.exists() {
            return out;
        }
    }
    unreachable!()
}
impl Editor {
    pub(super) fn export_game(&mut self) -> Result<()> {
        self.build_game(false)
    }
    pub(super) fn build_game(&mut self, bundle: bool) -> Result<()> {
        self.build_target(bundle, None)
    }
    pub(super) fn build_target(
        &mut self,
        bundle: bool,
        target: Option<&'static str>,
    ) -> Result<()> {
        if self.play.is_some() || self.compiling.is_some() {
            return Err("Stop Play before exporting".into());
        }
        if self.exporting.is_some() {
            return Err("Export already running".into());
        }
        if self.session.dirty || !Path::new(self.filename()).is_file() {
            return Err("Save your project first with File > Save As".into());
        }
        let cli = std::env::current_exe()?
            .with_file_name(format!("purna{}", std::env::consts::EXE_SUFFIX));
        if !cli.is_file() {
            return Err(
                "Install purna beside the editor or run cargo build -p purna for the same profile"
                    .into(),
            );
        }
        let source = Path::new(self.filename()).canonicalize()?;
        let player = target.map(|name| cli.with_file_name("players").join(name));
        if let Some(path) = &player {
            if !path.is_file() {
                return Err(format!("Missing {}. Install the Desktop players artifact in the editor's players folder.",path.display()).into());
            }
        }
        let folder = if bundle || player.is_some() {
            Some(bundle_folder(&source)?)
        } else {
            None
        };
        let out = if let (Some(f), Some(player)) = (&folder, &player) {
            let dst = f.path().join(if player.extension().is_some() {
                "PurnaGame.exe"
            } else {
                "PurnaGame"
            });
            std::fs::copy(player, &dst)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755))?;
            }
            f.path().join("PurnaGame.purnapkg")
        } else if let Some(f) = &folder {
            export_path(
                &f.path()
                    .join(source.file_name().ok_or("Missing file name")?),
            )
        } else {
            export_path(&source)
        };
        self.panes.info(&format!("Exporting {}…", out.display()));
        self.exporting = Some(std::thread::spawn(move || {
            if folder.is_some() {
                stage_media(&source, &out).map_err(|e| e.to_string())?;
            }
            let mut command = std::process::Command::new(cli);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            let result = command
                .arg(if player.is_some() { "pack" } else { "build" })
                .arg(source)
                .arg(&out)
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Err(format!(
                    "Export failed ({}): {}",
                    result.status,
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
            if let Some(dir) = folder {
                let path = dir.keep();
                let hint = if matches!(target, Some("purna-linux" | "purna-macos")) {
                    " · chmod +x PurnaGame && ./PurnaGame"
                } else {
                    ""
                };
                return Ok(format!("Exported game folder {}{hint}", path.display()));
            }
            Ok(format!(
                "Exported {}. Keep images and sounds beside the game.",
                out.display()
            ))
        }));
        Ok(())
    }
    pub(super) fn poll_export(&mut self, ctx: &egui::Context) {
        if let Some(worker) = &self.exporting {
            if !worker.is_finished() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            if let Some(worker) = self.exporting.take() {
                match worker.join() {
                    Ok(Ok(msg)) => self.panes.info(&msg),
                    Ok(Err(e)) => self.panes.error(e),
                    Err(_) => self.panes.error("Export worker stopped".into()),
                }
            }
        }
    }
}

#[test]
fn export_never_replaces_a_previous_build() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("My Game.purna");
    let first = export_path(&source);
    assert_eq!(first.parent(), Some(dir.path()));
    fs::write(&first, "old").unwrap();
    assert_ne!(first, export_path(&source));
}

#[test]
fn coin_run_save_keeps_the_three_sounds_and_refuses_conflicts() -> Result<()> {
    let mut e = Editor::default();
    e.request(Pending::Starter(2))?;
    let dir = tempfile::tempdir()?;
    e.session.file = dir.path().join("Coin.purna").display().to_string();
    e.save()?;
    for (name, data) in purna_core::templates::starter(2)?.files {
        assert_eq!(fs::read(dir.path().join(name))?, *data);
    }
    fs::write(dir.path().join("coin.wav"), b"custom")?;
    assert!(e.save().is_err());
    assert_eq!(fs::read(dir.path().join("coin.wav"))?, b"custom");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_layout_replaces_previous_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("dock.ron");
        atomic(&file, b"invalid")?;
        assert!(read_layout(&file).is_err());
        let mut dock = layout();
        dock.remove_tab(dock.find_tab(&Panel::Output).ok_or("output")?);
        atomic(&file, ron::to_string(&dock)?.as_bytes())?;
        assert!(read_layout(&file)?.find_tab(&Panel::Output).is_none());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }
    #[test]
    fn dirty_scene_defers_open_and_exit() -> Result<()> {
        let mut e = Editor::default();
        e.insert(C::Part)?;
        e.request(Pending::Open)?;
        assert!(matches!(e.session.pending, Some(Pending::Open)));
        e.request(Pending::Close)?;
        assert!(matches!(e.session.pending, Some(Pending::Close)));
        assert!(!e.session.exit);
        Ok(())
    }
    #[test]
    fn persisted_layout_omits_transient_documents() -> Result<()> {
        let mut e = Editor::default();
        let mut dock = layout();
        e.open_starter("Avatar");
        e.sync_tabs(&mut dock);
        let restored: DockState<Panel> = ron::from_str(&layout_text(&dock)?)?;
        assert_eq!(restored.iter_all_tabs().count(), 4);
        assert!(restored.find_tab(&Panel::Scene).is_some());
        assert_eq!(dock.iter_all_tabs().count(), 5);
        Ok(())
    }
}

#[test]
fn recovery_opens_a_separate_unsaved_copy() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let original = folder.path().join("test.purna");
    let mut editor = Editor::default();
    editor.session.file = original.to_string_lossy().into_owned();
    editor.session.recovery = Some(Recovery {
        dir: folder.path().into(),
        ..Default::default()
    });
    editor.save()?;
    let old = fs::read(&original)?;
    editor.insert(C::Part)?;
    editor.backup(true);
    let backup = editor
        .session
        .recovery
        .as_ref()
        .unwrap()
        .current
        .clone()
        .unwrap();
    let mut restored = Editor::default();
    restored.session.target = backup.to_string_lossy().into_owned();
    restored.request(Pending::Recover)?;
    assert!(restored.session.dirty);
    assert_eq!(restored.model.to_purna()?, editor.model.to_purna()?);
    assert_ne!(restored.filename(), editor.filename());
    restored.save()?;
    assert_eq!(fs::read(original)?, old);
    editor.save()?;
    assert!(!backup.exists());
    Ok(())
}

#[test]
fn save_as_warns_before_replacing_and_brings_assets_along() -> Result<()> {
    let (first, second) = (tempfile::tempdir()?, tempfile::tempdir()?);
    let original = first.path().join("game.purna");
    let mut editor = Editor::default();
    editor.session.file = original.to_string_lossy().into_owned();
    editor.insert(C::Part)?;
    let part = editor.selection.ok_or("part missing")?;
    editor.model.set_name(part, "crate.png")?;
    fs::write(first.path().join("crate.png"), b"image")?;
    fs::write(first.path().join("unrelated.png"), b"other")?;
    editor.save()?;
    let taken = second.path().join("other.purna");
    fs::write(&taken, b"someone else")?;
    let target = taken.to_string_lossy().into_owned();
    assert!(!editor.save_as(&target)?);
    assert_eq!(fs::read(&taken)?, b"someone else");
    assert_eq!(editor.filename(), original.to_string_lossy());
    assert!(editor.save_as(&target)?);
    assert_eq!(editor.filename(), target);
    assert_eq!(fs::read(second.path().join("crate.png"))?, b"image");
    assert!(!second.path().join("unrelated.png").exists());
    let reopened = DataModel::from_purna(&fs::read_to_string(&taken)?)?;
    assert_eq!(reopened.to_purna()?, editor.model.to_purna()?);
    Ok(())
}

#[test]
fn bundle_includes_only_referenced_local_media() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Game.purna");
    fs::write(&source, r#""coin.wav" "texture.PNG" "not-private.wav""#)?;
    fs::write(dir.path().join("coin.wav"), [1, 2, 3])?;
    fs::write(dir.path().join("texture.PNG"), [2])?;
    fs::write(dir.path().join("private.wav"), [3])?;
    let folder = bundle_folder(&source)?;
    let out = export_path(&folder.path().join("Game.purna"));
    stage_media(&source, &out)?;
    assert_eq!(fs::read(folder.path().join("coin.wav"))?, [1, 2, 3]);
    assert!(folder.path().join("texture.PNG").exists());
    assert!(!folder.path().join("private.wav").exists());
    Ok(())
}

#[test]
fn texture_folder_preserves_conflicting_files_and_reuses_identical_images() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut m = DataModel::new();
    let id = m.create(C::Part, m.service(C::Workspace))?;
    m.set_property(id, "TextureId", Value::Text("tile.png".into()))?;
    m.set_texture_image(id, vec![1, 2, 3].into())?;
    let folder = dir.path().join("Textures");
    fs::create_dir(&folder)?;
    fs::write(folder.join("tile.png"), [4])?;
    publish_textures(&m, dir.path())?;
    publish_textures(&m, dir.path())?;
    assert_eq!(fs::read(folder.join("tile.png"))?, [4]);
    assert_eq!(fs::read(folder.join("tile-1.png"))?, [1, 2, 3]);
    assert_eq!(fs::read_dir(folder)?.count(), 2);
    Ok(())
}

#[test]
fn canvas_bundle_copies_only_named_maps() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("Game.purna");
    fs::write(&source, r#"drawTilemap(\"level.csv\",\"sheet.png\",8)"#)?;
    for file in ["level.csv", "sheet.png", "private.csv"] {
        fs::write(dir.path().join(file), b"1,0")?;
    }
    let out = tempfile::tempdir()?;
    stage_media(&source, &out.path().join("Game.exe"))?;
    assert!(out.path().join("level.csv").exists());
    assert!(out.path().join("sheet.png").exists());
    assert!(!out.path().join("private.csv").exists());
    Ok(())
}
