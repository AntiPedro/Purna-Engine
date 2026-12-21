use crate::state::{Dock, LogLevel, Tab, Tool, UiState};
use bevy::prelude::{AppExit, Commands, Res};
use bevy_egui::egui::{self, Key};
use purna_core::{ClassName, DataModel, InstanceId, Value};
use std::{collections::VecDeque, path::PathBuf};

type Snapshot = (DataModel, Option<InstanceId>);
#[derive(Default)]
pub struct Actions {
    undo: VecDeque<(purna_core::Patch, Option<InstanceId>)>,
    redo: Vec<(purna_core::Patch, Option<InstanceId>)>,
    pending: Option<Snapshot>,
    clipboard: Option<(DataModel, InstanceId)>,
    original: Option<Snapshot>,
    pub paused: bool,
    pub dialog: Option<&'static str>,
    pub path: Option<PathBuf>,
    pub overwrite: Option<PathBuf>,
    pub entry: String,
    pub recent: Vec<PathBuf>,
    pub exit: bool,
    pub dirty: bool,
    pub started: Option<std::time::Instant>,
    pub bindings: std::collections::BTreeMap<String, (Key, bool)>,
    pub error: String,
    pub focus: Option<[f32; 3]>,
}

impl Actions {
    pub fn load_preferences(&mut self) {
        if let Ok(path) = Dock::layout_file() {
            if let Ok(text) = std::fs::read_to_string(path.with_file_name("preferences.ron")) {
                if let Ok((recent, bindings)) = ron::de::from_str(&text) {
                    self.recent = recent;
                    self.bindings = bindings;
                }
            }
        }
    }

    pub fn save_preferences(&self) -> Result<(), String> {
        let path = Dock::layout_file()
            .map_err(|e| e.to_string())?
            .with_file_name("preferences.ron");
        let text =
            ron::ser::to_string(&(&self.recent, &self.bindings)).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(path.parent().expect("user directory"))
            .map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn testing(&self) -> bool {
        self.original.is_some()
    }
}

pub fn exit_if_requested(state: Res<UiState>, mut commands: Commands) {
    if state.actions.exit {
        commands.write_message(AppExit::Success);
    }
}

pub const PANELS: [(&str, Tab); 4] = [
    ("Explorer", Tab::Explorer),
    ("Properties", Tab::Properties),
    ("Assets", Tab::Assets),
    ("Output", Tab::Output),
];
pub const SHORTCUTS: &[(&str, Key, bool)] = &[
    ("Undo", Key::Z, true),
    ("Redo", Key::Y, true),
    ("Copy", Key::C, true),
    ("Cut", Key::X, true),
    ("Paste", Key::V, true),
    ("Duplicate", Key::D, true),
    ("Save", Key::S, true),
    ("Delete", Key::Delete, false),
    ("Rename", Key::F2, false),
    ("Focus", Key::F, false),
    ("Move", Key::Num1, false),
    ("Scale", Key::Num2, false),
    ("Rotate", Key::Num3, false),
    ("Play", Key::F5, false),
    ("Stop", Key::F8, false),
];

fn copy_tree(
    src: &DataModel,
    id: InstanceId,
    dst: &mut DataModel,
    parent: InstanceId,
) -> Result<InstanceId, String> {
    let class = src.class(id).ok_or("Object no longer exists")?;
    let new = dst.create(class, parent).map_err(|e| e.to_string())?;
    if let Some(g) = src.geometry(id) {
        dst.set_geometry(new, g.clone())
            .map_err(|e| e.to_string())?;
    }
    dst.set_name(new, src.name(id).unwrap_or_default())
        .map_err(|e| e.to_string())?;
    for def in class.properties() {
        if let Some(value) = src.property(id, def.name) {
            dst.set_property(new, def.name, value.clone())
                .map_err(|e| e.to_string())?;
        }
    }
    for (key, value) in src.attributes(id).map_err(|e| e.to_string())? {
        dst.set_attribute(new, key, Some(value.clone()))
            .map_err(|e| e.to_string())?;
    }
    for tag in src.tags(id).map_err(|e| e.to_string())? {
        dst.set_tag(new, tag, true).map_err(|e| e.to_string())?;
    }
    for &child in src.children(id) {
        copy_tree(src, child, dst, new)?;
    }
    Ok(new)
}

impl UiState {
    pub fn checkpoint(&mut self, model: &DataModel) {
        if self.actions.testing() {
            return;
        }
        self.commit(model);
        self.actions.pending = Some((model.clone(), self.selection));
    }
    pub fn commit(&mut self, model: &DataModel) {
        if let Some((old, sel)) = self.actions.pending.take() {
            let patch = purna_core::Patch::between(old, model);
            if !patch.is_empty() {
                self.actions.dirty = true;
                if self.actions.undo.len() >= 100 {
                    self.actions.undo.pop_front();
                }
                self.actions.undo.push_back((patch, sel));
                self.actions.redo.clear();
            }
        }
    }
    pub fn shortcuts(&mut self, ctx: &egui::Context, dock: &mut Dock, model: &mut DataModel) {
        if self.actions.dialog.is_some() || ctx.input(|i| i.pointer.secondary_down()) {
            return;
        }
        for &(action, key, command) in SHORTCUTS {
            if self.actions.testing() && !matches!(action, "Stop" | "Play") {
                continue;
            }
            if ctx.egui_wants_keyboard_input() && !matches!(action, "Stop" | "Play" | "Save") {
                continue;
            }
            let (key, command) = self
                .actions
                .bindings
                .get(action)
                .copied()
                .unwrap_or((key, command));
            if ctx.input(|i| {
                i.modifiers.command == command
                    && !i.modifiers.alt
                    && !i.modifiers.shift
                    && i.key_pressed(key)
            }) {
                self.dispatch(action, dock, model);
                break;
            }
        }
    }

