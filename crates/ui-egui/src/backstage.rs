//! The File backstage: a page over the window under the title bar, as quiet as the rest of it. On
//! the left, a dock with the places, grouped (Start: Home, New, Open; This project: Info, Save,
//! Save As, Export; MK Perth: About, Exit), the house's wordmark at its foot; on the right, the
//! place's page in one column of plain rows, with Back in its corner (Esc too). The page only
//! reports what was asked for; the app does it.

use std::path::{Path, PathBuf};

use egui::{Align2, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use mkperth_engine::i18n::tr;

use crate::icons::{self, Icon};
use crate::splash;
use crate::theme::{self, Tokens};

/// The column's width.
const COLUMN: f32 = 220.0;
/// The page's column, at its widest.
const PAGE: f32 = 620.0;
/// How many recent projects the backstage lists.
pub const RECENT: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Home,
    New,
    Open,
    Info,
    Export,
    About,
}

/// What was asked for in the backstage this frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    Back,
    Page(Page),
    /// A new, empty project.
    Blank,
    Sample,
    /// A recent project.
    Open(PathBuf),
    Browse,
    Save,
    SaveAs,
    /// A copy in another format: P6 XML, Microsoft Project XML or Perth's JSON.
    Export(mkperth_engine::Format),
    /// The selected activity's calculation as LaTeX.
    Latex,
    /// The network as a drawing to print.
    NetworkSvg,
    ToggleAutoSave,
    Exit,
}

/// What the pages show.
pub(crate) struct View<'a> {
    pub page: Page,
    pub recent: &'a [PathBuf],
    pub name: &'a str,
    pub file_path: Option<&'a Path>,
    pub modified: bool,
    pub autosave: bool,
    pub activities: usize,
    pub relationships: usize,
    pub resources: usize,
    pub calendars: usize,
    /// The schedule's finish, as shown.
    pub finish: Option<String>,
    /// The activity whose calculation Export writes, when one is selected.
    pub selected: Option<&'a str>,
}

pub(crate) fn show(ui: &mut Ui, view: &View) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    let mut action = None;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        action = Some(Action::Back);
    }
    // To the window's edges: the backstage covers everything under the header.
    let below = ui.available_rect_before_wrap();
    let screen = ui.ctx().content_rect();
    let area = Rect::from_min_max(pos2(screen.left(), below.top()), screen.max);
    let column = Rect::from_min_size(area.min, vec2(COLUMN, area.height()));
    let edges = ui.painter().with_clip_rect(screen);
    edges.rect_filled(column, 0.0, t.paper);
    edges.rect_filled(Rect::from_min_max(pos2(column.right(), area.top()), area.max), 0.0, t.grid_bg);
    edges.vline(column.right() - 0.5, column.y_range(), Stroke::new(1.0, t.border));

    let mut col = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(egui::Layout::top_down(egui::Align::Min)));
    col.set_clip_rect(column);
    col.spacing_mut().item_spacing.y = 0.0;
    col.add_space(8.0);
    let mut go = |ui: &mut Ui, icon: Icon, label: &str, on: bool, then: Action| {
        if place(ui, &t, icon, label, on) {
            action = Some(then);
        }
    };
    caption(&mut col, &tr!("backstage-start"));
    go(&mut col, Icon::House, &tr!("backstage-home"), view.page == Page::Home, Action::Page(Page::Home));
    go(&mut col, Icon::Page, &tr!("new-menu"), view.page == Page::New, Action::Page(Page::New));
    go(&mut col, Icon::Open, &tr!("open"), view.page == Page::Open, Action::Page(Page::Open));
    col.add_space(10.0);
    caption(&mut col, &tr!("backstage-this-project"));
    go(&mut col, Icon::Info, &tr!("backstage-info"), view.page == Page::Info, Action::Page(Page::Info));
    go(&mut col, Icon::Save, &tr!("save-menu"), false, Action::Save);
    go(&mut col, Icon::Save, &tr!("backstage-save-as"), false, Action::SaveAs);
    go(&mut col, Icon::Share, &tr!("backstage-export"), view.page == Page::Export, Action::Page(Page::Export));
    col.add_space(10.0);
    caption(&mut col, splash::NAME);
    go(&mut col, Icon::Mark, &tr!("backstage-about"), view.page == Page::About, Action::Page(Page::About));
    go(&mut col, Icon::ChevronLeft, &tr!("backstage-exit"), false, Action::Exit);
    // The house's wordmark at the column's foot.
    if let Some(texture) = splash::wordmark(ui.ctx()) {
        let width = 104.0;
        let size = vec2(width, width * texture.size_vec2().y / texture.size_vec2().x.max(1.0));
        let at = Rect::from_min_size(pos2(column.left() + 16.0, column.bottom() - 16.0 - size.y), size);
        egui::Image::new((texture.id(), size)).tint(t.text_dim).paint_at(&col, at);
    }

    // The page in the middle of what is left, no wider than reads well.
    let room = (area.right() - column.right() - 64.0).max(200.0);
    let width = room.min(PAGE);
    let left = (column.right() + 32.0 + (room - width) / 2.0).round();
    let content = Rect::from_min_max(pos2(left, area.top() + 56.0), pos2(left + width, area.bottom()));
    let mut page = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
    page.set_clip_rect(content.expand2(vec2(8.0, 0.0)));
    // Back to the activities, in the page's corner.
    let corner = Rect::from_min_max(pos2(area.right() - 260.0, area.top() + 6.0), pos2(area.right() - 10.0, area.top() + 30.0));
    let mut back = ui.new_child(egui::UiBuilder::new().max_rect(corner).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if theme::ghost(&mut back, &tr!("backstage-back"), "Esc", true) {
        action = Some(Action::Back);
    }
    let page_action = egui::ScrollArea::vertical().id_salt("backstage").auto_shrink([false, false]).show(&mut page, |ui| pages(ui, view)).inner;
    ui.allocate_rect(area, Sense::hover());
    page_action.or(action)
}

