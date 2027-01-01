//! The command palette (Ctrl+Shift+P): every action of the window by its name, found by typing
//! parts of it, run with Enter. What it runs are the menus' own actions.

use egui::{Align2, FontId, Key, Modifiers, Sense, Stroke, pos2, vec2};
use mkperth_engine::i18n::tr;

use crate::chrome::Action;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

const WIDTH: f32 = 560.0;
const ROW: f32 = 28.0;
/// The most rows in view at once.
const VISIBLE: usize = 11;

/// The palette while it is open: what is typed, and the row chosen.
#[derive(Debug, Clone, Default)]
pub struct Palette {
    pub query: String,
    pub chosen: usize,
    /// It has been drawn once: the click that opened it is not one away from it.
    drawn: bool,
}

/// A command offered: where it lives ("View"), its name, its shortcut.
pub(crate) struct Command {
    pub group: String,
    pub name: String,
    pub shortcut: String,
    pub action: Action,
}

pub(crate) enum Outcome {
    Open,
    Close,
    Run(Action),
}

/// Whether each word typed is in the command's name or group, in any case.
pub(crate) fn matches(command: &Command, query: &str) -> bool {
    let text = format!("{} {}", command.group, command.name).to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| text.contains(word))
}

pub(crate) fn show(ctx: &egui::Context, palette: &mut Palette, commands: &[Command]) -> Outcome {
    let t = Tokens::get(ctx);
    // Taken before the text field sees them.
    let (up, down, enter, escape) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if escape {
        return Outcome::Close;
    }
    let screen = ctx.content_rect();
    let width = WIDTH.min(screen.width() - 32.0);
    // A quiet scrim separates the floating palette from the schedule underneath.
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("palette-scrim"))).rect_filled(
        screen,
        0.0,
        egui::Color32::from_black_alpha(if t.dark { 72 } else { 24 }),
    );
    let mut outcome = Outcome::Open;
    let area = egui::Area::new(egui::Id::unique("palette"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2((screen.center().x - width / 2.0).round(), (screen.top() + screen.height() * 0.13).round()))
        .show(ctx, |ui| {
            let frame = egui::Frame::new()
                .fill(t.ribbon)
                .stroke(Stroke::new(1.0, t.header_line))
                .corner_radius(theme::RADIUS + 4)
                .shadow(ui.visuals().popup_shadow);
            frame.show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(15.0, 20.0), Sense::hover());
                    icons::paint_mono(ui.painter(), egui::Rect::from_center_size(icon_rect.center(), vec2(14.0, 14.0)), Icon::Search, t.text_dim);
                    ui.add_space(4.0);
                    let hint = tr!("palette-hint");
                    let field = egui::TextEdit::singleline(&mut palette.query)
                        .id(egui::Id::unique("palette-query"))
                        .frame(egui::Frame::NONE)
                        .font(FontId::proportional(14.0))
                        .hint_text(hint.as_str())
                        .desired_width(width - 52.0);
                    let response = ui.add(field);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &hint));
                    if response.changed() {
                        palette.chosen = 0;
                    }
                    response.request_focus();
                });
                ui.add_space(8.0);
                let line = ui.cursor().top();
                ui.painter().hline(ui.max_rect().x_range(), line, Stroke::new(1.0, t.border));
                ui.add_space(5.0);
                let found: Vec<&Command> = commands.iter().filter(|c| matches(c, &palette.query)).collect();
                if found.is_empty() {
                    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
                    ui.painter().text(
                        rect.left_center() + vec2(14.0, 0.0),
                        Align2::LEFT_CENTER,
                        tr!("palette-none"),
                        FontId::proportional(13.0),
                        t.text_dim,
                    );
                }
                let last = found.len().saturating_sub(1);
                if down {
                    palette.chosen = if palette.chosen >= last { 0 } else { palette.chosen + 1 };
                }
                if up {
                    palette.chosen = palette.chosen.checked_sub(1).unwrap_or(last);
                }
                palette.chosen = palette.chosen.min(last);
                // The pointer chooses only when it moves, so the arrows keep their place under it.
                let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                let most = (ROW * VISIBLE as f32).min(screen.height() * 0.6);
                egui::ScrollArea::vertical().max_height(most).min_scrolled_height(most).auto_shrink([false, true]).show(ui, |ui| {
                    for (k, command) in found.iter().enumerate() {
                        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
                        let label = format!("{}: {}", command.group, command.name);
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, k == palette.chosen, &label));
                        if moved && response.hovered() {
                            palette.chosen = k;
                        }
                        let on = k == palette.chosen;
                        if on {
                            ui.painter().rect_filled(rect.shrink2(vec2(6.0, 0.0)), theme::RADIUS, t.pressed);
                            if up || down {
                                response.scroll_to_me(None);
                            }
                        }
                        let painter = ui.painter();
                        let y = rect.center().y;
                        let group =
                            painter.text(pos2(rect.left() + 14.0, y), Align2::LEFT_CENTER, &command.group, FontId::proportional(13.0), t.text_dim);
                        let chevron = egui::Rect::from_center_size(pos2(group.right() + 9.0, y), vec2(7.0, 7.0));
                        icons::paint_mono(painter, chevron, Icon::ChevronRight, t.text_dim.gamma_multiply(0.7));
                        painter.text(pos2(group.right() + 18.0, y), Align2::LEFT_CENTER, &command.name, FontId::proportional(13.0), t.text);
                        if !command.shortcut.is_empty() {
                            let galley = painter.layout_no_wrap(command.shortcut.clone(), FontId::proportional(11.0), t.text_dim);
                            let cap = egui::Rect::from_min_size(
                                pos2(rect.right() - 16.0 - galley.size().x - 10.0, y - (galley.size().y + 4.0) / 2.0),
                                galley.size() + vec2(10.0, 4.0),
                            );
                            painter.rect_filled(cap, 3.0, if on { t.ribbon } else { t.header_bg });
                            painter.rect_stroke(cap, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                            painter.galley(cap.center() - galley.size() / 2.0, galley, t.text_dim);
                        }
                        if response.clicked() || (enter && on) {
                            outcome = Outcome::Run(command.action.clone());
                        }
                    }
                });
                ui.add_space(6.0);
            });
        });
    // A click anywhere else puts it away.
    if palette.drawn && matches!(outcome, Outcome::Open) && area.response.clicked_elsewhere() {
        outcome = Outcome::Close;
    }
    palette.drawn = true;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_in_any_order() {
        let c = Command { group: "View".into(), name: "Compact rows".into(), shortcut: String::new(), action: Action::Compact };
        assert!(matches(&c, "") && matches(&c, "rows comp") && matches(&c, "VIEW row"));
        assert!(!matches(&c, "rows wide"));
    }
}
