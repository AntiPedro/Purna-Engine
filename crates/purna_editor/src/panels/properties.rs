// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
mod curves;
mod metadata;
fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ı' { 'i' } else { c })
        .collect()
}
fn search_hit(query: &str, key: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if query.contains("++") {
        return key.contains(query);
    }
    let q = normalized(query);
    if q.is_empty() {
        return key.contains(query);
    }
    normalized(key).contains(&q) || normalized(tr(key)).contains(&q)
}
fn group_priority(class: C, group: &str) -> (u8, usize) {
    let rank = match (class, group) {
        (C::Water, "Water") => 0,
        (c, "Transform") if c.is_base_part() => 1,
        (c, "Appearance") if c.is_base_part() => 2,
        (c, "Physics") if c.is_base_part() => 3,
        _ => 4,
    };
    (
        rank,
        purna_core::schema::LAYOUT
            .category_order
            .iter()
            .position(|name| name == group)
            .unwrap_or(usize::MAX),
    )
}
#[test]
fn water_controls_come_before_generic_properties() {
    assert!(group_priority(C::Water, "Water") < group_priority(C::Water, "Data"));
    assert!(group_priority(C::Part, "Transform") < group_priority(C::Part, "Behavior"));
}
fn category_of(p: &purna_core::PropDef) -> &'static str {
    if matches!(
        p.name,
        "CanCollide" | "CanQuery" | "CanTouch" | "CollisionGroup"
    ) {
        return "Collision";
    }
    if p.name == "Anchored" {
        return "Physics";
    }
    purna_core::schema::LAYOUT
        .category_override
        .get(p.name)
        .map_or(p.category, String::as_str)
}
fn modified(m: &DataModel, id: InstanceId, key: &str) -> bool {
    m.class(id)
        .and_then(|c| c.properties().find(|d| d.name == key))
        .is_some_and(|def| {
            m.property(id, key)
                .is_some_and(|v| *v != def.default_value())
        })
}