fn pages(ui: &mut Ui, view: &View) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    let mut action = None;
    match view.page {
        Page::Home | Page::New => {
            if view.page == Page::Home {
                heading(ui, &tr!("backstage-welcome"), &tr!("splash-tagline"));
            } else {
                heading(ui, &tr!("new-menu"), &tr!("backstage-new-line"));
            }
            section(ui, &tr!("backstage-start"));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if card(ui, Icon::Page, &tr!("backstage-blank"), &tr!("backstage-blank-line")) {
                    action = Some(Action::Blank);
                }
                if card(ui, Icon::Gantt, &tr!("sample-menu"), &tr!("backstage-sample-line")) {
                    action = Some(Action::Sample);
                }
                if view.page == Page::Home && card(ui, Icon::Open, &tr!("backstage-open-project"), &tr!("backstage-open-line")) {
                    action = Some(Action::Browse);
                }
            });
            if view.page == Page::Home {
                ui.add_space(24.0);
                section(ui, &tr!("backstage-recent"));
                if let Some(a) = recent(ui, view.recent) {
                    action = Some(a);
                }
            }
        }
        Page::Open => {
            heading(ui, &tr!("open"), &tr!("backstage-open-line"));
            if ui.button(tr!("backstage-browse")).on_hover_text("Ctrl+O").clicked() {
                action = Some(Action::Browse);
            }
            ui.add_space(28.0);
            section(ui, &tr!("backstage-recent"));
            if let Some(a) = recent(ui, view.recent) {
                action = Some(a);
            }
        }
        Page::Info => {
            let path = view.file_path.map_or_else(|| tr!("backstage-not-saved"), |p| p.display().to_string());
            heading(ui, view.name, &path);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                fact(ui, &tr!("backstage-activities"), &view.activities.to_string());
                fact(ui, &tr!("backstage-relationships"), &view.relationships.to_string());
                fact(ui, &tr!("resources-view"), &view.resources.to_string());
                fact(ui, &tr!("pane-calendars"), &view.calendars.to_string());
                fact(ui, &tr!("backstage-finish"), view.finish.as_deref().unwrap_or("—"));
                fact(ui, &tr!("backstage-saved"), &if view.modified { tr!("backstage-not-yet") } else { tr!("backstage-yes") });
            });
            ui.add_space(18.0);
            let tip = if view.autosave { tr!("autosave-on-tip") } else { tr!("autosave-off-tip") };
            let mut on = view.autosave;
            if ui.checkbox(&mut on, tr!("autosave")).on_hover_text(tip).clicked() {
                action = Some(Action::ToggleAutoSave);
            }
            if view.modified {
                ui.add_space(10.0);
                ui.label(RichText::new(tr!("backstage-unsaved-line")).color(t.text_dim));
            }
        }
        Page::About => {
            heading(ui, splash::NAME, &tr!("splash-tagline"));
            ui.label(RichText::new(splash::MOTTO).italics().size(13.0).color(t.text_dim));
            ui.add_space(14.0);
            ui.label(RichText::new(tr!("splash-version", version = env!("CARGO_PKG_VERSION"))).size(13.0).color(t.text));
            ui.label(RichText::new(tr!("splash-house")).size(13.0).color(t.text));
            ui.add_space(14.0);
            ui.label(RichText::new(tr!("backstage-about-line")).size(13.0).color(t.text_dim));
        }
        Page::Export => {
            heading(ui, &tr!("backstage-export"), &tr!("backstage-export-line"));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if card(ui, Icon::Share, &tr!("backstage-export-p6"), &tr!("backstage-export-p6-line")) {
                    action = Some(Action::Export(mkperth_engine::Format::P6));
                }
                if card(ui, Icon::Share, &tr!("backstage-export-xer"), &tr!("backstage-export-xer-line")) {
                    action = Some(Action::Export(mkperth_engine::Format::Xer));
                }
                if card(ui, Icon::Share, &tr!("backstage-export-msp"), &tr!("backstage-export-msp-line")) {
                    action = Some(Action::Export(mkperth_engine::Format::Msp));
                }
                if card(ui, Icon::Share, &tr!("backstage-export-perth"), &tr!("backstage-export-perth-line")) {
                    action = Some(Action::Export(mkperth_engine::Format::Perth));
                }
                let line = view.selected.map_or_else(|| tr!("backstage-export-tex-none"), |id| tr!("backstage-export-tex-line", id = id));
                if ui.add_enabled_ui(view.selected.is_some(), |ui| card(ui, Icon::Latex, &tr!("export-tex"), &line)).inner {
                    action = Some(Action::Latex);
                }
                if card(ui, Icon::Network, &tr!("backstage-export-network"), &tr!("backstage-export-network-line")) {
                    action = Some(Action::NetworkSvg);
                }
            });
        }
    }
    action
}