    pub fn dispatch(&mut self, action: &'static str, dock: &mut Dock, model: &mut DataModel) {
        if let Err(message) = self.execute(action, dock, model) {
            self.output.push((LogLevel::Warn, message));
        }
    }

    fn execute(
        &mut self,
        action: &'static str,
        dock: &mut Dock,
        model: &mut DataModel,
    ) -> Result<(), String> {
        use ClassName as C;
        if let Some(&(_, tab)) = PANELS.iter().find(|(name, _)| *name == action) {
            dock.toggle(tab);
            return Ok(());
        }
        let selected = self.selection.ok_or("Select an object first");
        let editing = !self.actions.testing();
        if matches!(
            action,
            "Delete"
                | "Cut"
                | "Duplicate"
                | "Group"
                | "Ungroup"
                | "Anchor"
                | "Rename"
                | "Disabled"
                | "Paste"
        ) && self.selection.is_some_and(|i| model.protected_tree(i))
        {
            return Err("Unlock the selection first".into());
        }
        if action == "Lock"
            && self
                .selection
                .and_then(|id| model.parent(id))
                .is_some_and(|p| model.locked(p))
        {
            return Err("Parent is locked".into());
        }
        if !editing
            && matches!(
                action,
                "New" | "Open..." | "Save" | "Save As..." | "Undo" | "Redo"
            )
        {
            return Err("Stop the test session first".into());
        }
        match action {
            "Rig" | "Movement" | "Animate" | "CameraService" => {
                let starter = model.service(C::StarterPlayer);
                let folder = if action == "Animate" {
                    "StarterCharacterScripts"
                } else {
                    "StarterPlayerScripts"
                };
                let name = if action == "Rig" { "Avatar" } else { action };
                let id = model
                    .child(starter, folder)
                    .and_then(|id| model.child(id, name))
                    .ok_or("Starter script not found")?;
                self.selection = Some(id);
                self.code = Some(id);
            }
            "Command Bar" => {
                if !dock.visible(Tab::Output) {
                    dock.toggle(Tab::Output);
                }
                if let Some(path) = dock.0.find_tab(&Tab::Output) {
                    let _ = dock.0.set_active_tab(path);
                }
                self.focus_command = true;
            }
            "Reset Layout" => *dock = Dock::default(),
            "Save Layout" => {
                dock.save_layout(self.light).map_err(|e| e.to_string())?;
                self.output.push((LogLevel::Info, "Layout saved".into()));
            }
            "Load Layout" => {
                self.light = dock.load_layout().map_err(|e| e.to_string())?;
                self.theme_applied = false;
            }
            "Light Theme" => {
                self.light = !self.light;
                self.theme_applied = false;
            }
            "Exit" | "New" | "Settings" | "Shortcuts" | "About Purna" => {
                self.actions.dialog = Some(action)
            }
            "Rename" => {
                self.actions.entry = model.name(selected?).ok_or("Unknown object")?.to_owned();
                self.actions.dialog = Some(action);
            }
            "Open..." | "Save As..." | "Save" => {
                self.actions.entry = self
                    .actions
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "game.purna".into());
                if action == "Save" && self.actions.path.is_some() {
                    self.file(model, false)?;
                } else {
                    self.actions.dialog = Some(if action == "Save" {
                        "Save As..."
                    } else {
                        action
                    });
                }
            }
            "Play" | "Play Here" | "Run" => {
                if editing {
                    let spawn = if action == "Play Here" {
                        let id = selected?;
                        if !matches!(
                            model.class(id),
                            Some(C::Part | C::MeshPart | C::SpawnLocation)
                        ) {
                            return Err("Select a platform for Play Here".into());
                        }
                        let t = crate::sync::transform(model, id);
                        let height = bevy::prelude::Vec3::AXES
                            .into_iter()
                            .map(|axis| (t.rotation * (t.scale * axis)).y.abs())
                            .sum::<f32>()
                            * 0.5;
                        Some([
                            t.translation.x,
                            t.translation.y + height + 2.05,
                            t.translation.z,
                        ])
                    } else {
                        None
                    };
                    let vm = purna_script::Runtime::new().map_err(|e| e.to_string())?;
                    self.commit(model);
                    self.actions.original = Some((model.clone(), self.selection));
                    self.begin(model, action != "Run", spawn, vm);
                }
                self.actions.paused = false;
            }
            "Pause" if !editing => self.actions.paused = !self.actions.paused,
            "Stop" if !editing => {
                self.logs(vec![purna_script::Message::Print("Play stopped".into())]);
                self.session = Default::default();
                self.others.clear();
                self.code = None;
                (*model, self.selection) = self.actions.original.take().unwrap();
                self.actions.paused = false;
            }
            "Pause" | "Stop" => return Err("No active test session".into()),
            "Focus" => {
                let Some(Value::Vector3(pos)) = model.property(selected?, "Position") else {
                    return Err("Select a positioned object".into());
                };
                self.actions.focus = Some(*pos);
            }
            "Move" => self.tool = Tool::Move,
            "Scale" => self.tool = Tool::Scale,
            "Rotate" => self.tool = Tool::Rotate,
            "Undo" | "Redo" => {
                self.commit(model);
                let undo = action == "Undo";
                let (mut previous, selection) = if undo {
                    self.actions.undo.pop_back()
                } else {
                    self.actions.redo.pop()
                }
                .ok_or("No history available")?;
                previous.apply(model);
                let current = (previous, self.selection);
                if undo {
                    self.actions.redo.push(current);
                } else {
                    self.actions.undo.push_back(current);
                }
                self.selection = selection;
                self.actions.dirty = true;
            }
            "Copy" | "Cut" | "Delete" => {
                let id = selected?;
                if !model.class(id).is_some_and(|c| !c.is_service()) {
                    return Err("Services are protected".into());
                }
                if action != "Delete" {
                    self.actions.clipboard = Some((model.clone(), id));
                }
                if action != "Copy" {
                    self.checkpoint(model);
                    model.destroy(id).map_err(|e| e.to_string())?;
                    self.selection = None;
                }
            }
            "Paste" | "Duplicate" => {
                let (src, id) = if action == "Paste" {
                    self.actions.clipboard.clone().ok_or("Clipboard is empty")?
                } else {
                    (model.clone(), selected?)
                };
                let class = src.class(id).ok_or("Invalid selection")?;
                let parent = if action == "Duplicate" {
                    model.parent(id)
                } else {
                    self.selection
                        .filter(|&p| model.class(p).is_some_and(|c| c.accepts_child(class)))
                        .or_else(|| self.selection.and_then(|p| model.parent(p)))
                }
                .unwrap_or_else(|| {
                    model.service(if class == C::ScreenGui {
                        C::StarterGui
                    } else {
                        C::Workspace
                    })
                });
                let mut result = model.clone();
                let new = copy_tree(&src, id, &mut result, parent)?;
                self.checkpoint(model);
                *model = result;
                self.selection = Some(new);
            }
            "Group" | "Ungroup" => {
                let id = selected?;
                let parent = model.parent(id).ok_or("Missing parent")?;
                let mut result = model.clone();
                let new = if action == "Group" {
                    let group = result.create(C::Model, parent).map_err(|e| e.to_string())?;
                    result.reparent(id, group).map_err(|e| e.to_string())?;
                    Some(group)
                } else {
                    if model.class(id) != Some(C::Model) {
                        return Err("Select a Model".into());
                    }
                    for &child in model.children(id) {
                        result.reparent(child, parent).map_err(|e| e.to_string())?;
                    }
                    result.destroy(id).map_err(|e| e.to_string())?;
                    model.children(id).first().copied()
                };
                self.checkpoint(model);
                *model = result;
                self.selection = new;
            }
            "Anchor" | "Lock" | "Disabled" => {
                let id = selected?;
                let key = match action {
                    "Anchor" => "Anchored",
                    "Lock" => "Locked",
                    _ => "Disabled",
                };
                let Some(Value::Bool(value)) = model.property(id, key).cloned() else {
                    return Err(format!("Selection has no {key} property"));
                };
                self.checkpoint(model);
                model
                    .set_property(id, key, Value::Bool(!value))
                    .map_err(|e| e.to_string())?;
            }
            "Part" | "Model" | "GUI" | "Script" | "LocalScript" | "ModuleScript" | "Frame"
            | "TextButton" | "TextLabel" | "ImageLabel" | "SpawnLocation" | "Folder" => {
                let (class, service) = match action {
                    "GUI" => (C::ScreenGui, C::StarterGui),
                    "LocalScript" => (C::LocalScript, C::StarterPlayer),
                    "ModuleScript" => (C::ModuleScript, C::ReplicatedStorage),
                    "Frame" | "TextButton" | "TextLabel" | "ImageLabel" => (
                        *C::INSERTABLE
                            .iter()
                            .find(|c| c.name() == action)
                            .ok_or("Unknown UI element")?,
                        C::StarterGui,
                    ),
                    "Script" => (C::Script, C::ServerScriptService),
                    "Model" => (C::Model, C::Workspace),
                    "Folder" => (C::Folder, C::Workspace),
                    "SpawnLocation" => (C::SpawnLocation, C::Workspace),
                    _ => (C::Part, C::Workspace),
                };
                let parent = self
                    .selection
                    .filter(|&p| model.class(p).is_some_and(|c| c.accepts_child(class)))
                    .unwrap_or_else(|| model.service(service));
                self.checkpoint(model);
                if model.locked(parent) {
                    return Err("Parent is locked".into());
                }
                let parent =
                    if class == C::LocalScript && model.class(parent) == Some(C::StarterPlayer) {
                        model
                            .child(parent, "StarterPlayerScripts")
                            .ok_or("StarterPlayerScripts is missing")?
                    } else {
                        parent
                    };
                let parent = if model.class(parent) == Some(C::StarterGui)
                    && matches!(
                        class,
                        C::Frame | C::TextLabel | C::TextButton | C::ImageLabel
                    ) {
                    model
                        .create(C::ScreenGui, parent)
                        .map_err(|e| e.to_string())?
                } else {
                    parent
                };
                let id = model.create(class, parent).map_err(|e| e.to_string())?;
                model.place_new(id);
                self.selection = Some(id);
                if matches!(class, C::Script | C::LocalScript | C::ModuleScript) {
                    self.code = Some(id);
                }
            }
            _ => return Err(format!("Unknown command: {action}")),
        }
        Ok(())
    }

