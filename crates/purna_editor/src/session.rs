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
    Close,
}
#[derive(Default)]
pub(super) struct Session {
    pub dirty: bool,
    pub pending: Option<Pending>,
    pub exit: bool,
    error: String,
    pub file: String,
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
        atomic(
            Path::new(self.filename()),
            self.model.to_purna()?.as_bytes(),
        )?;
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
            Pending::Open | Pending::Example(_) | Pending::Template(_) => {
                let (model, path) = if let Pending::Template(i) = op {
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
                self.session.file = path;
                self.model = model;
                self.history = Default::default();
                self.panes = Default::default();
                self.panes.reset = true;
                self.query.clear();
                self.selection = None;
                self.session.dirty = !matches!(op, Pending::Open);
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