fn compatible(a: &PropKind, b: &PropKind) -> bool {
    match (a, b) {
        (PropKind::Enum(left, _), PropKind::Enum(right, _)) => left == right,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}
fn reference_picker(ui: &mut Ui, m: &DataModel, key: &str, kind: &str, path: &mut String) -> bool {
    let mut changed = false;
    let current = m.resolve_path(path);
    let title = if path.is_empty() {
        "None"
    } else {
        current.and_then(|id| m.name(id)).unwrap_or("Missing")
    };
    egui::ComboBox::from_id_salt(("reference", key))
        .selected_text(title)
        .width(ui.available_width().clamp(72., 190.))
        .show_ui(ui, |ui| {
            if ui.selectable_label(path.is_empty(), "None").clicked() {
                path.clear();
                changed = true;
            }
            let mut stack = vec![m.root()];
            while let Some(id) = stack.pop() {
                stack.extend(m.children(id).iter().rev().copied());
                if !m.class(id).is_some_and(|c| {
                    if kind.is_empty() {
                        c.is_base_part()
                    } else {
                        c.name() == kind
                    }
                }) {
                    continue;
                }
                let Some(candidate) = m.path_of(id) else {
                    continue;
                };
                let selected = current == Some(id);
                if ui
                    .add_enabled(
                        m.resolve_path(&candidate) == Some(id),
                        egui::SelectableLabel::new(selected, candidate.as_str()),
                    )
                    .clicked()
                {
                    *path = candidate;
                    changed = true;
                }
            }
        });
    if !path.is_empty() {
        ui.add(egui::Label::new(RichText::new(path.as_str()).weak()).truncate())
            .on_hover_text(path.as_str());
    }
    changed
}
impl Editor {
    fn reset_axis(
        &mut self,
        id: InstanceId,
        key: &str,
        axis: usize,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut next = self.model.clone();
        for &target in self.history.extra.iter().chain(std::iter::once(&id)) {
            if let (Some(Value::Vector3(mut v)), Some(Value::Vector3(defaults))) = (
                next.property(target, key).cloned(),
                next.class(target)
                    .and_then(|c| c.properties().find(|p| p.name == key))
                    .map(|p| p.default_value()),
            ) {
                v[axis] = defaults[axis];
                next.set_property(target, key, Value::Vector3(v))?;
            }
        }
        self.model = next;
        Ok(())
    }
    fn reset_selection(
        &mut self,
        id: InstanceId,
        key: &str,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut next = self.model.clone();
        for &target in self.history.extra.iter().chain(std::iter::once(&id)) {
            if let Some(def) = next
                .class(target)
                .and_then(|c| c.properties().find(|p| p.name == key))
            {
                next.set_property(target, key, def.default_value())?;
            }
        }
        self.model = next;
        Ok(())
    }

    fn edit_selection(
        &mut self,
        id: InstanceId,
        key: &str,
        value: Value,
    ) -> std::result::Result<(), purna_core::CoreError> {
        if self.history.extra.is_empty() {
            return self.model.set_property(id, key, value);
        }
        let mut next = self.model.clone();
        for &target in self.history.extra.iter().chain(std::iter::once(&id)) {
            next.set_property(target, key, value.clone())?;
        }
        self.model = next;
        Ok(())
    }
    fn edit_components(
        &mut self,
        id: InstanceId,
        key: &str,
        old: &Value,
        value: Value,
    ) -> std::result::Result<(), purna_core::CoreError> {
        if self.history.extra.is_empty() {
            return self.edit_selection(id, key, value);
        }
        let mut next = self.model.clone();
        for &target in self.history.extra.iter().chain(std::iter::once(&id)) {
            let updated = match (old, &value, next.property(target, key)) {
                (Value::Vector3(a), Value::Vector3(b), Some(Value::Vector3(v))) => Value::Vector3(
                    std::array::from_fn(|i| if a[i] == b[i] { v[i] } else { b[i] }),
                ),
                (Value::UDim2(a), Value::UDim2(b), Some(Value::UDim2(v))) => Value::UDim2(
                    std::array::from_fn(|i| if a[i] == b[i] { v[i] } else { b[i] }),
                ),
                _ => value.clone(),
            };
            next.set_property(target, key, updated)?;
        }
        self.model = next;
        Ok(())
    }
    fn camera_track(&mut self, cam: InstanceId) -> Result<()> {
        if let Some(track) = self
            .model
            .children(cam)
            .iter()
            .copied()
            .find(|&k| self.model.class(k) == Some(C::KeyframeSequence))
        {
            self.select(Some(track), false);
            self.panes.reveal = Some(track);
            Ok(())
        } else {
            self.add(cam, C::KeyframeSequence)
        }
    }
    fn quality(
        &mut self,
        id: InstanceId,
        level: usize,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut m = self.model.clone();
        for (key, v) in [
            ("ShadowQuality", Value::Enum(level)),
            ("ReflectionsEnabled", Value::Bool(level > 0)),
            ("AmbientOcclusion", Value::Bool(level == 2)),
            ("IndirectLighting", Value::Bool(level == 2)),
            ("IndirectSamples", Value::Number([1., 1., 5.][level])),
            ("LevelOfDetail", Value::Bool(true)),
            ("ReflectionSamples", Value::Number([1., 3., 7.][level])),
        ] {
            m.set_property(id, key, v)?;
        }
        self.model = m;
        Ok(())
    }
    fn apply_finish(
        &mut self,
        id: InstanceId,
        strength: f64,
        roughness: f64,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut next = self.model.clone();
        for &target in self.history.extra.iter().chain(std::iter::once(&id)) {
            next.set_property(target, "Reflectance", Value::Number(strength))?;
            next.set_property(target, "ReflectionRoughness", Value::Number(roughness))?;
        }
        self.model = next;
        Ok(())
    }
    fn finish_controls(&mut self, ui: &mut Ui, id: InstanceId) {
        ui.horizontal_wrapped(|ui| {
            for (label, strength, roughness) in [
                ("Matte", 0., 1.),
                ("Satin", 0.25, 0.65),
                ("Polished", 0.8, 0.15),
                ("Mirror", 0.96, 0.04),
            ] {
                let active = self
                    .history
                    .extra
                    .iter()
                    .chain(std::iter::once(&id))
                    .all(|&target| {
                        self.model.property(target, "Reflectance") == Some(&Value::Number(strength))
                            && self.model.property(target, "ReflectionRoughness")
                                == Some(&Value::Number(roughness))
                    });
                if ui
                    .selectable_label(active, tr(label))
                    .on_hover_text(format!(
                        "{} {:.0}%  /  {} {:.0}%",
                        tr("Reflectance"),
                        strength * 100.,
                        tr("ReflectionRoughness"),
                        roughness * 100.
                    ))
                    .clicked()
                {
                    let r = self.apply_finish(id, strength, roughness);
                    self.changed(r);
                }
            }
        });
        ui.separator();
    }
    fn capture_pose(
        &mut self,
        seq: InstanceId,
        part: InstanceId,
        time: f64,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut m = self.model.clone();
        let existing = m
            .children(seq)
            .iter()
            .copied()
            .find(|&k| m.property(k, "Time") == Some(&Value::Number(time)));
        let key = if let Some(k) = existing {
            k
        } else {
            let k = m.create(C::Keyframe, seq)?;
            m.set_property(k, "Time", Value::Number(time))?;
            m.set_name(k, &format!("Key {time:.3}"))?;
            k
        };
        let camera = m.class(part) == Some(C::Camera);
        if camera {
            use purna_renderer::glam::{EulerRot, Quat};
            let view = self.viewport.camera;
            let dir = view.forward();
            let rot = Quat::from_rotation_y(dir.x.atan2(dir.z) - std::f32::consts::PI)
                * Quat::from_rotation_x(dir.y.clamp(-1., 1.).asin());
            let (x, y, z) = rot.to_euler(EulerRot::XYZ);
            m.set_property(part, "ScriptControlled", Value::Bool(true))?;
            m.set_property(part, "Position", Value::Vector3(view.eye.to_array()))?;
            m.set_property(
                part,
                "Rotation",
                Value::Vector3([x, y, z].map(f32::to_degrees)),
            )?;
            let lens = if let Some(id) = m.children(key).iter().copied().find(|&k| {
                m.class(k) == Some(C::NumberPose)
                    && m.property(k, "Channel") == Some(&Value::Enum(3))
                    && m.property(k, "Time") == Some(&Value::Number(0.))
            }) {
                id
            } else {
                let id = m.create(C::NumberPose, key)?;
                m.set_property(id, "Channel", Value::Enum(3))?;
                m.set_name(id, "FieldOfView")?;
                id
            };
            let fov = m
                .property(part, "FieldOfView")
                .cloned()
                .unwrap_or(Value::Number(70.));
            m.set_property(lens, "Value", fov)?;
        }
        for (index, property) in ["Position", "Rotation", "Size"].into_iter().enumerate() {
            let Some(value) = m.property(part, property).cloned() else {
                continue;
            };
            let existing = m.children(key).iter().copied().find(|&k| {
                m.class(k) == Some(C::Pose)
                    && m.property(k, "Channel") == Some(&Value::Enum(index))
                    && m.property(k, "Time") == Some(&Value::Number(0.))
            });
            let pose = if let Some(p) = existing {
                p
            } else {
                let p = m.create(C::Pose, key)?;
                m.set_name(p, property)?;
                m.set_property(p, "Channel", Value::Enum(index))?;
                p
            };
            m.set_property(pose, "Vector", value)?;
        }
        self.model = m;
        Ok(())
    }
    fn apply_pose(
        &mut self,
        seq: InstanceId,
        part: InstanceId,
        time: f64,
    ) -> std::result::Result<(), purna_core::CoreError> {
        let mut m = self.model.clone();
        for (key, value) in purna_script::sample_timeline(&m, seq, time) {
            if m.property(part, key).is_some() {
                m.set_property(part, key, value)?;
            }
        }
        if m.class(part) == Some(C::Camera) {
            self.viewport.camera.follow(&m);
        }
        self.model = m;
        Ok(())
    }
    fn place_key(
        &mut self,
        seq: InstanceId,
        key: InstanceId,
        time: f64,
        copy: bool,
    ) -> std::result::Result<bool, purna_core::CoreError> {
        let occupied=self.model.children(seq).iter().any(|&k| {
            matches!(self.model.property(k, "Time"),Some(Value::Number(t)) if (*t-time).abs()<1e-6)
        });
        if self.model.parent(key) != Some(seq)
            || self.model.class(key) != Some(C::Keyframe)
            || self.model.locked(key)
            || self.model.locked(seq)
            || occupied
        {
            return Ok(false);
        }
        let mut m = self.model.clone();
        let target = if copy {
            let id = m.clone_tree(key)?;
            m.reparent(id, seq)?;
            id
        } else {
            key
        };
        m.set_property(target, "Time", Value::Number(time))?;
        if m.name(target)
            .is_some_and(|s| s.starts_with("Key ") && s[4..].parse::<f64>().is_ok())
        {
            m.set_name(target, &format!("Key {time:.3}"))?;
        }
        self.model = m;
        Ok(true)
    }
    fn pose_controls(&mut self, ui: &mut Ui, seq: InstanceId, sequence: bool) {
        let Some(part) = self.model.parent(seq) else {
            return;
        };
        let Some(Value::Number(duration)) = self.model.property(seq, "Duration") else {
            return;
        };
        let duration = duration.clamp(0.001, 86400.);
        let cursor = ui.make_persistent_id(("pose_time", seq));
        let mut time = ui
            .data(|d| d.get_temp::<f64>(cursor))
            .unwrap_or_default()
            .clamp(0., duration);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            kit::caption(ui, tr("Pose editor"));
            ui.add(
                egui::Slider::new(&mut time, 0.0..=duration)
                    .suffix(" s")
                    .fixed_decimals(3),
            );
            if sequence {
                let pick = cursor.with("source");
                let mut selected = ui
                    .data(|d| d.get_temp::<InstanceId>(pick))
                    .filter(|&key| self.model.parent(key) == Some(seq));
                let mut keys: Vec<_> = self
                    .model
                    .children(seq)
                    .iter()
                    .filter_map(|&k| match self.model.property(k, "Time") {
                        Some(Value::Number(t)) => Some((k, *t)),
                        _ => None,
                    })
                    .collect();
                keys.sort_by(|a, b| a.1.total_cmp(&b.1));
                ui.horizontal_wrapped(|ui| {
                    for (key, at) in keys {
                        if ui
                            .selectable_label(selected == Some(key), format!("{at:.3}"))
                            .clicked()
                        {
                            time = at.clamp(0., duration);
                            selected = Some(key);
                            ui.data_mut(|d| d.insert_temp(pick, key));
                        }
                    }
                });
                if let Some(key) = selected {
                    ui.horizontal_wrapped(|ui| {
                        for (label, copy) in [("Move key here", false), ("Copy key here", true)] {
                            if ui.button(tr(label)).clicked() {
                                match self.place_key(seq, key, time, copy) {
                                    Ok(true) => self.session.dirty = true,
                                    Ok(false) => self.panes.info(tr("Key locked or time occupied")),
                                    Err(e) => self.panes.error(e.to_string()),
                                }
                            }
                        }
                    });
                }
            }
            ui.data_mut(|d| d.insert_temp(cursor, time));
            ui.horizontal_wrapped(|ui| {
                if sequence
                    && ui
                        .button(tr(if self.model.class(part) == Some(C::Camera) {
                            "Record viewport camera"
                        } else {
                            "Record transform"
                        }))
                        .clicked()
                {
                    let result = self.capture_pose(seq, part, time);
                    self.changed(result);
                }
                if !self.model.children(seq).is_empty() && ui.button(tr("Apply pose")).clicked() {
                    let result = self.apply_pose(seq, part, time);
                    self.changed(result);
                }
            });
        });
    }
    /// Writes a preview-only animation property; Play clears these again.
    fn preview_text(&mut self, id: InstanceId, key: &str, value: String) {
        if !self.panes.previews.contains(&id) {
            self.panes.previews.push(id);
        }
        let r = self.model.set_property(id, key, Value::Text(value));
        self.changed(r);
    }
    fn blend_controls(
        &mut self,
        ui: &mut Ui,
        id: InstanceId,
        rig: &purna_core::asset::Rig,
        base: &str,
        time: f32,
        moved: bool,
    ) {
        let layers = match self.model.property(id, "AnimationLayers") {
            Some(Value::Text(text)) => purna_core::anim::parse_layers(text),
            _ => vec![],
        };
        let (mut other, mut mix) = layers
            .get(1)
            .map_or((String::new(), 0.5), |l| (l.clip.clone(), l.weight));
        let mut changed = moved && !layers.is_empty();
        egui::ComboBox::from_id_salt(("blend clip", id))
            .selected_text(if other.is_empty() {
                "No blend"
            } else {
                other.as_str()
            })
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut other, String::new(), "No blend")
                    .changed();
                for clip in &rig.clips {
                    changed |= ui
                        .selectable_value(&mut other, clip.name.clone(), &clip.name)
                        .changed();
                }
            });
        if !other.is_empty() {
            changed |= ui
                .add(egui::Slider::new(&mut mix, 0.0..=1.0).text("Blend weight"))
                .changed();
        }
        if changed {
            let layers = purna_core::anim::preview_blend(base, &other, mix, time);
            let text = purna_core::anim::format_layers(&layers);
            self.preview_text(id, "AnimationLayers", text);
        }
    }
    fn ik_controls(&mut self, ui: &mut Ui, id: InstanceId, rig: &purna_core::asset::Rig) {
        let current = match self.model.property(id, "AnimationIK") {
            Some(Value::Text(text)) => purna_core::anim::parse_ik(text).into_iter().next(),
            _ => None,
        };
        let mut enabled = current.is_some();
        let mut changed = ui.checkbox(&mut enabled, "IK preview").changed();
        let mut goal = current.unwrap_or_else(|| {
            let target = match self.model.property(id, "Position") {
                Some(Value::Vector3(p)) => *p,
                _ => [0.; 3],
            };
            purna_core::anim::IkGoal {
                bone: rig
                    .nodes
                    .last()
                    .map_or_else(String::new, |n| n.name.clone()),
                target,
                weight: 1.,
            }
        });
        if enabled {
            egui::ComboBox::from_id_salt(("ik bone", id))
                .selected_text(goal.bone.as_str())
                .show_ui(ui, |ui| {
                    for node in rig.nodes.iter().filter(|n| !n.name.is_empty()) {
                        changed |= ui
                            .selectable_value(&mut goal.bone, node.name.clone(), &node.name)
                            .changed();
                    }
                });
            ui.horizontal(|ui| {
                ui.weak("Target");
                for axis in &mut goal.target {
                    changed |= ui.add(egui::DragValue::new(axis).speed(0.05)).changed();
                }
            });
            changed |= ui
                .add(egui::Slider::new(&mut goal.weight, 0.0..=1.0).text("IK weight"))
                .changed();
        }
        if changed {
            let goals: Vec<_> = enabled.then_some(goal).into_iter().collect();
            let text = purna_core::anim::format_ik(&goals);
            self.preview_text(id, "AnimationIK", text);
        }
    }
    fn clip_controls(&mut self, ui: &mut Ui, id: InstanceId) {
        let Some(asset) = self.model.asset(id).cloned() else {
            return;
        };
        let Some(rig) = asset.rig.as_ref().filter(|r| !r.clips.is_empty()) else {
            return;
        };
        let Some(Value::Text(mut name)) = self.model.property(id, "AnimationClip").cloned() else {
            return;
        };
        let mut time = match self.model.property(id, "AnimationTime") {
            Some(Value::Number(t)) => *t,
            _ => 0.,
        };
        let old = name.clone();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            kit::caption(ui, "Animation preview");
            egui::ComboBox::from_id_salt(("clip", id))
                .selected_text(if name.is_empty() {
                    "Rest pose"
                } else {
                    name.as_str()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut name, String::new(), "Rest pose");
                    for clip in &rig.clips {
                        ui.selectable_value(
                            &mut name,
                            clip.name.clone(),
                            format!("{} · {:.2} s", clip.name, clip.duration),
                        );
                    }
                });
            if name != old {
                time = 0.;
                let r = self
                    .model
                    .set_property(id, "AnimationClip", Value::Text(name.clone()));
                self.changed(r);
            }
            let mut changed = name != old;
            if let Some(clip) = rig.clip(&name) {
                let duration = f64::from(clip.duration);
                changed |= ui
                    .add(
                        egui::Slider::new(&mut time, 0.0..=duration)
                            .suffix(" s")
                            .fixed_decimals(2),
                    )
                    .changed();
                ui.horizontal_wrapped(|ui| {
                    for (label, at) in
                        [("Start", 0.), ("Middle", duration * 0.5), ("End", duration)]
                    {
                        if ui.small_button(label).clicked() {
                            time = at;
                            changed = true
                        }
                    }
                });
                ui.weak("Drag to pose. Negative speed plays backward from the chosen time.");
            }
            if changed {
                let r = self
                    .model
                    .set_property(id, "AnimationTime", Value::Number(time));
                self.changed(r);
            }
            if !name.is_empty() {
                self.blend_controls(ui, id, rig, &name, time as f32, changed);
            } else if changed {
                self.preview_text(id, "AnimationLayers", String::new());
            }
            self.ik_controls(ui, id, rig);
        });
    }
    pub(crate) fn properties(&mut self, ui: &mut Ui) {
        let filter = kit::search_field(
            ui,
            &mut self.panes.prop,
            tr("Filter Properties (Ctrl+Shift+P)"),
        );
        ui.add_space(4.);
        if std::mem::take(&mut self.bar.focus) {
            filter.request_focus()
        }
        let Some(id) = self.selection else {
            ui.add_space(18.);
            ui.vertical_centered(|ui| {
                ui.weak(tr("Select an object in Explorer or the viewport."));
            });
            return;
        };
        let Some(class) = self.model.class(id) else {
            return;
        };
        let multiple = !self.history.extra.is_empty();
        ui.horizontal(|ui| {
            ui.add(icon(ui, class.name(), 18.));
            if multiple {
                ui.label(format!(
                    "{} · {}",
                    self.history.extra.len() + 1,
                    tr("Shared properties")
                ));
            } else {
                let name = self.model.name(id).unwrap_or_default();
                ui.add(egui::Label::new(RichText::new(name).font(theme::font_sb(13.))).truncate())
                    .on_hover_text(name);
            }
        });
        ui.separator();
        if !multiple
            && self.play.is_none()
            && matches!(class, C::ParticleEmitter | C::Fire | C::Smoke | C::Sparkles)
        {
            ui.horizontal_wrapped(|ui| {
                let mut show = !self.panes.hide_effect_preview;
                if kit::switch(ui, &mut show).changed() {
                    self.panes.hide_effect_preview = !show;
                }
                ui.label("Preview effect");
                if self.model.property(id, "Enabled") == Some(&Value::Bool(false)) {
                    ui.weak("Disabled");
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (index, label) in ["All", "Modified", "Pinned"].iter().enumerate() {
                ui.selectable_value(&mut self.panes.prop_mode, index, tr(label));
            }
            if !self.panes.prop.is_empty() && ui.small_button("×").clicked() {
                self.panes.prop.clear();
            }
        });
        let q = self.panes.prop.trim().to_owned();
        let matches = |key: &str| search_hit(&q, key);
        let all = self.panes.prop_mode == 0 || !q.is_empty();
        let layout = &*purna_core::schema::LAYOUT;
        let mut groups = Vec::new();
        if all
            && !multiple
            && (matches("Data") || matches("Name") || matches("Parent") || matches("ClassName"))
        {
            groups.push(("Data", Vec::new()));
        }
        for p in class.properties() {
            if layout.hidden.iter().any(|k| k == p.name) {
                continue;
            }
            let category = category_of(p);
            if !matches(p.name) && !matches(category) {
                continue;
            }
            if !all {
                if self.panes.prop_mode == 1
                    && !self
                        .history
                        .extra
                        .iter()
                        .chain(std::iter::once(&id))
                        .any(|&i| modified(&self.model, i, p.name))
                {
                    continue;
                }
                if self.panes.prop_mode == 2 && !self.panes.pins.contains(p.name) {
                    continue;
                }
            }
            if !self.history.extra.iter().all(|&other| {
                self.model.class(other).is_some_and(|c| {
                    c.properties().any(|d| {
                        d.name == p.name
                            && compatible(&d.kind, &p.kind)
                            && purna_script::reference_target(c, p.name)
                                == purna_script::reference_target(class, p.name)
                    })
                })
            }) {
                continue;
            }
            if let Some((_, props)) = groups.iter_mut().find(|(name, _)| *name == category) {
                props.push(p);
            } else {
                groups.push((category, vec![p]));
            }
        }
        groups.sort_by_key(|(name, _)| group_priority(class, name));
        let tools = all && q.is_empty();
        if !multiple
            && script(class)
            && all
            && (matches("Source") || matches("C++"))
            && ui.button(tr("Open C++ editor")).clicked()
        {
            self.panes.script(id);
        }
        let meta_hit = all
            && !multiple
            && (matches("Attributes")
                || matches("Tags")
                || self
                    .model
                    .attributes(id)
                    .is_ok_and(|a| a.keys().any(|k| matches(k)))
                || self
                    .model
                    .tags(id)
                    .is_ok_and(|a| a.iter().any(|k| matches(k)))
                || script(class) && (matches("Source") || matches("C++")));
        if groups.is_empty() && !meta_hit {
            ui.weak(tr(if !all && self.panes.prop_mode == 2 {
                "Right-click a property to pin it"
            } else {
                "No matching properties"
            }));
        }
        ScrollArea::vertical()
            .id_salt((id, self.panes.prop_mode, q.is_empty()))
            .show(ui, |ui| {
                if tools
                    && class == C::Camera
                    && !multiple
                    && self.play.is_none()
                    && ui.button(tr("Camera animation")).clicked()
                {
                    let r = self.camera_track(id);
                    self.result(r);
                    return;
                }
                if self.play.is_none()
                    && self.compiling.is_none()
                    && (q.is_empty()
                        || [
                            "TextureId",
                            "Texture",
                            "MeshPart",
                            "Assign model",
                            "Apply texture",
                            "ColorMap",
                            "Doku",
                            "Model ata",
                        ]
                        .iter()
                        .any(|key| matches(key)))
                {
                    self.media_controls(ui, id, class, multiple);
                }
                if tools && class == C::Water && !multiple {
                    ui.checkbox(&mut self.viewport.flow_overlay, tr("Show flow arrows"));
                    if purna_core::gui::flag(&self.model, id, "TerrainFlow", false)
                        && (!purna_core::gui::flag(&self.model, id, "Anchored", false)
                            || purna_core::gui::vector(&self.model, id, "Rotation") != [0.; 3])
                    {
                        ui.weak(tr("Flow needs a horizontal anchored source"));
                    }
                }
                if tools
                    && class == C::Water
                    && !multiple
                    && !self.model.locked(id)
                    && self.play.is_none()
                {
                    ui.checkbox(
                        &mut self.viewport.ocean_preview,
                        tr("Detailed water in Edit"),
                    );
                    if ui.button(tr("Place on ground away from spawn")).clicked() {
                        let result = self.viewport.camera.place(&mut self.model, id, None);
                        self.changed(result);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Downhill")).clicked() {
                            for (name, value) in [
                                ("TerrainFlow", Value::Bool(true)),
                                ("Anchored", Value::Bool(true)),
                                ("SpreadSpeed", Value::Number(6.)),
                                ("SpreadDistance", Value::Number(28.)),
                                ("WaveHeight", Value::Number(0.18)),
                                ("CurrentSpeed", Value::Number(0.)),
                            ] {
                                let r = self.edit_selection(id, name, value);
                                self.changed(r);
                            }
                        }
                        for (label, height, foam, speed, drag, spread, current, visibility) in [
                            ("Pool", 0.08, 0.4, 7., 2., 0., 0., 90.),
                            ("Lake", 0.55, 0.8, 11., 1., 1., 0., 26.),
                            ("River", 0.35, 1., 12., 1.5, 0., 5.5, 14.),
                            ("Ocean", 1.5, 1.8, 18., 0.85, 2., 0.6, 22.),
                        ] {
                            if ui.button(tr(label)).clicked() {
                                let r = self.edit_selection(id, "TerrainFlow", Value::Bool(false));
                                self.changed(r);
                                for (key, n) in [
                                    ("WaveHeight", height),
                                    ("FoamAmount", foam),
                                    ("RippleSpeed", speed),
                                    ("WaterDrag", drag),
                                    ("SpreadSpeed", spread),
                                    ("CurrentSpeed", current),
                                    ("UnderwaterVisibility", visibility),
                                ] {
                                    let r = self.edit_selection(id, key, Value::Number(n));
                                    self.changed(r);
                                }
                            }
                        }
                    });
                }
                if tools && class == C::Lighting && !multiple {
                    kit::caption(ui, tr("Graphics quality"));
                    ui.horizontal_wrapped(|ui| {
                        for (level, label) in ["Fast", "Balanced", "High"].iter().enumerate() {
                            if ui.button(tr(label)).clicked() {
                                let r = self.quality(id, level);
                                self.changed(r);
                            }
                        }
                    });
                }
                if class == C::ParticleEmitter
                    && !multiple
                    && self.play.is_none()
                    && !self.model.locked(id)
                    && tools
                {
                    self.particle_curves(ui, id);
                }
                if tools
                    && class.is_base_part()
                    && self
                        .history
                        .extra
                        .iter()
                        .all(|&other| self.model.class(other).is_some_and(C::is_base_part))
                {
                    ui.collapsing(tr("Surface finish"), |ui| self.finish_controls(ui, id));
                }
                if matches!(class, C::KeyframeSequence | C::CurveAnimation)
                    && !multiple
                    && tools
                    && self.play.is_none()
                {
                    self.pose_controls(ui, id, class == C::KeyframeSequence);
                }
                if class == C::MeshPart && !multiple && tools {
                    self.clip_controls(ui, id);
                }
                ui.spacing_mut().item_spacing.y = 2.;
                for (group, mut props) in groups {
                    props.sort_by_key(|p| {
                        layout
                            .priority
                            .iter()
                            .position(|k| k == p.name)
                            .unwrap_or(usize::MAX)
                    });
                    egui::CollapsingHeader::new(
                        RichText::new(tr(group))
                            .font(theme::font_sb(12.5))
                            .color(theme::pal().fg),
                    )
                    .default_open(
                        !q.is_empty()
                            || (group != "Permissions"
                                && !layout.collapsed.iter().any(|k| k == group)),
                    )
                    .open((!q.is_empty() || !all).then_some(true))
                    .id_salt((id, group, tools))
                    .show(ui, |ui| {
                        let width = ui.available_width();
                        ui.spacing_mut().text_edit_width = (width * 0.5).clamp(54., 160.);
                        ui.spacing_mut().slider_width = (width * 0.5 - 46.).clamp(38., 112.);
                        ui.spacing_mut().interact_size.x = 32.;
                        egui::Grid::new((id, group))
                            .min_col_width((width * 0.33).clamp(44., 84.))
                            .max_col_width((width * 0.55).max(74.))
                            .spacing([10., 6.])
                            .striped(true)
                            .show(ui, |ui| {
                                if group == "Data" && !multiple && all {
                                    if matches("Name") || matches("Data") {
                                        ui.label(tr("Name"));
                                        let mut name =
                                            self.model.name(id).unwrap_or_default().to_owned();
                                        if ui.text_edit_singleline(&mut name).changed() {
                                            let r = rename(&mut self.model, id, &name);
                                            self.changed(r)
                                        }
                                        ui.end_row();
                                    }
                                    if matches("Parent") || matches("Data") {
                                        if let Some(parent) = self.model.parent(id) {
                                            ui.label(tr("Parent"));
                                            let name = self
                                                .model
                                                .name(parent)
                                                .unwrap_or_default()
                                                .to_owned();
                                            if ui
                                                .link(name)
                                                .on_hover_text(
                                                    self.model.path_of(parent).unwrap_or_default(),
                                                )
                                                .clicked()
                                            {
                                                self.select(Some(parent), false);
                                                self.panes.reveal = Some(parent);
                                            }
                                            ui.end_row();
                                        }
                                    }
                                    if matches("ClassName") || matches("Data") {
                                        ui.weak(tr("ClassName"));
                                        ui.weak(class.name());
                                        ui.end_row();
                                    }
                                }
                                for p in props {
                                    if let Some(mut v) = self.model.property(id, p.name).cloned() {
                                        let original = v.clone();
                                        let mixed = self.history.extra.iter().any(|&other| {
                                            self.model.property(other, p.name) != Some(&v)
                                        });
                                        let pinned = self.panes.pins.contains(p.name);
                                        let title = format!(
                                            "{}{}{}",
                                            if pinned { "★ " } else { "" },
                                            tr(p.name),
                                            if mixed { " ≠" } else { "" }
                                        );
                                        let label = ui
                                            .label(RichText::new(title).color(theme::pal().muted))
                                            .on_hover_ui(|ui| {
                                                ui.strong(format!("{}.{}", class.name(), p.name));
                                                if mixed {
                                                    ui.label(tr("Values differ across selection"));
                                                }
                                                ui.weak(format!(
                                                    "{}  {:?}",
                                                    tr("Default"),
                                                    p.default_value()
                                                ));
                                                let api = &*purna_core::schema::API;
                                                if let Some(m) = api.member(class.name(), p.name) {
                                                    ui.label(format!(
                                                        "{}.{} : {}",
                                                        class.name(),
                                                        p.name,
                                                        m["type"]["name"].as_str().unwrap_or("?")
                                                    ));
                                                    if let Some(value) =
                                                        api.default_value(class.name(), p.name)
                                                    {
                                                        ui.weak(format!("API: {value}"));
                                                    }
                                                }
                                            });
                                        let mut changed = false;
                                        let mut reset = false;
                                        let mut axis_reset = None;
                                        label.context_menu(|ui| {
                                            if ui
                                                .button(tr(if pinned {
                                                    "Unpin"
                                                } else {
                                                    "Pin property"
                                                }))
                                                .clicked()
                                            {
                                                if pinned {
                                                    self.panes.pins.remove(p.name);
                                                } else {
                                                    self.panes.pins.insert(p.name);
                                                }
                                                ui.close_menu();
                                            }
                                            if ui.button(tr("Copy C++ name")).clicked() {
                                                ui.ctx().copy_text(p.name.to_owned());
                                                ui.close_menu();
                                            }

                                            if matches!(v, Value::Vector3(_)) {
                                                ui.horizontal(|ui| {
                                                    ui.label(tr("Reset axis"));
                                                    for (axis, label) in
                                                        ["X", "Y", "Z"].into_iter().enumerate()
                                                    {
                                                        if ui.small_button(label).clicked() {
                                                            axis_reset = Some(axis);
                                                            ui.close_menu();
                                                        }
                                                    }
                                                });
                                            }
                                            if ui.button(tr("Reset to Default")).clicked() {
                                                reset = true;
                                                ui.close_menu();
                                            }
                                            if ui.button(tr("Copy Value")).clicked() {
                                                self.panes.copied = Some(v.clone());
                                                ui.close_menu();
                                            }
                                            if let Some(x) = &self.panes.copied {
                                                if ui.button(tr("Paste Value")).clicked() {
                                                    v = x.clone();
                                                    changed = true;
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                        if ui
                                            .horizontal_wrapped(|ui| {
                                                if let (Some(kind), Value::Text(path)) = (
                                                    purna_script::reference_target(class, p.name),
                                                    &mut v,
                                                ) {
                                                    reference_picker(
                                                        ui,
                                                        &self.model,
                                                        p.name,
                                                        kind,
                                                        path,
                                                    )
                                                } else {
                                                    edit_value(ui, p.name, &p.kind, &mut v)
                                                }
                                            })
                                            .inner
                                            || changed
                                            || reset
                                            || axis_reset.is_some()
                                        {
                                            let image = match &v {
                                                Value::Text(t)
                                                    if !reset
                                                        && media::texture_key(&self.model, id)
                                                            == Some(p.name) =>
                                                {
                                                    let path = std::path::Path::new(
                                                        t.trim().trim_matches('"'),
                                                    );
                                                    path.extension()
                                                        .and_then(|e| e.to_str())
                                                        .is_some_and(|ext| {
                                                            matches!(
                                                                ext.to_ascii_lowercase().as_str(),
                                                                "png" | "jpg" | "jpeg"
                                                            )
                                                        })
                                                        .then_some(t.clone())
                                                }
                                                _ => None,
                                            };
                                            if let Some(path) = image {
                                                if let Err(err) =
                                                    self.import_texture_path(id, &path)
                                                {
                                                    self.panes.texture_input =
                                                        Some((id, path, err.to_string()));
                                                }
                                            } else {
                                                let r = if let Some(axis) = axis_reset {
                                                    self.reset_axis(id, p.name, axis)
                                                } else if reset {
                                                    self.reset_selection(id, p.name)
                                                } else if changed {
                                                    self.edit_selection(id, p.name, v)
                                                } else {
                                                    self.edit_components(id, p.name, &original, v)
                                                };
                                                self.changed(r)
                                            }
                                        }
                                        ui.end_row();
                                    }
                                }
                            });
                    });
                }
                if !multiple && all {
                    self.metadata(ui, id, &q);
                }
            });
    }
}

#[test]
fn bulk_changes_are_reversible_and_atomic() {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws).unwrap();
    let b = e.model.create(C::Part, ws).unwrap();
    let folder = e.model.create(C::Folder, ws).unwrap();
    let before = e.model.property(a, "Anchored").unwrap().clone();
    let after = Value::Bool(before != Value::Bool(true));
    e.history.extra = vec![b, folder];
    assert!(e.edit_selection(a, "Anchored", after.clone()).is_err());
    assert_eq!(e.model.property(a, "Anchored"), Some(&before));
    e.history.extra = vec![b];
    e.model.begin_edit();
    e.edit_selection(a, "Anchored", after.clone()).unwrap();
    assert_eq!(e.model.property(b, "Anchored"), Some(&after));
    e.model.end_edit().apply(&mut e.model);
    assert_eq!(e.model.property(a, "Anchored"), Some(&before));
    assert_eq!(e.model.property(b, "Anchored"), Some(&before));
}

#[test]
fn finish_presets_undo_together() -> Result<()> {
    let mut e = Editor::default();
    let w = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, w)?;
    let b = e.model.create(C::Part, w)?;
    e.history.extra.push(b);
    e.model.begin_edit();
    e.apply_finish(a, 0.8, 0.15)?;
    for id in [a, b] {
        assert_eq!(
            e.model.property(id, "Reflectance"),
            Some(&Value::Number(0.8))
        );
        assert_eq!(
            e.model.property(id, "ReflectionRoughness"),
            Some(&Value::Number(0.15))
        );
    }
    e.model.end_edit().apply(&mut e.model);
    for id in [a, b] {
        assert_eq!(
            e.model.property(id, "Reflectance"),
            Some(&Value::Number(0.))
        );
        assert_eq!(
            e.model.property(id, "ReflectionRoughness"),
            Some(&Value::Number(0.))
        );
    }
    Ok(())
}

#[test]
fn pose_capture_updates_existing_keys_and_undoes_as_one_edit() -> Result<()> {
    let mut e = Editor::default();
    let p = e.model.create(C::Part, e.model.service(C::Workspace))?;
    let seq = e.model.create(C::KeyframeSequence, p)?;
    e.model
        .set_property(p, "Position", Value::Vector3([1.; 3]))?;
    e.capture_pose(seq, p, 0.)?;
    e.model
        .set_property(p, "Position", Value::Vector3([7.; 3]))?;
    e.capture_pose(seq, p, 1.)?;
    e.model
        .set_property(p, "Position", Value::Vector3([9.; 3]))?;
    e.capture_pose(seq, p, 1.)?;
    assert_eq!(e.model.children(seq).len(), 2);
    e.model.begin_edit();
    e.apply_pose(seq, p, 0.5)?;
    assert_eq!(
        e.model.property(p, "Position"),
        Some(&Value::Vector3([5.; 3]))
    );
    e.model.end_edit().apply(&mut e.model);
    assert_eq!(
        e.model.property(p, "Position"),
        Some(&Value::Vector3([9.; 3]))
    );
    Ok(())
}

#[test]
fn mixed_axis_edits_preserve_other_coordinates() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let b = e.model.create(C::Part, ws)?;
    e.history.extra.push(b);
    e.model
        .set_property(b, "Position", Value::Vector3([1., 2., 3.]))?;
    e.edit_components(
        a,
        "Position",
        &Value::Vector3([0.; 3]),
        Value::Vector3([0., 8., 0.]),
    )?;
    assert_eq!(
        e.model.property(b, "Position"),
        Some(&Value::Vector3([1., 8., 3.]))
    );
    Ok(())
}