    pub fn file(&mut self, model: &mut DataModel, open: bool) -> Result<(), String> {
        if self.actions.testing() {
            return Err("Stop testing first".into());
        }
        self.commit(model);
        let mut path = PathBuf::from(self.actions.entry.trim());
        if path.file_name().is_none() {
            return Err("Enter a filename".into());
        }
        if path.extension().is_none() {
            path.set_extension("purna");
        }
        if path.extension().and_then(|x| x.to_str()) != Some("purna") {
            return Err("Expected a .purna project".into());
        }
        if open {
            let data = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let loaded = DataModel::from_purna(&data).map_err(|e| e.to_string())?;
            self.new_scene(model, loaded);
        } else {
            if self.actions.dialog == Some("Save As...")
                && path.try_exists().map_err(|e| e.to_string())?
                && self.actions.overwrite.as_ref() != Some(&path)
            {
                self.actions.overwrite = Some(path);
                return Err("This project exists. Confirm again to replace it.".into());
            }
            let data = model.to_purna().map_err(|e| e.to_string())?;
            save_project(&path, &data).map_err(|e| e.to_string())?;
        }
        self.output.push((
            LogLevel::Info,
            format!(
                "{} {}",
                if open { "Opened" } else { "Saved" },
                path.display()
            ),
        ));
        self.actions.recent.retain(|p| p != &path);
        self.actions.recent.insert(0, path.clone());
        self.actions.recent.truncate(8);
        if let Err(e) = self.actions.save_preferences() {
            self.output.push((LogLevel::Warn, e));
        }
        self.actions.path = Some(path);
        self.actions.dirty = false;
        Ok(())
    }

