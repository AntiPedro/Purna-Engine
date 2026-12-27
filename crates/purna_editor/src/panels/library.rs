//! Project files and reusable copies stored in ServerStorage.
use super::*;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Library {
    root: PathBuf,
    names: Vec<String>,
    filter: String,
    kind: usize,
    pending: Option<std::sync::mpsc::Receiver<std::io::Result<Vec<String>>>>,
    query: String,
    hit_revision: Option<u64>,
    hits: Vec<(InstanceId, usize, String)>,
}

fn kind_of(name: &str) -> usize {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "glb" | "gltf" | "obj" => 1,
        "png" | "jpg" | "jpeg" | "webp" => 2,
        "wav" | "ogg" => 3,
        _ => 0,
    }
}
fn files(root: &Path) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(dir) = folders.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(v) => v,
            Err(e) if dir == root => return Err(e),
            Err(_) => continue,
        };
        for file in entries.flatten() {
            let Ok(ty) = file.file_type() else { continue };
            let path = file.path();
            if ty.is_dir() {
                let name = file.file_name();
                if !name.to_string_lossy().starts_with('.')
                    && !matches!(name.to_str(), Some("target" | "node_modules" | "build"))
                {
                    folders.push(path);
                }
            } else if ty.is_file() && path.extension().is_some() {
                if let Some(name) = path.strip_prefix(root).ok().and_then(|p| p.to_str()) {
                    if kind_of(name) > 0 {
                        names.push(name.replace('\\', "/"));
                    }
                }
            }
        }
    }
    names.sort_by_cached_key(|s| s.to_lowercase());
    Ok(names)
}
fn script_hits(m: &DataModel, query: &str) -> Vec<(InstanceId, usize, String)> {
    let mut hits = Vec::new();
    if query.trim().is_empty() {
        return hits;
    }
    let mut stack = vec![m.root()];
    while let Some(id) = stack.pop() {
        stack.extend(m.children(id).iter().rev().copied());
        if let Some(Value::Text(s)) = m.property(id, "Source") {
            for (i, line) in s.lines().enumerate() {
                if line.contains(query) {
                    hits.push((id, i + 1, line.trim().chars().take(120).collect()));
                    if hits.len() >= 100 {
                        return hits;
                    }
                }
            }
        }
    }
    hits
}
fn library(m: &DataModel) -> Option<InstanceId> {
    m.child(m.service(C::ServerStorage), "StudioTemplates")
}
fn eligible(c: C) -> bool {
    matches!(c, C::Model | C::Part | C::MeshPart | C::Folder)
}
impl Editor {
    fn template_copy(&mut self, source: InstanceId, store: bool) -> Result<InstanceId> {
        if self.play.is_some()
            || self.compiling.is_some()
            || !self.model.class(source).is_some_and(eligible)
        {
            return Err("Select a Model, Part, MeshPart or Folder in Edit mode".into());
        }
        let mut m = self.model.clone();
        let storage = m.service(C::ServerStorage);
        let ws = m.service(C::Workspace);
        let folder = match library(&m) {
            Some(i) if m.class(i) == Some(C::Folder) && !m.locked(i) => i,
            None if store => {
                let i = m.create(C::Folder, storage)?;
                m.set_name(i, "StudioTemplates")?;
                i
            }
            _ => return Err("Check ServerStorage/StudioTemplates".into()),
        };
        let parent = if store { folder } else { ws };
        if source == folder || (!store && m.parent(source) != Some(folder)) {
            return Err("Invalid template".into());
        }
        let copy = m.clone_tree(source)?;
        m.reparent(copy, parent)?;
        let base = m.name(source).unwrap_or("Object").to_owned();
        let mut name = base.clone();
        let mut n = 2;
        while m
            .children(parent)
            .iter()
            .any(|&i| i != copy && m.name(i) == Some(&name))
        {
            name = format!("{base}{n}");
            n += 1;
        }
        m.set_name(copy, &name)?;
        if !store && m.class(copy).is_some_and(C::is_base_part) {
            self.viewport.camera.place(&mut m, copy, None)?;
        }
        self.model = m;
        self.session.dirty = true;
        if !store {
            self.show_new(copy, parent);
            self.select(Some(copy), false);
        }
        Ok(copy)
    }
    pub(super) fn project_library(&mut self, ui: &mut Ui) {
        let root = Path::new(self.filename())
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_owned();
        ui.horizontal_wrapped(|ui| {
            kit::caption(ui, tr("Project files"));
            if ui.small_button(tr("Refresh")).clicked() || self.panes.library.root != root {
                self.panes.library.root = root.clone();

                self.panes.library.names.clear();
                let (tx, rx) = std::sync::mpsc::channel();
                self.panes.library.pending = Some(rx);
                let path = root.clone();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(files(&path));
                    ctx.request_repaint();
                });
            }
            if let Some(rx) = self.panes.library.pending.take() {
                match rx.try_recv() {
                    Ok(Ok(list)) => self.panes.library.names = list,
                    Ok(Err(e)) => self.panes.error(e.to_string()),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        self.panes.library.pending = Some(rx);
                        ui.spinner();
                    }
                    Err(_) => self.panes.error("Asset scan interrupted".to_owned()),
                }
            }
        });
        let editing = self.play.is_none() && self.compiling.is_none();
        ScrollArea::vertical()
            .id_salt("project-assets")
            .show(ui, |ui| {
                ui.collapsing(tr("Project search"), |ui| {
                    let lib = &mut self.panes.library;
                    let changed = ui
                        .add(TextEdit::singleline(&mut lib.query).hint_text("C++"))
                        .changed();
                    if changed || lib.hit_revision != Some(self.model.revision()) {
                        lib.hits = script_hits(&self.model, &lib.query);
                        lib.hit_revision = Some(self.model.revision());
                    }
                    if !lib.query.is_empty() {
                        ui.weak(format!("{} / 100", lib.hits.len()));
                    }
                    let mut open = None;
                    for &(id, line, ref preview) in &lib.hits {
                        let name = self.model.name(id).unwrap_or("Script");
                        if ui
                            .link(format!("{name} · {line}  {preview}"))
                            .on_hover_text(self.model.path_of(id).unwrap_or_default())
                            .clicked()
                        {
                            open = Some((id, line));
                        }
                    }
                    if let Some((id, line)) = open {
                        self.panes.script(id);
                        self.panes.jump = Some((id, line));
                        self.panes.reveal = Some(id);
                    }
                });
                kit::caption(ui, tr("Templates"));
                if let Some(source) = self
                    .selection
                    .filter(|&i| self.model.class(i).is_some_and(eligible))
                {
                    if ui
                        .add_enabled(editing, egui::Button::new(tr("Save as template")))
                        .clicked()
                    {
                        let result = self.template_copy(source, true).map(|_| ());
                        self.result(result);
                    }
                }
                if let Some(folder) = library(&self.model) {
                    for id in self.model.children(folder).to_vec() {
                        if !self.model.class(id).is_some_and(eligible) {
                            continue;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.link(self.model.name(id).unwrap_or("")).clicked() {
                                self.select(Some(id), false);
                                self.panes.reveal = Some(id);
                            }
                            if ui
                                .add_enabled(editing, egui::Button::new(tr("Insert copy")))
                                .clicked()
                            {
                                let result = self.template_copy(id, false).map(|_| ());
                                self.result(result);
                            }
                        });
                    }
                }
                ui.separator();
                ui.add(
                    TextEdit::singleline(&mut self.panes.mesh_path).hint_text("OBJ / GLB / glTF"),
                );
                if ui
                    .add_enabled(editing, egui::Button::new("Import MeshPart"))
                    .clicked()
                {
                    let path = PathBuf::from(self.panes.mesh_path.trim().trim_matches('"'));
                    let result = self.import_model(&path).map(|_| ());
                    self.result(result);
                }
                ui.weak(root.display().to_string());
                ui.add(
                    TextEdit::singleline(&mut self.panes.library.filter)
                        .hint_text(tr("Search project")),
                );
                ui.horizontal_wrapped(|ui| {
                    for (index, label) in ["All", "Models", "Textures", "Audio files"]
                        .into_iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut self.panes.library.kind, index, tr(label));
                    }
                });
                let q = self.panes.library.filter.trim().to_lowercase();
                for i in 0..self.panes.library.names.len() {
                    let name = self.panes.library.names[i].clone();
                    if (self.panes.library.kind != 0 && kind_of(&name) != self.panes.library.kind)
                        || !name.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.link(&name).on_hover_text("Copy file name").clicked() {
                            ui.ctx().copy_text(name.clone());
                        }
                        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                        if matches!(ext.as_str(), "glb" | "gltf" | "obj") {
                            if let Some(id) = self.selection.filter(|&id| {
                                editing
                                    && self.model.class(id) == Some(C::MeshPart)
                                    && !self.model.locked(id)
                            }) {
                                if ui.small_button(tr("Assign model")).clicked() {
                                    let result = self
                                        .load_model_into(&root.join(&name), Some(id))
                                        .map(|_| ());
                                    self.result(result);
                                }
                            }
                            if ui
                                .add_enabled(editing, egui::Button::new("Import"))
                                .clicked()
                            {
                                let result = self.import_model(&root.join(&name)).map(|_| ());
                                self.result(result);
                            }
                        } else if let Some(id) = self
                            .selection
                            .filter(|&id| editing && !self.model.locked(id))
                        {
                            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp")
                                && media::texture_key(&self.model, id).is_some()
                            {
                                if ui.small_button(tr("Apply texture")).clicked() {
                                    let result = self.assign_image(&root.join(&name), id);
                                    self.result(result);
                                }
                                return;
                            }
                            let keys: &[&str] = if matches!(ext.as_str(), "wav" | "ogg") {
                                &["SoundId"]
                            } else {
                                &["Image", "Texture", "ColorMap"]
                            };
                            for &key in keys {
                                if matches!(self.model.property(id, key), Some(Value::Text(_)))
                                    && ui.small_button(key).clicked()
                                {
                                    let r =
                                        self.model.set_property(id, key, Value::Text(name.clone()));
                                    self.changed(r);
                                }
                            }
                        }
                    });
                }
            });
    }
}
#[test]
fn templates_survive_reopen_and_copies_are_independent() -> Result<()> {
    let mut e = Editor::default();
    let source = e.model.create(C::Model, e.model.service(C::Workspace))?;
    let child = e.model.create(C::Part, source)?;
    e.model.set_name(child, "Tile")?;
    let script = e.model.create(C::Script, source)?;
    e.model
        .set_property(script, "Source", Value::Text("// start\n// Needle".into()))?;
    assert_eq!(script_hits(&e.model, "Needle")[0].1, 2);
    e.template_copy(source, true)?;
    e.model = DataModel::from_purna(&e.model.to_purna()?)?;
    let template = e.model.children(library(&e.model).unwrap())[0];
    let copy = e.template_copy(template, false)?;
    assert_eq!(e.model.parent(copy), Some(e.model.service(C::Workspace)));
    let tile = e.model.child(copy, "Tile").unwrap();
    e.model.destroy(tile)?;
    assert!(e.model.child(template, "Tile").is_some());
    Ok(())
}

#[test]
fn nested_library_distinguishes_paths_and_formats() {
    let root = std::env::temp_dir().join(format!("purna-library-{}", std::process::id()));
    for dir in ["a", "b", "target"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("tile.PNG"), []).unwrap();
    }
    assert_eq!(files(&root).unwrap(), ["a/tile.PNG", "b/tile.PNG"]);
    assert_eq!(kind_of("scene.GLB"), 1);
    assert_eq!(kind_of("speech.ogg"), 3);
    for dir in ["a", "b", "target"] {
        std::fs::remove_file(root.join(dir).join("tile.PNG")).unwrap();
        std::fs::remove_dir(root.join(dir)).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}
