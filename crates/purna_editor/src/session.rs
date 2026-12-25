use super::*;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Clone, Copy)]
pub(super) enum Pending {
    Open,
    Example(usize),
    Template(usize),
    Starter(usize),
    Close,
}
#[derive(Default)]
pub(super) struct Session {
    pub dirty: bool,
    pub pending: Option<Pending>,
    pub exit: bool,
    error: String,
    pub file: String,
    pub assets: purna_runtime::audio::Assets,
    pub choose: Option<bool>,
    pub target: String,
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
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    if kit::button(ui, tr("Cancel"), None, kit::Kind::Outline).clicked() {
                        self.session.choose = None;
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
                            let old = std::mem::replace(
                                &mut self.session.file,
                                self.session.target.clone(),
                            );
                            let r = self.save();
                            if r.is_err() {
                                self.session.file = old;
                            }
                            r
                        } else {
                            self.request(Pending::Open)
                        };
                        self.session.choose = None;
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
        atomic(path, data.as_bytes())?;
        self.mark_saved();
        self.session.dirty = false;
        Ok(())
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
            Pending::Open | Pending::Example(_) | Pending::Template(_) | Pending::Starter(_) => {
                let mut assets: purna_runtime::audio::Assets = &[];
                let (model, path) = if let Pending::Starter(i) = op {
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
            Pending::Close => self.session.exit = true,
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
        let out = export_path(&source);
        self.panes.info(&format!("Exporting {}…", out.display()));
        self.exporting = Some(std::thread::spawn(move || {
            let mut command = std::process::Command::new(cli);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            let result = command
                .arg("build")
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