/// A place in the column: a row, tinted when it is the page shown.
fn place(ui: &mut Ui, t: &Tokens, icon: Icon, label: &str, on: bool) -> bool {
    let (slot, response) = ui.allocate_exact_size(vec2(COLUMN, 28.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    let bar = slot.shrink2(vec2(6.0, 1.0));
    if on {
        ui.painter().rect_filled(bar, theme::RADIUS, t.pressed);
    } else if response.hovered() {
        ui.painter().rect_filled(bar, theme::RADIUS, t.hover);
    }
    let ink = if on || response.hovered() { t.text } else { t.text_dim };
    icons::paint_mono(ui.painter(), Rect::from_center_size(pos2(bar.left() + 17.0, bar.center().y), vec2(14.0, 14.0)), icon, ink);
    ui.painter().text(pos2(bar.left() + 34.0, bar.center().y), Align2::LEFT_CENTER, label, FontId::proportional(13.0), ink);
    response.clicked()
}

/// A caption over a group of places.
fn caption(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    let (slot, _) = ui.allocate_exact_size(vec2(COLUMN, 26.0), Sense::hover());
    ui.painter().text(
        pos2(slot.left() + 16.0, slot.bottom() - 6.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(11.5),
        t.text_dim.gamma_multiply(0.8),
    );
}

fn heading(ui: &mut Ui, title: &str, line: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(title).size(20.0).color(t.text));
    ui.label(RichText::new(line).size(13.0).color(t.text_dim));
    ui.add_space(20.0);
}

fn section(ui: &mut Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(RichText::new(text).size(12.0).color(t.text_dim));
    ui.add_space(3.0);
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, t.border));
    ui.add_space(6.0);
}