#[test]
fn mixed_classes_compare_property_types_and_reset_their_own_defaults() -> Result<()> {
    assert!(compatible(&PropKind::Number(0.), &PropKind::Number(3.)));
    assert!(!compatible(
        &PropKind::Enum(&["A"], 0),
        &PropKind::Enum(&["B"], 0)
    ));
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let b = e.model.create(C::SpotLight, ws)?;
    let before = e.model.property(b, "Position").cloned();
    e.history.extra.push(b);
    e.edit_selection(a, "Position", Value::Vector3([15.; 3]))?;
    e.reset_selection(a, "Position")?;
    assert_eq!(e.model.property(b, "Position"), before.as_ref());
    Ok(())
}

#[test]
fn key_copy_preserves_pose_and_retime_rejects_collisions() -> Result<()> {
    let mut e = Editor::default();
    let p = e.model.create(C::Part, e.model.service(C::Workspace))?;
    let seq = e.model.create(C::KeyframeSequence, p)?;
    e.capture_pose(seq, p, 0.)?;
    let source = e.model.children(seq)[0];
    assert!(e.place_key(seq, source, 0.5, true)?);
    let copy = e.model.children(seq)[1];
    assert_eq!(e.model.children(copy).len(), 3);
    assert!(!e.place_key(seq, source, 0.5, false)?);
    assert!(e.place_key(seq, source, 1., false)?);
    assert_eq!(e.model.property(source, "Time"), Some(&Value::Number(1.)));
    Ok(())
}