    pub fn new_scene(&mut self, model: &mut DataModel, new: DataModel) {
        if self.actions.testing() {
            return;
        }
        self.reset_documents = true;
        self.code = None;
        self.others.clear();
        self.drag = None;
        *model = new;
        self.selection = None;
        self.actions.path = None;
        self.actions.pending = None;
        self.actions.undo.clear();
        self.actions.redo.clear();
        self.actions.dirty = false;
    }
}

/// Use a sibling file so that replacement never crosses a filesystem boundary.
fn save_project(path: &std::path::Path, data: &str) -> std::io::Result<()> {
    use std::{fs, io::Write};
    let temp = path.with_extension(format!("purna.{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_restores_selection_and_history() {
        let mut model = DataModel::new();
        let baseline = model.to_purna().unwrap();
        let mut state = UiState::default();
        let mut dock = Dock::default();
        state.execute("Part", &mut dock, &mut model).unwrap();
        let selected = state.selection;
        let edit = model.to_purna().unwrap();
        for cmd in ["Play", "Duplicate", "Pause", "Stop"] {
            state.execute(cmd, &mut dock, &mut model).unwrap();
        }
        assert_eq!(state.selection, selected);
        assert_eq!(model.to_purna().unwrap(), edit);
        state.execute("Undo", &mut dock, &mut model).unwrap();
        assert_eq!(model.to_purna().unwrap(), baseline);
        state.execute("Redo", &mut dock, &mut model).unwrap();
        assert_eq!(model.to_purna().unwrap(), edit);
    }

    #[test]
    fn duplicate_copies_tree_and_metadata_without_aliasing() {
        let mut model = DataModel::new();
        let mut state = UiState::default();
        let mut dock = Dock::default();
        state.execute("Part", &mut dock, &mut model).unwrap();
        let original = state.selection.unwrap();
        model.set_tag(original, "Finish", true).unwrap();
        model
            .set_attribute(original, "Score", Some(Value::Number(8.)))
            .unwrap();
        model.create(ClassName::Script, original).unwrap();
        state.execute("Duplicate", &mut dock, &mut model).unwrap();
        let copy = state.selection.unwrap();
        assert_ne!(copy, original);
        assert_eq!(model.tagged("Finish"), [original, copy]);
        assert_eq!(model.attributes(copy), model.attributes(original));
        model.destroy(original).unwrap();
        assert_eq!(
            model.class(model.children(copy)[0]),
            Some(ClassName::Script)
        );
    }
}
