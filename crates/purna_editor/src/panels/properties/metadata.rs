//! Typed game metadata shared by the inspector and C++ attributes.
use super::*;

fn initial(kind: usize, text: &str) -> Option<Value> {
    let v = text.trim();
    Some(match kind {
        0 => Value::Text(text.into()),
        1 => Value::Number(if v.is_empty() {
            0.
        } else {
            v.parse::<f64>().ok().filter(|n| n.is_finite())?
        }),
        2 => Value::Bool(match v {
            "true" | "1" => true,
            "false" | "0" | "" => false,
            _ => return None,
        }),
        3 | 4 => {
            let xyz = if v.is_empty() {
                [if kind == 3 { 0. } else { 1. }; 3]
            } else {
                let parts = v
                    .split(',')
                    .map(|s| s.trim().parse::<f32>().ok().filter(|n| n.is_finite()))
                    .collect::<Option<Vec<_>>>()?;
                match parts.as_slice() {
                    [n] => [*n; 3],
                    [x, y, z] => [*x, *y, *z],
                    _ => return None,
                }
            };
            if kind == 3 {
                Value::Vector3(xyz)
            } else if xyz.iter().all(|n| (0.0..=1.).contains(n)) {
                Value::Color3(xyz)
            } else {
                return None;
            }
        }
        _ => return None,
    })
}
fn kind(v: &Value) -> Option<PropKind> {
    Some(match v {
        Value::Text(_) => PropKind::Text(""),
        Value::Number(_) => PropKind::Number(0.),
        Value::Bool(_) => PropKind::Bool(false),
        Value::Vector3(_) => PropKind::Vector3([0.; 3]),
        Value::Color3(_) => PropKind::Color3([0.; 3]),
        Value::UDim2(_) => PropKind::UDim2([0.; 4]),
        Value::Enum(_) => return None,
    })
}
impl Editor {
    pub(super) fn metadata(&mut self, ui: &mut Ui, id: InstanceId, q: &str) {
        for (index, label) in ["Attributes", "Tags"].into_iter().enumerate() {
            let attr = index == 0;
            let mut entries: Vec<(String, Option<Value>)> = if attr {
                self.model
                    .attributes(id)
                    .into_iter()
                    .flatten()
                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                    .collect()
            } else {
                self.model
                    .tags(id)
                    .into_iter()
                    .flatten()
                    .map(|k| (k.clone(), None))
                    .collect()
            };
            if !search_hit(q, label) {
                entries.retain(|(k, _)| search_hit(q, k));
                if entries.is_empty() {
                    continue;
                }
            }
            egui::CollapsingHeader::new(tr(label))
                .id_salt((id, index, "meta"))
                .open((!q.is_empty()).then_some(true))
                .show(ui, |ui| {
                    for (k, value) in entries {
                        ui.push_id(&k, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button("×").clicked() {
                                    let r = if attr {
                                        self.model.set_attribute(id, &k, None)
                                    } else {
                                        self.model.set_tag(id, &k, false)
                                    };
                                    self.changed(r);
                                    return;
                                }
                                ui.label(&k);
                                if let Some(mut v) = value {
                                    if let Some(t) = kind(&v) {
                                        if edit_value(ui, "", &t, &mut v) {
                                            let r = self.model.set_attribute(id, &k, Some(v));
                                            self.changed(r);
                                        }
                                    } else {
                                        ui.weak(format!("{v:?}"));
                                    }
                                }
                            })
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if attr {
                            let types = ["Text", "Number", "Bool", "Vector3", "Color3"];
                            egui::ComboBox::from_id_salt(("attribute", id))
                                .width(82.)
                                .selected_text(tr(types[self.panes.attribute_kind]))
                                .show_ui(ui, |ui| {
                                    for (i, name) in types.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.panes.attribute_kind,
                                            i,
                                            tr(name),
                                        );
                                    }
                                });
                        }
                        let hint = if !attr {
                            "Tag"
                        } else {
                            match self.panes.attribute_kind {
                                1 => "Speed=12",
                                2 => "Ready=true",
                                3 => "Dir=1,0,0",
                                4 => "Tint=1,0.5,0",
                                _ => "name=value",
                            }
                        };
                        ui.add(
                            TextEdit::singleline(&mut self.panes.meta[index])
                                .desired_width(108.)
                                .hint_text(hint),
                        );
                        if ui.button(tr("Add")).clicked() {
                            let text = self.panes.meta[index].trim();
                            let result = if attr {
                                let (key, raw) = text.split_once('=').unwrap_or((text, ""));
                                if self
                                    .model
                                    .attributes(id)
                                    .is_ok_and(|a| a.contains_key(key.trim()))
                                {
                                    self.panes.info(tr("Attribute already exists"));
                                    return;
                                }
                                let Some(value) = initial(self.panes.attribute_kind, raw) else {
                                    self.panes.info(tr("Invalid value"));
                                    return;
                                };
                                self.model.set_attribute(id, key, Some(value))
                            } else {
                                self.model.set_tag(id, text, true)
                            };
                            if result.is_ok() {
                                self.panes.meta[index].clear();
                            }
                            self.changed(result);
                        }
                    });
                });
        }
    }
}
#[test]
fn typed_attributes_round_trip() -> Result<()> {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    let a = m.create(C::Part, ws)?;
    m.set_name(a, "Typed")?;
    for i in 0..5 {
        let v = initial(i, "1").unwrap();
        assert!(kind(&v).is_some());
        m.set_attribute(a, &format!("test{i}"), Some(v))?;
    }
    let restored = DataModel::from_purna(&m.to_purna()?)?;
    let b = restored
        .child(restored.service(C::Workspace), "Typed")
        .unwrap();
    assert_eq!(m.attributes(a)?, restored.attributes(b)?);
    assert!(initial(1, "NaN").is_none());
    assert_eq!(initial(3, "-1, 2, 4"), Some(Value::Vector3([-1., 2., 4.])));
    assert_eq!(initial(4, "0,0.5,1"), Some(Value::Color3([0., 0.5, 1.])));
    assert!(initial(4, "0,3,0").is_none());
    Ok(())
}