#[test]
fn inspector_search_and_defaults() {
    assert!(search_hit("reflection roughness", "ReflectionRoughness"));
    assert!(search_hit("CAN_COLLIDE", "CanCollide"));
    assert!(!search_hit("Rotation", "Position"));
    let mut m = DataModel::new();
    let a = m.create(C::Part, m.service(C::Workspace)).unwrap();
    assert!(!modified(&m, a, "Transparency"));
    m.set_property(a, "Transparency", Value::Number(0.4))
        .unwrap();
    assert!(modified(&m, a, "Transparency"));
    for class in C::INSERTABLE {
        for prop in class.properties() {
            assert!(!category_of(prop).is_empty());
        }
    }
}

#[test]
fn lighting_presets_round_trip_and_undo() -> Result<()> {
    let mut e = Editor::default();
    let lighting = e.model.service(C::Lighting);
    e.quality(lighting, 0)?;
    e.model.begin_edit();
    e.quality(lighting, 2)?;
    let saved = DataModel::from_purna(&e.model.to_purna()?)?;
    assert_eq!(
        saved.property(saved.service(C::Lighting), "IndirectSamples"),
        Some(&Value::Number(5.))
    );
    assert_eq!(
        saved.property(saved.service(C::Lighting), "ClusterCulling"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        saved.property(saved.service(C::Lighting), "ReflectionSamples"),
        Some(&Value::Number(7.))
    );
    e.model.end_edit().apply(&mut e.model);
    assert_eq!(
        e.model.property(lighting, "ShadowQuality"),
        Some(&Value::Enum(0))
    );
    Ok(())
}

#[test]
fn recorded_view_restores_fly_camera() -> Result<()> {
    let mut e = Editor::default();
    let cam = e
        .model
        .child(e.model.service(C::Workspace), "Camera")
        .unwrap();
    let seq = e.model.create(C::KeyframeSequence, cam)?;
    let start = e.viewport.camera.forward();
    e.capture_pose(seq, cam, 0.)?;
    e.viewport.camera.rotate(0.5, 0.1, false);
    e.apply_pose(seq, cam, 0.)?;
    assert!(start.distance(e.viewport.camera.forward()) < 0.001);
    Ok(())
}

#[test]
fn camera_action_reopens_the_same_timeline() -> Result<()> {
    let mut e = Editor::default();
    let cam = e
        .model
        .child(e.model.service(C::Workspace), "Camera")
        .unwrap();
    e.camera_track(cam)?;
    let track = e.selection.unwrap();
    assert_eq!(e.model.class(track), Some(C::KeyframeSequence));
    e.camera_track(cam)?;
    assert_eq!(e.selection, Some(track));
    assert_eq!(e.model.children(cam).len(), 1);
    Ok(())
}

#[test]
fn axis_reset_preserves_each_target_and_undo() -> Result<()> {
    let mut e = Editor::default();
    let ws = e.model.service(C::Workspace);
    let a = e.model.create(C::Part, ws)?;
    let b = e.model.create(C::Part, ws)?;
    for (id, x) in [(a, 1.), (b, 2.)] {
        e.model
            .set_property(id, "Rotation", Value::Vector3([x, 45., 3.]))?;
    }
    e.history.extra = vec![b];
    e.model.begin_edit();
    e.reset_axis(a, "Rotation", 1)?;
    for (id, x) in [(a, 1.), (b, 2.)] {
        assert_eq!(
            e.model.property(id, "Rotation"),
            Some(&Value::Vector3([x, 0., 3.]))
        );
    }
    e.model.end_edit().apply(&mut e.model);
    assert_eq!(
        e.model.property(b, "Rotation"),
        Some(&Value::Vector3([2., 45., 3.]))
    );
    Ok(())
}
