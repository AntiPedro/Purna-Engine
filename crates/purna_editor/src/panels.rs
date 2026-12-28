// Adapted from yuxbie/engine (Sentez Engine), owner's permission
mod explorer;
mod library;
mod media;
mod output;
mod properties;
use super::*;
use egui::{RichText, ScrollArea, TextEdit};
use purna_core::PropKind;
use purna_script::Message;
use std::collections::HashSet;
#[derive(Default)]
pub(super) struct Panes {
    /// MeshParts whose blend or IK preview must be cleared before Play.
    pub previews: Vec<InstanceId>,
    open: HashSet<InstanceId>,
    rows: Vec<(InstanceId, usize)>,
    /// Cache key of `rows`; `None` forces the first build (a fresh scene has
    /// revision 0, which used to equal the default key and left Explorer empty).
    row_key: Option<(u64, String, bool, HashSet<InstanceId>)>,
    reveal: Option<InstanceId>,
    closed_ws: bool,
    pub rename: Option<(InstanceId, String, bool)>,
    pub pending: Option<InstanceId>,
    pub jump: Option<(InstanceId, usize)>,
    pub reset: bool,
    pub hide_effect_preview: bool,
    pub keep: Option<InstanceId>,
    pub add: bool,
    insert: Option<(InstanceId, egui::Pos2, bool)>,
    search: String,
    mesh_path: String,
    media: Option<media::Browser>,
    media_job: Option<media::Job>,
    model_path: Option<(InstanceId, String)>,
    fit_model: bool,
    texture_input: Option<(InstanceId, String, String)>,
    library: library::Library,
    prop: String,
    prop_mode: usize,
    pins: HashSet<&'static str>,
    attribute_kind: usize,
    copied: Option<Value>,
    meta: [String; 2],
    pub(super) log: Vec<(f64, &'static str, usize, String, usize)>,
    start: Option<std::time::Instant>,
    context: usize,
    level: usize,
    wrap: bool,
    cmd: String,
}
fn insert_rect(screen: egui::Rect, at: egui::Pos2) -> egui::Rect {
    let size =
        egui::vec2(286., 374.).min((screen.size() - egui::vec2(12., 12.)).max(egui::Vec2::ZERO));
    let pos = at
        .min(screen.max - size - egui::vec2(6., 6.))
        .max(screen.min + egui::vec2(6., 6.));
    egui::Rect::from_min_size(pos, size)
}
impl Panes {
    pub(super) fn push(&mut self, context: &'static str, level: usize, text: String) {
        if let Some(row) = self
            .log
            .last_mut()
            .filter(|l| l.1 == context && l.2 == level && l.3 == text)
        {
            row.4 += 1;
            return;
        }
        let t = self
            .start
            .get_or_insert_with(std::time::Instant::now)
            .elapsed()
            .as_secs_f64();
        if self.log.len() >= 1500 {
            self.log.remove(0);
        }
        self.log.push((t, context, level, text, 1));
    }
    pub fn error(&mut self, s: String) {
        self.push("Studio", 3, s)
    }
    pub fn info(&mut self, s: &str) {
        self.push("Studio", 1, s.into())
    }
    fn script(&mut self, id: InstanceId) {
        self.pending = Some(id)
    }
}
fn rename(
    m: &mut DataModel,
    id: InstanceId,
    requested: &str,
) -> std::result::Result<(), purna_core::CoreError> {
    let base = requested.trim();
    if base.is_empty() || m.locked(id) {
        return Ok(());
    }
    let mut name = base.to_string();
    if let Some(parent) = m.parent(id) {
        let mut n = 2;
        while m
            .children(parent)
            .iter()
            .any(|&other| other != id && m.name(other) == Some(&name))
        {
            name = format!("{base}{n}");
            n += 1;
        }
    }
    m.set_name(id, &name)
}
fn script(c: C) -> bool {
    matches!(c, C::Script | C::LocalScript | C::ModuleScript)
}
fn category(c: C) -> &'static str {
    if script(c) {
        "Scripts"
    } else {
        c.data_category().unwrap_or("Other")
    }
}
fn groups(choices: &[C]) -> Vec<&'static str> {
    let mut groups = Vec::new();
    for &c in choices {
        let name = category(c);
        if !groups.contains(&name) {
            groups.push(name);
        }
    }
    groups
}
fn options(c: C, q: &str) -> Vec<C> {
    // Camera tracks are managed through their dedicated inspector action.
    if c == C::Camera {
        return Vec::new();
    }
    let query = q.trim().to_lowercase();
    let mut list: Vec<_> = C::INSERTABLE
        .iter()
        .copied()
        .filter(|&k| {
            purna_core::schema::support(k.name()) != purna_core::schema::Support::Placeholder
                && c.accepts_child(k)
                && k.name().to_lowercase().contains(&query)
        })
        .collect();
    list.sort_by_key(|&k| match k {
        c if c.name().eq_ignore_ascii_case(&query) => (0, ""),
        C::Script => (1, ""),
        C::LocalScript => (2, ""),
        C::ModuleScript => (3, ""),
        _ => (4, k.name()),
    });
    list
}
impl Editor {
    pub(super) fn show_new(&mut self, id: InstanceId, parent: InstanceId) {
        self.panes.reveal = Some(id);
        self.panes.closed_ws = false;
        self.panes.open.insert(parent);
    }
    pub(super) fn open_starter(&mut self, name: &str) {
        let root = self.model.service(C::StarterPlayer);
        for &folder in self.model.children(root) {
            if let Some(id) = self.model.child(folder, name) {
                self.selection = Some(id);
                self.panes.open.extend([root, folder]);
                self.panes.reveal = Some(id);
                self.panes.script(id);
                return;
            }
        }
        self.panes.error(format!("Missing {name}"))
    }
    /// Inserts a Script whose Source is the C++ starter template.
    pub(super) fn add_cpp_script(&mut self, parent: InstanceId) -> Result<()> {
        self.add_source(parent, "CppScript", purna_script::CPP_TEMPLATE)
    }
    pub(super) fn add_purna_script(&mut self) -> Result<()> {
        self.add_source(
            self.model.service(C::ServerScriptService),
            "PurnaScript",
            purna_script::language::TEMPLATE,
        )?;
        if let Some(id) = self.selection {
            self.panes.script(id);
        }
        Ok(())
    }
    fn add_source(&mut self, parent: InstanceId, base: &str, source: &str) -> Result<()> {
        self.add(parent, C::Script)?;
        let id = self.selection.ok_or("Script missing")?;
        let mut name = base.to_owned();
        let mut n = 2;
        while self
            .model
            .children(parent)
            .iter()
            .any(|&c| c != id && self.model.name(c) == Some(&name))
        {
            name = format!("{base}{n}");
            n += 1;
        }
        self.model.set_name(id, &name)?;
        self.model
            .set_property(id, "Source", Value::Text(source.into()))?;
        Ok(())
    }
    pub(super) fn insert_at(&mut self, parent: InstanceId, pos: egui::Pos2) {
        self.selection = Some(parent);
        self.panes.search.clear();
        self.panes.insert = Some((parent, pos, true));
    }
    pub(super) fn popup(&mut self, ctx: &egui::Context) {
        let Some((parent, pos, first)) = self.panes.insert else {
            return;
        };
        let Some(class) = self.model.class(parent) else {
            self.panes.insert = None;
            return;
        };
        let mut selected = None;
        let mut cpp = false;
        let popup = insert_rect(ctx.screen_rect(), pos);
        let area = egui::Area::new("Insert Object".into())
            .order(egui::Order::Foreground)
            .fixed_pos(popup.min)
            .default_size(popup.size())
            .constrain(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(8.)
                    .show(ui, |ui| {
                        // Area remembers the previous frame's content size. Reset both constraints
                        // before measuring the scroll area so margins cannot feed back into its height.
                        ui.set_width((popup.width() - 20.).max(1.));
                        ui.set_height((popup.height() - 20.).max(1.));
                        kit::caption(ui, class.name());
                        let r = kit::search_field(ui, &mut self.panes.search, tr("Insert Object"));
                        ui.add_space(4.);
                        if first {
                            r.request_focus();
                            self.panes.insert = Some((parent, pos, false))
                        }
                        let choices = options(class, &self.panes.search);
                        let q = self.panes.search.trim().to_lowercase();
                        let show_cpp = class.accepts_child(C::Script)
                            && ["script", "c++", "cpp", "wasm"]
                                .iter()
                                .any(|k| k.contains(&q));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            selected = choices.first().copied();
                            cpp = selected.is_none() && show_cpp;
                        }
                        ScrollArea::vertical()
                            .id_salt(("insert-list", parent, self.panes.search.is_empty()))
                            .auto_shrink([false, false])
                            .max_height((popup.height() - 84.).max(30.))
                            .show(ui, |ui| {
                                if choices.is_empty() && !show_cpp {
                                    ui.weak(tr("No matching objects"));
                                }
                                for label in groups(&choices) {
                                    kit::caption(ui, tr(label));
                                    for c in choices.iter().filter(|&&c| category(c) == label) {
                                        if ui
                                            .add_sized(
                                                [ui.available_width(), 21.],
                                                egui::Button::image_and_text(
                                                    icon(ui, c.name(), 15.),
                                                    RichText::new(c.name()),
                                                )
                                                .frame(false),
                                            )
                                            .on_hover_text(tr(
                                                if purna_core::schema::support(c.name())
                                                    == purna_core::schema::Support::Full
                                                {
                                                    "Full"
                                                } else {
                                                    "Partial"
                                                },
                                            ))
                                            .clicked()
                                        {
                                            selected = Some(*c)
                                        }
                                    }
                                }

                                if show_cpp {
                                    kit::caption(ui, tr("Scripts"));
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 21.],
                                            egui::Button::image_and_text(
                                                icon(ui, "Script", 15.),
                                                RichText::new("Script (C++)"),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(
                                            "C++ compiled to WebAssembly (needs wasi-sdk)",
                                        )
                                        .clicked()
                                    {
                                        cpp = true
                                    }
                                }
                                if !self.panes.search.is_empty() {
                                    let api = &*purna_core::schema::API;
                                    let mut stubs: Vec<_> = api
                                        .classes
                                        .keys()
                                        .filter(|n| {
                                            purna_core::schema::support(n)
                                                == purna_core::schema::Support::Placeholder
                                                && n.to_lowercase().contains(&q)
                                        })
                                        .collect();
                                    stubs.sort();
                                    if !stubs.is_empty() {
                                        ui.separator();
                                        ui.weak(format!("{} ({})", tr("Placeholder"), stubs.len()));
                                        for n in stubs.iter().take(24) {
                                            ui.add_enabled(
                                                false,
                                                egui::Button::new(n.as_str()).frame(false),
                                            )
                                            .on_disabled_hover_text(api.icon(n).unwrap_or(""));
                                        }
                                    }
                                }
                            });
                    });
            });
        if selected.is_some() || cpp {
            let added = match selected {
                Some(c) => self.add(parent, c),
                None => self.add_cpp_script(parent),
            };
            match added {
                Ok(()) => {
                    self.query.clear();
                    self.panes.open.insert(parent);
                    self.panes.closed_ws = false;
                    if let Some(id) = self.selection {
                        self.panes.rename =
                            Some((id, self.model.name(id).unwrap_or_default().into(), true))
                    }
                }
                Err(e) => self.panes.error(e.to_string()),
            }
            self.panes.insert = None;
        } else if !first
            && (area.response.clicked_elsewhere()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.panes.insert = None
        }
    }
    fn changed(&mut self, r: std::result::Result<(), purna_core::CoreError>) {
        match r {
            Ok(()) => self.session.dirty = true,
            Err(e) => self.panes.error(e.to_string()),
        }
    }
    /// Imports a model with its materials, textures and, when present, its rig and clips.
    pub(super) fn import_model(&mut self, path: &std::path::Path) -> Result<InstanceId> {
        self.load_model_into(path, None)
    }
    fn load_model_into(
        &mut self,
        path: &std::path::Path,
        target: Option<InstanceId>,
    ) -> Result<InstanceId> {
        self.apply_model(path, target, purna_render::import::load(path)?)
    }
    fn apply_model(
        &mut self,
        path: &std::path::Path,
        target: Option<InstanceId>,
        mesh: purna_render::import::Geometry,
    ) -> Result<InstanceId> {
        if self.play.is_some() || self.compiling.is_some() {
            return Err("Stop Play before importing".into());
        }
        if target
            .is_some_and(|id| self.model.class(id) != Some(C::MeshPart) || self.model.locked(id))
        {
            return Err("Select an unlocked MeshPart".into());
        }
        let mut next = self.model.clone();
        let id = if let Some(id) = target {
            for key in ["AnimationClip", "AnimationLayers", "AnimationIK"] {
                next.set_property(id, key, Value::Text(String::new()))?;
            }
            next.set_property(id, "AnimationPlaying", Value::Bool(false))?;
            next.set_property(id, "AnimationTime", Value::Number(0.))?;
            id
        } else {
            let id = next.create(C::MeshPart, next.service(C::Workspace))?;
            next.set_name(
                id,
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("MeshPart"),
            )?;
            id
        };
        next.set_geometry(id, mesh.vertices.into())?;
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            next.set_attribute(id, "StudioMeshFile", Some(Value::Text(name.to_owned())))?;
        }
        let clip = mesh
            .asset
            .rig
            .as_ref()
            .and_then(|r| r.clips.first())
            .map(|c| c.name.clone());
        if mesh.asset != Default::default() {
            // The model brings its own colours; do not tint it with the default grey.
            if !mesh.asset.sections.is_empty()
                && (target.is_none()
                    || next.property(id, "Color") == Some(&Value::Color3([0.63, 0.65, 0.68])))
            {
                next.set_property(id, "Color", Value::Color3([1.; 3]))?;
            }
            next.set_asset(id, mesh.asset)?;
        }
        if let Some(clip) = clip {
            next.set_property(id, "AnimationClip", Value::Text(clip))?;
            next.set_property(id, "AnimationPlaying", Value::Bool(true))?;
        }
        if target.is_none() || self.panes.fit_model {
            next.set_property(id, "Size", Value::Vector3(mesh.size))?;
        }
        if target.is_none() {
            self.viewport.camera.place(&mut next, id, None)?;
            self.show_new(id, next.service(C::Workspace));
        }
        self.model = next;
        self.select(Some(id), false);
        self.session.dirty = true;
        Ok(id)
    }
    pub(super) fn assets(&mut self, ui: &mut Ui) {
        self.project_library(ui);
        ui.collapsing("Studio icons", |ui| self.studio_icons(ui));
    }
    fn studio_icons(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            for path in ["assets/brand", "assets/icons"] {
                if let Ok(files) = std::fs::read_dir(path) {
                    for file in files.flatten() {
                        let name = file.file_name().to_string_lossy().to_string();
                        if kit::button(ui, &name, Some("copy"), kit::Kind::Ghost)
                            .on_hover_text("Copy asset path")
                            .clicked()
                        {
                            ui.ctx().copy_text(file.path().display().to_string())
                        }
                    }
                } else {
                    ui.weak(format!("{path} unavailable"));
                }
            }
        });
    }
}
fn edit_value(ui: &mut Ui, name: &str, kind: &PropKind, value: &mut Value) -> bool {
    match (kind, value) {
        (PropKind::Bool(_), Value::Bool(b)) => kit::switch(ui, b).changed(),
        (PropKind::Number(_), Value::Number(n)) if name == "TextureTileSize" => ui
            .add(
                egui::DragValue::new(n)
                    .speed(0.05)
                    .range(0.0..=10000.)
                    .suffix(" stud"),
            )
            .on_hover_text(tr(
                "Zero uses UVs. Positive values tile block faces in studs.",
            ))
            .changed(),
        (PropKind::Number(_), Value::Number(n)) if name == "TextureRotation" => ui
            .add(egui::DragValue::new(n).speed(0.5).suffix("°"))
            .changed(),
        (PropKind::Number(_), Value::Number(n))
            if matches!(
                name,
                "TextureOffsetU" | "TextureOffsetV" | "TextureRepeatU" | "TextureRepeatV"
            ) =>
        {
            ui.add(egui::DragValue::new(n).speed(0.01)).changed()
        }
        (PropKind::Number(_), Value::Number(n))
            if matches!(name, "IndirectSamples" | "ReflectionSamples") =>
        {
            ui.add(egui::DragValue::new(n).range(1.0..=9.).max_decimals(0))
                .changed()
        }
        (PropKind::Number(_), Value::Number(n)) if name == "IndirectRadius" => ui
            .add(egui::DragValue::new(n).range(1.0..=256.).suffix(" stud"))
            .changed(),
        (PropKind::Number(_), Value::Number(n)) if name == "IndirectIntensity" => ui
            .add(egui::DragValue::new(n).range(0.0..=4.).speed(0.02))
            .changed(),
        (PropKind::Number(_), Value::Number(n))
            if matches!(
                name,
                "Reflectance" | "ReflectionRoughness" | "EnvironmentSpecularScale" | "Transparency"
            ) =>
        {
            ui.add(egui::Slider::new(n, 0.0..=1.0).fixed_decimals(2))
                .changed()
        }
        (PropKind::Number(_), Value::Number(n)) => {
            let water_max = match name {
                "WaveHeight" => Some(4.),
                "WaveSpeed" => Some(5.),
                "WaveDirection" | "CurrentDirection" => Some(360.),
                "CurrentSpeed" => Some(60.),
                "UnderwaterVisibility" => Some(250.),
                "ImpactStrength" | "RippleDamping" => Some(10.),
                "WaterDrag" | "WaterDensity" => Some(20.),
                "SpreadSpeed" => Some(50.),
                "SpreadDistance" => Some(256.),
                "FoamAmount" => Some(6.),
                "RippleSpeed" => Some(60.),
                _ => None,
            };
            if let Some(max) = water_max {
                let suffix = match name {
                    "WaveDirection" | "CurrentDirection" => "°",
                    "CurrentSpeed" | "SpreadSpeed" | "RippleSpeed" => " stud/s",
                    "UnderwaterVisibility" | "SpreadDistance" => " stud",
                    "WaveSpeed" => "×",
                    _ => "",
                };
                return ui
                    .add(
                        egui::DragValue::new(n)
                            .speed(if max > 10. { 0.1 } else { 0.02 })
                            .range(
                                (if name == "UnderwaterVisibility" {
                                    1.
                                } else {
                                    0.
                                })..=max,
                            )
                            .suffix(suffix)
                            .max_decimals(2),
                    )
                    .changed();
            }
            if let Some(spec) = purna_core::schema::LAYOUT
                .slider
                .iter()
                .find(|a| a.property == name)
            {
                ui.add(
                    egui::DragValue::new(n)
                        .speed(spec.step)
                        .range(spec.min..=spec.max)
                        .clamp_existing_to_range(false),
                )
                .changed()
            } else {
                ui.add(egui::DragValue::new(n).speed(0.1)).changed()
            }
        }
        (PropKind::Text(_), Value::Text(s)) => ui.text_edit_singleline(s).changed(),
        (PropKind::Vector3(_), Value::Vector3(v))
            if matches!(name, "MinSize" | "MaxSize" | "AnchorPoint") =>
        {
            let mut changed = false;
            for (axis, prefix) in v.iter_mut().zip(["X ", "Y "]) {
                changed |= ui
                    .add(
                        egui::DragValue::new(axis)
                            .speed(if name == "AnchorPoint" { 0.01 } else { 1. })
                            .prefix(prefix),
                    )
                    .changed();
            }
            changed
        }
        (PropKind::Vector3(_), Value::Vector3(v)) => {
            let mut changed = false;
            let width = ui.available_width();
            let rotation = name == "Rotation";
            let columns = width >= 210.;
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.spacing_mut().interact_size.x = 32.;
                let layout = if columns {
                    egui::Layout::left_to_right(egui::Align::Center)
                } else {
                    egui::Layout::top_down(egui::Align::Min)
                };
                ui.with_layout(layout, |ui| {
                    for (index, axis) in v.iter_mut().enumerate() {
                        let color = [
                            Color32::from_rgb(243, 95, 90),
                            Color32::from_rgb(52, 193, 119),
                            Color32::from_rgb(79, 149, 250),
                        ][index];
                        let drag = egui::DragValue::new(axis)
                            .speed(if rotation { 0.5 } else { 0.05 })
                            .max_decimals(4)
                            .prefix(["X  ", "Y  ", "Z  "][index])
                            .suffix(if rotation { "°" } else { "" });
                        let drag = if name == "Size" {
                            drag.range(0.05..=f32::MAX)
                        } else {
                            drag
                        };
                        let response = ui.add_sized(
                            [
                                if columns {
                                    (width - 8.) / 3.
                                } else {
                                    width.clamp(52., 180.)
                                },
                                21.,
                            ],
                            drag,
                        );
                        let rect = response.rect.shrink(2.);
                        ui.painter()
                            .line_segment([rect.left_top(), rect.left_bottom()], (2., color));
                        changed |= response.changed();
                    }
                });
            });
            changed
        }
        (PropKind::Color3(_), Value::Color3(c)) => ui.color_edit_button_rgb(c).changed(),
        (PropKind::UDim2(_) | PropKind::UDim(_), Value::UDim2(v)) => {
            let shown = if matches!(kind, PropKind::UDim(_)) {
                2
            } else {
                4
            };
            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                for (i, part) in v.iter_mut().take(shown).enumerate() {
                    let drag = egui::DragValue::new(part)
                        .speed(if i % 2 == 0 { 0.01 } else { 1. })
                        .prefix(["X Scale ", "X px ", "Y Scale ", "Y px "][i]);
                    changed |= ui.add(drag).changed();
                }
            });
            changed
        }
        (PropKind::Enum(options, _), Value::Enum(i)) => {
            let mut changed = false;
            egui::ComboBox::from_id_salt(name)
                .width(ui.available_width().clamp(65., 165.))
                .selected_text(options.get(*i).copied().unwrap_or("?"))
                .show_ui(ui, |ui| {
                    for (idx, opt) in options.iter().enumerate() {
                        changed |= ui.selectable_value(i, idx, *opt).changed();
                    }
                });
            changed
        }
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insert_groups_include_teams_and_exact_search_wins() {
        assert_eq!(groups(&options(C::Teams, "Team")), ["Teams"]);
        assert_eq!(options(C::Workspace, "Part").first(), Some(&C::Part));
        assert_eq!(
            options(C::TextLabel, "UITextSizeConstraint"),
            [C::UITextSizeConstraint]
        );
        assert!(options(C::Frame, "UITextSizeConstraint").is_empty());
    }
    #[test]
    fn insert_filters_and_orders() {
        assert_eq!(
            options(C::ServerScriptService, "sc"),
            [C::Script, C::LocalScript, C::ModuleScript]
        );
        assert!(options(C::Camera, "").is_empty());
        let all = options(C::Workspace, "");
        assert!(all[3..].windows(2).all(|w| w[0].name() < w[1].name()));
    }
    #[test]
    fn child_names_are_scoped() -> Result<()> {
        let mut e = Editor::default();
        let p = e.model.service(C::ServerStorage);
        e.add(p, C::Folder)?;
        e.add(p, C::Folder)?;
        assert_eq!(e.model.child(p, "Folder2"), e.selection);
        assert!(e.session.dirty);
        Ok(())
    }
    #[test]
    fn opens_existing_avatar_once() {
        let mut e = Editor::default();
        let mut dock = layout();
        for _ in 0..2 {
            e.open_starter("Avatar");
            e.sync_tabs(&mut dock);
        }
        assert_eq!(dock.iter_all_tabs().count(), 5);
        assert!(
            matches!(e.model.property(e.selection.unwrap(),"Source"),Some(Value::Text(s)) if s.contains("LowerTorso"))
        );
        assert!(!e.session.dirty);
    }
    #[test]
    fn warn_dedup_preserves_context() {
        let mut p = Panes::default();
        for context in ["Server", "Server", "Client"] {
            p.push(context, 2, "notice".into())
        }
        assert_eq!(p.log.len(), 2);
    }
}
#[cfg(test)]
mod interactions {
    use super::*;
    fn input(
        ctx: &egui::Context,
        editor: &mut Editor,
        dock: &mut DockState<Panel>,
        events: Vec<egui::Event>,
    ) {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440., 810.),
                )),
                events,
                ..Default::default()
            },
            |ctx| editor.frame(ctx, dock),
        );
    }
    fn enter() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }
    #[test]
    fn insert_window_does_not_shrink_over_many_frames() {
        let mut e = Editor::default();
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        e.insert_at(e.model.service(C::Workspace), egui::pos2(1175., 680.));
        for tick in 0..24 {
            if tick == 8 {
                e.panes.search = "MeshPart".to_owned();
            }
            if tick == 16 {
                e.panes.search.clear();
            }
            input(&ctx, &mut e, &mut dock, vec![]);
            if tick > 2 {
                let rect = ctx
                    .memory(|m| m.area_rect(egui::Id::new("Insert Object")))
                    .unwrap();
                assert!(
                    rect.width() >= 275. && rect.height() >= 360.,
                    "frame {tick}: {rect:?}"
                );
            }
        }
    }
    #[test]
    fn insert_by_keyboard_then_rename() -> Result<()> {
        let mut e = Editor::default();
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        let parent = e.model.service(C::ServerScriptService);
        e.insert_at(parent, egui::pos2(1175., 350.));
        for _ in 0..3 {
            input(&ctx, &mut e, &mut dock, vec![])
        }
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("module".into())],
        );
        assert_eq!(e.panes.search, "module");
        input(&ctx, &mut e, &mut dock, vec![enter()]);
        let id = e.selection.ok_or("missing child")?;
        assert_eq!(e.model.class(id), Some(C::ModuleScript));
        assert_eq!(e.model.parent(id), Some(parent));
        assert!(e.panes.rename.is_some());
        input(&ctx, &mut e, &mut dock, vec![]);
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("Test".into()), enter()],
        );
        assert!(e.model.name(id).is_some_and(|name| name.contains("Test")));
        Ok(())
    }
    #[test]
    fn script_input_persists_without_output_spam() -> Result<()> {
        let mut e = Editor::default();
        let mut dock = layout();
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        e.open_starter("Avatar");
        let id = e.selection.ok_or("Avatar")?;
        assert_eq!(e.model.class(id), Some(C::ModuleScript));
        for _ in 0..3 {
            input(&ctx, &mut e, &mut dock, vec![])
        }
        let pos = egui::pos2(85., 235.);
        for pressed in [true, false] {
            input(
                &ctx,
                &mut e,
                &mut dock,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        input(
            &ctx,
            &mut e,
            &mut dock,
            vec![egui::Event::Text("@@@".into())],
        );
        assert!(e.session.dirty);
        input(&ctx, &mut e, &mut dock, vec![]);
        assert_eq!(
            e.panes
                .log
                .iter()
                .filter(|entry| entry.3.starts_with("Avatar:1 "))
                .count(),
            0
        );
        let mut restored = Editor {
            model: DataModel::from_purna(&e.model.to_purna()?)?,
            ..Default::default()
        };
        restored.open_starter("Avatar");
        assert!(
            matches!(restored.model.property(restored.selection.ok_or("script missing")?,"Source"),Some(Value::Text(s)) if s.contains("@@@"))
        );
        Ok(())
    }

    /// Regression: a fresh scene has tree revision 0, which equalled the default
    /// cache key, so the Explorer never built its rows and looked empty.
    #[test]
    fn explorer_lists_services_on_first_frame() {
        let ctx = egui::Context::default();
        theme::apply(&ctx, false);
        let mut editor = Editor::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300., 500.),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| editor.explorer(ui));
        });
        assert!(!editor.panes.rows.is_empty(), "Explorer built no rows");
        let ws = editor.model.service(C::Workspace);
        assert!(editor.panes.rows.iter().any(|r| r.0 == ws));
    }
}

#[test]
fn insert_popup_stays_sized_at_bottom_right() {
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 620.));
    let rect = insert_rect(screen, egui::pos2(888., 612.));
    assert!(screen.contains_rect(rect));
    assert_eq!(rect.size(), egui::vec2(286., 374.));
    assert_eq!(rect, insert_rect(screen, rect.min));
}
