//! Native window operations run after presentation, outside the surface frame.
use super::*;
use purna_gfx::winit::window::{ResizeDirection as Edge, Window};
pub(super) enum Command {
    Move,
    Maximize,
    Minimize,
    Resize(Edge),
}
pub(super) fn apply(w: &Window, cmd: Command) {
    match cmd {
        Command::Move => {
            let _ = w.drag_window();
        }
        Command::Maximize => w.set_maximized(!w.is_maximized()),
        Command::Minimize => w.set_minimized(true),
        Command::Resize(edge) => {
            let _ = w.drag_resize_window(edge);
        }
    }
}
fn edge(r: egui::Rect, p: egui::Pos2) -> Option<Edge> {
    use Edge::*;
    let x = if p.x < r.left() + 5. {
        -1
    } else if p.x > r.right() - 5. {
        1
    } else {
        0
    };
    let y = if p.y < r.top() + 5. {
        -1
    } else if p.y > r.bottom() - 5. {
        1
    } else {
        0
    };
    Some(match (x, y) {
        (-1, -1) => NorthWest,
        (0, -1) => North,
        (1, -1) => NorthEast,
        (-1, 0) => West,
        (1, 0) => East,
        (-1, 1) => SouthWest,
        (0, 1) => South,
        (1, 1) => SouthEast,
        _ => return None,
    })
}
impl Editor {
    pub(super) fn resize_edges(&mut self, ctx: &egui::Context) {
        let Some(side) = ctx
            .pointer_hover_pos()
            .and_then(|p| edge(ctx.screen_rect(), p))
        else {
            return;
        };
        use egui::CursorIcon;
        ctx.set_cursor_icon(match side {
            Edge::North | Edge::South => CursorIcon::ResizeVertical,
            Edge::West | Edge::East => CursorIcon::ResizeHorizontal,
            Edge::NorthWest | Edge::SouthEast => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            self.caption = Some(Command::Resize(side));
        }
    }
    pub(super) fn caption_buttons(&mut self, ui: &mut Ui) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            for (i, tip) in [
                "Close",
                if self.maximized {
                    "Restore"
                } else {
                    "Maximize"
                },
                "Minimize",
            ]
            .iter()
            .enumerate()
            {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(40., 28.), egui::Sense::click());
                let r = r.on_hover_text(tr(tip));
                let painter = ui.painter();
                if r.hovered() {
                    painter.rect_filled(
                        rect,
                        3.,
                        if i == 0 {
                            Color32::from_rgb(193, 40, 58)
                        } else {
                            ui.visuals().widgets.hovered.bg_fill
                        },
                    );
                }
                let c = rect.center();
                let stroke = egui::Stroke::new(
                    1.3_f32,
                    if r.hovered() && i == 0 {
                        Color32::WHITE
                    } else {
                        theme::pal().fg
                    },
                );
                let line = |x: f32, y: f32| {
                    painter.line_segment([c - egui::vec2(x, y), c + egui::vec2(x, y)], stroke);
                };
                match i {
                    0 => {
                        line(5., 5.);
                        line(5., -5.);
                    }
                    1 => {
                        let bounds = egui::Rect::from_center_size(c, egui::vec2(10., 10.));
                        painter.rect_stroke(bounds, 1., stroke, egui::StrokeKind::Inside);
                        if self.maximized {
                            painter.line_segment(
                                [
                                    bounds.left_top() + egui::vec2(2., -2.),
                                    bounds.right_top() + egui::vec2(2., -2.),
                                ],
                                stroke,
                            );
                        }
                    }
                    _ => line(5., 0.),
                }
                if r.clicked() {
                    match i {
                        0 => {
                            let result = self.request(Pending::Close);
                            self.result(result);
                        }
                        1 => self.caption = Some(Command::Maximize),
                        _ => self.caption = Some(Command::Minimize),
                    }
                }
            }
        });
    }
}
#[test]
fn border_hit_test_excludes_menus() {
    let r = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 600.));
    assert_eq!(edge(r, egui::pos2(999., 599.)), Some(Edge::SouthEast));
    assert_eq!(edge(r, egui::pos2(50., 16.)), None);
}