/// A row to start something: a quiet icon tile, a title and a line about it under it.
fn card(ui: &mut Ui, icon: Icon, title: &str, text: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let enabled = ui.is_enabled();
    let width = ui.available_width();
    let galley = ui.painter().layout(text.to_string(), FontId::proportional(12.0), t.text_dim, width - 64.0);
    let size = vec2(width, (galley.size().y + 34.0).max(52.0));
    let (rect, response) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, title));
    let hot = response.hovered() && enabled;
    let mut p = ui.painter().clone();
    if !enabled {
        p.set_opacity(0.45);
    }
    if hot {
        p.rect_filled(rect, theme::RADIUS, t.hover);
    }
    let tile = Rect::from_center_size(pos2(rect.left() + 26.0, rect.center().y), vec2(32.0, 32.0));
    p.rect_filled(tile, theme::RADIUS, if hot { t.ribbon } else { t.paper });
    p.rect_stroke(tile, theme::RADIUS, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let mark = Rect::from_center_size(tile.center(), vec2(15.0, 15.0));
    icons::paint_mono(&p, mark, icon, if hot { t.accent } else { t.text_dim });
    p.text(pos2(rect.left() + 52.0, rect.top() + 18.0), Align2::LEFT_CENTER, title, FontId::proportional(13.0), t.text);
    p.galley(pos2(rect.left() + 52.0, rect.top() + 28.0), galley, t.text_dim);
    response.clicked() && enabled
}

/// One fact about the project on Info: its name, and its value after it.
fn fact(ui: &mut Ui, name: &str, value: &str) {
    let t = Tokens::get(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(13.0), t.text_dim);
    p.text(rect.left_center() + vec2(200.0, 0.0), Align2::LEFT_CENTER, value, FontId::proportional(13.0), t.text);
}

/// How long ago, in words: "just now", "5 min ago", "3 h ago", "yesterday", "2 days ago".
pub fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => tr!("ago-now"),
        60..3600 => tr!("ago-minutes", count = (seconds / 60) as usize),
        3600..86_400 => tr!("ago-hours", count = (seconds / 3600) as usize),
        86_400..172_800 => tr!("ago-yesterday"),
        _ => tr!("ago-days", count = (seconds / 86_400) as usize),
    }
}

/// The recent projects, newest first: a row each with the name, folder and when the file last
/// changed. Files gone since show dimmed and can't be opened.
fn recent(ui: &mut Ui, files: &[PathBuf]) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    if files.is_empty() {
        ui.label(RichText::new(tr!("backstage-recent-none")).color(t.text_dim));
        return None;
    }
    let mut action = None;
    let width = ui.available_width();
    for path in files {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
        let changed = changed_ago(path);
        let exists = changed.is_some();
        let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), if exists { Sense::click() } else { Sense::hover() });
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, exists, &name));
        if response.hovered() && exists {
            ui.painter().rect_filled(rect, theme::RADIUS, t.hover);
        }
        let mut p = ui.painter().clone();
        if !exists {
            p.set_opacity(0.45);
        }
        icons::paint_mono(&p, Rect::from_center_size(pos2(rect.left() + 19.0, rect.center().y), vec2(16.0, 16.0)), Icon::Gantt, t.text_dim);
        p.text(pos2(rect.left() + 40.0, rect.center().y - 8.0), Align2::LEFT_CENTER, &name, FontId::proportional(13.0), t.text);
        p.text(pos2(rect.left() + 40.0, rect.center().y + 9.0), Align2::LEFT_CENTER, &folder, FontId::proportional(11.5), t.text_dim);
        let when = changed.unwrap_or_else(|| tr!("backstage-not-found"));
        p.text(pos2(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, when, FontId::proportional(12.0), t.text_dim);
        if response.clicked() && exists {
            action = Some(Action::Open(path.clone()));
        }
    }
    action
}

/// When the file last changed, in words; `None` when it is gone. Off wasm only: the web has no
/// clock and no files.
fn changed_ago(path: &Path) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
        #[allow(clippy::disallowed_methods)] // native only: the clock is there
        let age = std::time::SystemTime::now().duration_since(modified).map_or(0, |d| d.as_secs());
        Some(ago(age))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ago_in_words() {
        assert_eq!(super::ago(5), "just now");
        assert_eq!(super::ago(125), "2 min ago");
        assert_eq!(super::ago(7200), "2 h ago");
        assert_eq!(super::ago(90_000), "yesterday");
        assert_eq!(super::ago(3 * 86_400), "3 days ago");
    }
}
