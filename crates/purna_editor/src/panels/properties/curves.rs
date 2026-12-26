//! Lifetime keys use the same textual representation as C++ and the runtime.
use super::*;
type Point = (f32, [f32; 3]);
fn read(text: &str, rgb: bool) -> Option<Vec<Point>> {
    let mut points = Vec::new();
    for row in text.split(';').filter(|s| !s.trim().is_empty()) {
        let mut nums = row
            .split_whitespace()
            .map(|v| v.parse::<f32>().ok().filter(|n| n.is_finite()));
        let t = nums.next()??;
        if !(0.0..=1.0).contains(&t) || points.len() >= 32 {
            return None;
        }
        let x = nums.next()??;
        let value = if rgb {
            [x, nums.next()??, nums.next()??]
        } else {
            [x; 3]
        };
        if nums.next().is_some() {
            return None;
        }
        points.push((t, value));
    }
    Some(points)
}
fn encode(points: &mut [Point], rgb: bool) -> String {
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points
        .iter()
        .map(|(t, [x, y, z])| {
            if rgb {
                format!("{t} {x} {y} {z}")
            } else {
                format!("{t} {x}")
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}
fn add_key(points: &mut Vec<Point>, fallback: [f32; 3]) {
    if points.is_empty() {
        points.extend([(0., fallback), (1., fallback)]);
        return;
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = points[points.len() - 1];
    if points[0].0 > 0. {
        points.insert(0, (0., points[0].1));
    } else if last.0 < 1. {
        points.push((1., last.1));
    } else if let Some(pair) = points
        .windows(2)
        .max_by(|a, b| (a[1].0 - a[0].0).total_cmp(&(b[1].0 - b[0].0)))
    {
        let [(a, l), (b, r)] = [pair[0], pair[1]];
        points.push(((a + b) * 0.5, std::array::from_fn(|i| (l[i] + r[i]) * 0.5)));
    }
}
fn graph(ui: &mut Ui, points: &[Point], rgb: bool) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 66.), egui::Sense::hover());
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
    let max = points.iter().map(|p| p.1[0]).fold(1.0_f32, f32::max);
    let rect = rect.shrink(5.);
    let colors = if rgb {
        [
            egui::Color32::LIGHT_RED,
            egui::Color32::LIGHT_GREEN,
            egui::Color32::LIGHT_BLUE,
        ]
    } else {
        [egui::Color32::LIGHT_BLUE; 3]
    };
    for (i, color) in colors.into_iter().take(if rgb { 3 } else { 1 }).enumerate() {
        let mut prev: Option<egui::Pos2> = None;
        for &(time, value) in points {
            let p = egui::pos2(
                rect.left() + time * rect.width(),
                rect.bottom() - rect.height() * value[i] / max,
            );
            if let Some(a) = prev {
                paint.line_segment([a, p], (1.5, color));
            } else {
                paint.line_segment([egui::pos2(rect.left(), p.y), p], (1.5, color));
            }
            paint.circle_filled(p, 3., color);
            prev = Some(p);
        }
        if let Some(a) = prev {
            paint.line_segment([a, egui::pos2(rect.right(), a.y)], (1.5, color));
        }
    }
}
impl Editor {
    pub(super) fn particle_curves(&mut self, ui: &mut Ui, id: InstanceId) {
        for key in ["SizeCurve", "TransparencyCurve", "ColorCurve"] {
            let rgb = key == "ColorCurve";
            let Some(Value::Text(source)) = self.model.property(id, key) else {
                continue;
            };
            let source = source.clone();
            ui.push_id((id, key), |ui| {
                ui.collapsing(tr(key), |ui| {
                    let Some(mut points) = read(&source, rgb) else {
                        ui.weak(tr("Check curve syntax in Properties"));
                        return;
                    };
                    let mut dirty = false;
                    let mut remove = None;
                    if !points.is_empty() {
                        graph(ui, &points, rgb);
                    }
                    for (i, (t, value)) in points.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            dirty |= ui
                                .add(
                                    egui::DragValue::new(t)
                                        .speed(0.005)
                                        .range(0.0..=1.0)
                                        .prefix("t "),
                                )
                                .changed();
                            if rgb {
                                dirty |= ui.color_edit_button_rgb(value).changed();
                            } else {
                                let max = if key == "SizeCurve" { 100. } else { 1. };
                                dirty |= ui
                                    .add(
                                        egui::DragValue::new(&mut value[0])
                                            .speed(0.01)
                                            .range(0.0..=max),
                                    )
                                    .changed();
                            }
                            if ui.small_button("−").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        points.remove(i);
                        dirty = true;
                    }
                    if points.len() < 32 && ui.button(tr("Add curve key")).clicked() {
                        let initial = match self.model.property(
                            id,
                            match key {
                                "ColorCurve" => "Color",
                                "SizeCurve" => "Size",
                                _ => "Transparency",
                            },
                        ) {
                            Some(Value::Color3(c)) => *c,
                            Some(Value::Number(n)) => [*n as f32; 3],
                            _ => [0.; 3],
                        };
                        add_key(&mut points, initial);
                        dirty = true;
                    }
                    if dirty {
                        let result =
                            self.model
                                .set_property(id, key, Value::Text(encode(&mut points, rgb)));
                        self.changed(result);
                    }
                })
            });
        }
    }
}
#[test]
fn inserted_keys_preserve_runtime_sampling() {
    let mut p = read("0 1; 1 3", false).unwrap();
    add_key(&mut p, [0.; 3]);
    assert_eq!(p.len(), 3);
    assert_eq!(
        purna_core::anim::sample_curve::<1>(&encode(&mut p, false), 0.25),
        Some([1.5])
    );
    let mut c = read("0 1 0 0; 1 0 0 1", true).unwrap();
    add_key(&mut c, [0.; 3]);
    assert_eq!(
        purna_core::anim::sample_curve::<3>(&encode(&mut c, true), 0.5),
        Some([0.5, 0., 0.5])
    );
    assert!(read("0 NaN", false).is_none());
}
