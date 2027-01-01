//! The top of the window: one slim title bar (the mark and the menus on the left, the project's
//! name in the middle, undo, redo, Schedule, presenting, theme and search on the right), and the
//! bar of tools under the centre's tabs: where the selected activity is in the project, then a
//! few single-colour icons. Buttons only report what was asked for; the app acts through the
//! session. Everything here is also a command of the palette.

use crate::View;
use crate::icons::{self, Icon};
use crate::palette::Command;
use crate::theme::Tokens;
use egui::emath::GuiRounding as _;
use egui::{Key, KeyboardShortcut, Modifiers};
use mkperth_engine::core::{CriticalBy, Date, FloatKind, ProgressMode};
use mkperth_engine::i18n::{self, Lang, tr};

/// What was asked for in the header, a menu or the toolbar this frame.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    /// The File backstage.
    Backstage,
    Schedule,
    Undo,
    Redo,
    AddActivity,
    DeleteActivity,
    CriticalOnly,
    LateBars,
    Table,
    /// The project as text, in the table's place.
    Code,
    Links,
    /// `project.options`' parameters.
    Options(serde_json::Value),
    /// Wider (1), narrower (-1) or fitted (0).
    TimeScale(i8),
    View(View),
    Theme(egui::ThemePreference),
    ToggleToolbar,
    Search,
    /// The command palette.
    Palette,
    /// The Outline, docked at the left.
    Outline,
    /// The calculation folded to its header, or opened.
    Calculation,
    Calendars,
    /// The chosen activities tied one after another, or untied.
    Link,
    Unlink,
    /// The selected activity under the summary above it, or out of its own.
    Indent,
    Outdent,
    /// The chart scrolled to today, or to the selected activity.
    Today,
    Locate,
    /// Levelled now, with the project's options.
    Level,
    /// The Levelling pane.
    Levelling,
    /// The PERT pane.
    Pert,
    /// The Baselines pane.
    Baselines,
    /// The Costs pane.
    Costs,
    /// The Budget pane.
    Budget,
    /// The Earned value pane.
    EarnedValue,
    /// The Codes and fields pane.
    Codes,
    /// The Organisation pane.
    Organisation,
    /// The baseline's bars under the schedule's.
    BaselineBars,
    /// Every other row of the table tinted.
    Stripes,
    /// Shorter rows, more in view.
    Compact,
    /// The selected activity's comments.
    Comment,
    /// The schedule alone, full screen.
    Present,
    /// The interface's typeface, size and style.
    Font(crate::fonts::FontChoice),
    Language(Lang),
    /// Every change saved to the project's file as it happens, or not.
    ToggleAutoSave,
}

/// What the header, the menus and the toolbar show.
pub(crate) struct State<'a> {
    /// The project's name.
    pub name: &'a str,
    pub modified: bool,
    /// The project has a file to be saved to.
    pub has_file: bool,
    pub autosave: bool,
    /// The File backstage is open.
    pub backstage: bool,
    pub font: &'a crate::fonts::FontChoice,
    /// The typeface families the system offers.
    pub font_families: &'a [String],
    pub critical_only: bool,
    pub late_bars: bool,
    pub baseline_bars: bool,
    pub striped: bool,
    pub compact: bool,
    pub links: bool,
    pub table_hidden: bool,
    /// The project's text is in the table's place.
    pub code: bool,
    pub float_kind: FloatKind,
    pub critical_by: CriticalBy,
    pub data_date: Option<Date>,
    pub progress_mode: ProgressMode,
    /// The time scale fits the whole project.
    pub fitted: bool,
    pub view: View,
    pub undo: Option<&'a str>,
    pub redo: Option<&'a str>,
    /// An activity is selected (Delete needs one).
    pub selected: bool,
    /// How many activities are chosen (linking needs two).
    pub chosen: usize,
    /// The selected activity is under a summary.
    pub nested: bool,
    /// Today is known, to go to.
    pub today: bool,
    pub toolbar_hidden: bool,
    /// Where the selected activity is: the summaries above it, itself.
    pub path: &'a [String],
}

/// The title bar's height.
pub(crate) const TITLE_HEIGHT: f32 = 34.0;
/// Corners of the hover tints on the menus and the toolbar's buttons.
const ROUND: f32 = crate::theme::RADIUS as f32;

/// Presenting: the schedule alone on the whole screen, as slides start.
pub(crate) const PRESENT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
/// A comment on the selected activity, as spreadsheets have it.
pub(crate) const COMMENT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::ALT), Key::M);
pub(crate) const PALETTE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::P);
pub(crate) const OUTLINE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::B);
pub(crate) const CODE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::E);
pub(crate) const CALCULATION: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::J);
pub(crate) const TOGGLE_TOOLBAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F1);

/// A small icon button with an accessible name and a tip; clicks count only when enabled. `on`
/// marks a toggle that is on: its icon in the accent.
fn tool(ui: &mut egui::Ui, icon: Icon, name: &str, tip: &str, enabled: bool, on: bool) -> bool {
    tool_response(ui, icon, name, tip, enabled, on).clicked() && enabled
}

pub(crate) fn tool_response(ui: &mut egui::Ui, icon: Icon, name: &str, tip: &str, enabled: bool, on: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 22.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let lit = enabled && response.hovered();
    if lit {
        ui.painter().rect_filled(rect, ROUND, if response.is_pointer_button_down_on() { t.pressed } else { t.hover });
    }
    let ink = if !enabled {
        t.text_dim.gamma_multiply(0.4)
    } else if on {
        t.accent
    } else if lit {
        t.text
    } else {
        t.text_dim
    };
    // Snapped to whole pixels, so the icons' one-pixel lines stay sharp.
    let square = egui::Rect::from_center_size(rect.center(), egui::vec2(16.0, 16.0)).round_to_pixels(ui.pixels_per_point());
    icons::paint_mono(ui.painter(), square.shrink(1.0), icon, ink);
    response.on_hover_text(tip)
}

/// The zooms offered, in percent.
pub(crate) const ZOOMS: [u32; 9] = [50, 75, 90, 100, 110, 125, 150, 175, 200];

/// The space and subtle hairline that parts the toolbar's groups.
fn gap(ui: &mut egui::Ui) {
    let t = Tokens::get(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 14.0), egui::Sense::hover());
    ui.painter().vline(rect.center().x.round() + 0.5, rect.y_range(), egui::Stroke::new(1.0, t.border.gamma_multiply(0.85)));
}

/// Hover tints without an edge, rounded: the look of the header's and the toolbar's controls.
fn quiet(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    for w in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        w.bg_stroke = egui::Stroke::NONE;
        w.corner_radius = egui::CornerRadius::same(ROUND as u8);
    }
    widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
}

/// The title bar: the mark and the menus on the left; the project's name in the middle, its saved
/// state after it in a quieter grey; the actions of every view on the right. It is the window's
/// title bar too: drag it to move the window, double-click it to maximize or restore.
pub(crate) fn header(ui: &mut egui::Ui, state: &State) -> Option<Action> {
    let t = Tokens::get(ui.ctx());
    let mut action = None;
    let (rect, background) = ui.allocate_exact_size(egui::vec2(ui.available_width(), TITLE_HEIGHT), egui::Sense::click_and_drag());
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(1.0, t.border));
    if background.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if background.double_clicked() {
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    let mut row =
        ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    quiet(&mut row);
    row.spacing_mut().item_spacing.x = 0.0;
    icons::show(&mut row, Icon::Mark, 16.0);
    row.add_space(6.0);
    if let Some(a) = menus(&mut row, state) {
        action = Some(a);
    }
    let left_end = row.min_rect().right();
    let right_start = row
        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let tip = format!("{} ({})", tr!("palette"), ui.ctx().format_shortcut(&PALETTE));
            if tool(ui, Icon::List, &tr!("palette"), &tip, true, false) {
                action = Some(Action::Palette);
            }
            if tool(ui, Icon::Search, &tr!("search"), &tr!("search-tip"), true, false) {
                action = Some(Action::Search);
            }
            let theme = tool_response(ui, Icon::Contrast, &tr!("theme"), &tr!("theme-tip"), true, false);
            if theme.clicked() {
                action = Some(Action::Theme(if t.dark { egui::ThemePreference::Light } else { egui::ThemePreference::Dark }));
            }
            theme.context_menu(|ui| {
                if let Some(p) = themes(ui) {
                    action = Some(Action::Theme(p));
                }
            });
            let tip = format!("{} ({})", tr!("present-tip"), ui.ctx().format_shortcut(&PRESENT));
            if tool(ui, Icon::Present, &tr!("present"), &tip, true, false) {
                action = Some(Action::Present);
            }
            let tip = format!("{} (F9)", tr!("schedule-tip"));
            if tool(ui, Icon::Run, &tr!("schedule"), &tip, true, false) {
                action = Some(Action::Schedule);
            }
            ui.add_space(8.0);
            let redo = state.redo.map_or_else(|| tr!("nothing-to-redo"), |l| tr!("redo-named", what = l));
            if tool(ui, Icon::Redo, &tr!("redo"), &redo, state.redo.is_some(), false) {
                action = Some(Action::Redo);
            }
            let undo = state.undo.map_or_else(|| tr!("nothing-to-undo"), |l| tr!("undo-named", what = l));
            if tool(ui, Icon::Undo, &tr!("undo"), &undo, state.undo.is_some(), false) {
                action = Some(Action::Undo);
            }
            // The hidden toolbar comes back from here.
            if state.toolbar_hidden {
                let tip = format!("{} ({})", tr!("toolbar-show"), ui.ctx().format_shortcut(&TOGGLE_TOOLBAR));
                if tool(ui, Icon::ChevronDown, &tr!("toolbar-show"), &tip, true, false) {
                    action = Some(Action::ToggleToolbar);
                }
            }
            ui.min_rect().left()
        })
        .inner;
    // The name in the middle, cut with "…" so it never runs under the controls on either side.
    let status = if state.modified {
        Some(tr!("doc-unsaved"))
    } else if state.has_file {
        Some(if state.autosave { tr!("doc-autosaved") } else { tr!("doc-saved") })
    } else {
        None
    };
    let painter = ui.painter();
    let status = status.map(|s| painter.layout_no_wrap(s, egui::FontId::proportional(12.0), t.text_dim));
    let status_width = status.as_ref().map_or(0.0, |g| g.size().x + 10.0);
    let half = (rect.center().x - left_end).min(right_start - rect.center().x) - 16.0;
    let mut job = egui::text::LayoutJob::simple_singleline(state.name.to_string(), egui::FontId::proportional(12.5), t.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((2.0 * half - status_width).max(0.0));
    let name = painter.layout_job(job);
    let left = (rect.center().x - (name.size().x + status_width) / 2.0).round();
    let right = left + name.size().x;
    painter.galley(egui::pos2(left, rect.center().y - name.size().y / 2.0), name, t.text);
    if let Some(status) = status {
        painter.galley(egui::pos2(right + 10.0, rect.center().y - status.size().y / 2.0), status, t.text_dim);
    }
    action
}

/// A name in the menus' row: its text, a soft tint under the pointer or while its menu is open.
fn top_label(ui: &mut egui::Ui, name: &str, color: egui::Color32, open: bool) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::proportional(12.5), color);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x + 16.0, 22.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if open || response.hovered() {
        ui.painter().rect_filled(rect, ROUND, if response.is_pointer_button_down_on() || open { t.pressed } else { t.hover });
    }
    let color = if response.hovered() && color == t.text_dim { t.text } else { color };
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// One menu's name in the menus' row, its items in a popup under it.
fn menu(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    let t = Tokens::get(ui.ctx());
    let response = top_label(ui, name, t.text_dim, false);
    egui::Popup::menu(&response).show(|ui| {
        // Restore crisp borders for checkboxes and radio circles inside popups while keeping
        // menu action rows frameless until hovered.
        let base = ui.ctx().style_of(ui.ctx().theme());
        ui.visuals_mut().widgets = base.visuals.widgets.clone();
        ui.visuals_mut().button_frame = false;
        ui.set_min_width(230.0);
        add(ui);
    });
}

/// A menu item with its shortcut on the right.
fn item(ui: &mut egui::Ui, text: &str, shortcut: Option<KeyboardShortcut>, enabled: bool) -> bool {
    let mut button = egui::Button::new(text);
    if let Some(s) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(&s));
    }
    ui.add_enabled(enabled, button).clicked()
}

/// A menu item that is on or off.
fn check(ui: &mut egui::Ui, on: bool, text: &str) -> bool {
    let mut value = on;
    ui.checkbox(&mut value, text).clicked()
}

fn menus(ui: &mut egui::Ui, state: &State) -> Option<Action> {
    let mut action = None;
    let mut set = |a: Action| action = Some(a);
    // File opens the backstage; its items live there.
    let t = Tokens::get(ui.ctx());
    if top_label(ui, &tr!("file"), t.text_dim, state.backstage).clicked() {
        set(Action::Backstage);
    }
    menu(ui, &tr!("menu-edit"), |ui| {
        let undo = state.undo.map_or_else(|| tr!("undo"), |l| tr!("undo-named", what = l));
        if item(ui, &undo, Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)), state.undo.is_some()) {
            set(Action::Undo);
        }
        let redo = state.redo.map_or_else(|| tr!("redo"), |l| tr!("redo-named", what = l));
        if item(ui, &redo, Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Y)), state.redo.is_some()) {
            set(Action::Redo);
        }
        ui.separator();
        if item(ui, &tr!("add-activity"), Some(KeyboardShortcut::new(Modifiers::NONE, Key::Insert)), true) {
            set(Action::AddActivity);
        }
        if item(ui, &tr!("delete-activity-menu"), Some(KeyboardShortcut::new(Modifiers::NONE, Key::Delete)), state.selected) {
            set(Action::DeleteActivity);
        }
        ui.separator();
        if item(ui, &tr!("comment-menu"), Some(COMMENT), state.selected) {
            set(Action::Comment);
        }
    });
    menu(ui, &tr!("menu-project"), |ui| {
        if item(ui, &tr!("schedule"), Some(KeyboardShortcut::new(Modifiers::NONE, Key::F9)), true) {
            set(Action::Schedule);
        }
        ui.separator();
        if let Some(p) = scheduling_options(ui, state) {
            set(Action::Options(p));
        }
        ui.separator();
        if item(ui, &tr!("calendars-menu"), None, true) {
            set(Action::Calendars);
        }
        if item(ui, &tr!("level-menu"), None, true) {
            set(Action::Levelling);
        }
        if item(ui, &tr!("pert-menu"), None, true) {
            set(Action::Pert);
        }
        if item(ui, &tr!("baselines-menu"), None, true) {
            set(Action::Baselines);
        }
        if item(ui, &tr!("costs-menu"), None, true) {
            set(Action::Costs);
        }
        if item(ui, &tr!("budget-menu"), None, true) {
            set(Action::Budget);
        }
        if item(ui, &tr!("earned-menu"), None, true) {
            set(Action::EarnedValue);
        }
        if item(ui, &tr!("codes-menu"), None, true) {
            set(Action::Codes);
        }
        if item(ui, &tr!("organisation-menu"), None, true) {
            set(Action::Organisation);
        }
    });
    menu(ui, &tr!("menu-view"), |ui| {
        if ui.radio(state.view == View::Activities, tr!("activities-view")).on_hover_text(tr!("activities-view-tip")).clicked() {
            set(Action::View(View::Activities));
        }
        if ui.radio(state.view == View::Resources, tr!("resources-view")).on_hover_text(tr!("resources-view-tip")).clicked() {
            set(Action::View(View::Resources));
        }
        if ui.radio(state.view == View::Network, tr!("network-view")).on_hover_text(tr!("network-view-tip")).clicked() {
            set(Action::View(View::Network));
        }
        if check(ui, !state.table_hidden && !state.code, &tr!("activity-table")) {
            set(Action::Table);
        }
        if ui
            .add(egui::Button::selectable(state.code, tr!("code-view")).shortcut_text(ui.ctx().format_shortcut(&CODE)))
            .on_hover_text(tr!("code-view-tip"))
            .clicked()
        {
            set(Action::Code);
        }
        ui.separator();
        if item(ui, &tr!("palette"), Some(PALETTE), true) {
            set(Action::Palette);
        }
        if item(ui, &tr!("pane-outline"), Some(OUTLINE), true) {
            set(Action::Outline);
        }
        if item(ui, &tr!("pane-calculation"), Some(CALCULATION), true) {
            set(Action::Calculation);
        }
        ui.separator();
        if check(ui, state.critical_only, &tr!("critical-only")) {
            set(Action::CriticalOnly);
        }
        if check(ui, state.late_bars, &tr!("late-bars")) {
            set(Action::LateBars);
        }
        if check(ui, state.links, &tr!("links")) {
            set(Action::Links);
        }
        if check(ui, state.baseline_bars, &tr!("baseline-bars")) {
            set(Action::BaselineBars);
        }
        if check(ui, state.striped, &tr!("stripes")) {
            set(Action::Stripes);
        }
        if check(ui, state.compact, &tr!("compact-rows")) {
            set(Action::Compact);
        }
        ui.separator();
        if item(ui, &tr!("time-wider"), None, true) {
            set(Action::TimeScale(1));
        }
        if item(ui, &tr!("time-narrower"), None, true) {
            set(Action::TimeScale(-1));
        }
        if item(ui, &tr!("time-fit"), None, !state.fitted) {
            set(Action::TimeScale(0));
        }
        ui.separator();
        ui.menu_button(tr!("theme"), |ui| {
            if let Some(p) = themes(ui) {
                set(Action::Theme(p));
            }
        });
        ui.menu_button(tr!("font"), |ui| {
            if let Some(f) = font_menu(ui, state) {
                set(Action::Font(f));
            }
        });
        ui.menu_button(tr!("language"), |ui| {
            let current = i18n::current();
            for lang in Lang::ALL {
                if ui.radio(lang == current, lang.name()).clicked() && lang != current {
                    set(Action::Language(lang));
                }
            }
        });
        ui.separator();
        if item(ui, &tr!("present"), Some(PRESENT), true) {
            set(Action::Present);
        }
        let toggle = if state.toolbar_hidden { tr!("toolbar-show") } else { tr!("toolbar-hide") };
        if item(ui, &toggle, Some(TOGGLE_TOOLBAR), true) {
            set(Action::ToggleToolbar);
        }
    });
    action
}

/// The Font submenu: the family (egui's own, or one the system has), the size, bold and italic
/// (for a family of the system's).
fn font_menu(ui: &mut egui::Ui, state: &State) -> Option<crate::fonts::FontChoice> {
    let mut chosen = font_families(ui, state);
    let now = state.font;
    ui.separator();
    chosen = chosen.or(font_sizes(ui, state));
    let mut with = |f: crate::fonts::FontChoice| chosen = Some(f);
    ui.separator();
    let own = now.family.is_some();
    let mut bold = now.bold;
    if ui.add_enabled(own, egui::Checkbox::new(&mut bold, tr!("font-bold"))).clicked() {
        with(crate::fonts::FontChoice { bold, ..now.clone() });
    }
    let mut italic = now.italic;
    if ui.add_enabled(own, egui::Checkbox::new(&mut italic, tr!("font-italic"))).clicked() {
        with(crate::fonts::FontChoice { italic, ..now.clone() });
    }
    chosen
}

/// egui's own face and the system's families, one to choose.
fn font_families(ui: &mut egui::Ui, state: &State) -> Option<crate::fonts::FontChoice> {
    let mut chosen = None;
    let now = state.font;
    if ui.radio(now.family.is_none(), tr!("font-default")).clicked() && now.family.is_some() {
        chosen = Some(crate::fonts::FontChoice { family: None, bold: false, italic: false, ..now.clone() });
    }
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        for f in state.font_families {
            let on = now.family.as_deref() == Some(f.as_str());
            if ui.radio(on, egui::RichText::new(f)).clicked() && !on {
                chosen = Some(crate::fonts::FontChoice { family: Some(f.clone()), ..now.clone() });
            }
        }
    });
    if state.font_families.is_empty() {
        ui.label(egui::RichText::new(tr!("font-none")).size(11.5).weak());
    }
    chosen
}

/// The sizes, one to choose.
fn font_sizes(ui: &mut egui::Ui, state: &State) -> Option<crate::fonts::FontChoice> {
    let mut chosen = None;
    let now = state.font;
    for size in crate::fonts::SIZES {
        if ui.radio(now.size == size, size.to_string()).clicked() && now.size != size {
            chosen = Some(crate::fonts::FontChoice { size, ..now.clone() });
        }
    }
    chosen
}

/// Light, dark or the system's.
fn themes(ui: &mut egui::Ui) -> Option<egui::ThemePreference> {
    let current = ui.ctx().options(|o| o.theme_preference);
    let mut chosen = None;
    for (preference, name) in [
        (egui::ThemePreference::Light, tr!("theme-light")),
        (egui::ThemePreference::Dark, tr!("theme-dark")),
        (egui::ThemePreference::System, tr!("theme-system")),
    ] {
        if ui.radio(preference == current, name).clicked() {
            chosen = Some(preference);
        }
    }
    chosen
}

/// How total float is measured, what is critical and how progress out of sequence is scheduled:
/// the Project menu's submenus.
fn scheduling_options(ui: &mut egui::Ui, state: &State) -> Option<serde_json::Value> {
    let mut chosen = None;
    ui.menu_button(tr!("option-float"), |ui| {
        for (k, code, name) in [
            (FloatKind::Finish, "finish", tr!("float-finish")),
            (FloatKind::Start, "start", tr!("float-start")),
            (FloatKind::Smallest, "smallest", tr!("float-smallest")),
        ] {
            if ui.radio(k == state.float_kind, name).clicked() && k != state.float_kind {
                chosen = Some(serde_json::json!({ "float": code }));
            }
        }
    });
    ui.menu_button(tr!("option-critical"), |ui| {
        let longest = state.critical_by == CriticalBy::LongestPath;
        if ui.radio(!longest, tr!("critical-float")).clicked() && longest {
            chosen = Some(serde_json::json!({ "critical": "float", "threshold": 0 }));
        }
        if let CriticalBy::TotalFloat(threshold) = state.critical_by {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                // A field framed as one, inside the menus' quiet style.
                let t = Tokens::get(ui.ctx());
                let inactive = &mut ui.visuals_mut().widgets.inactive;
                inactive.bg_fill = t.input_bg;
                inactive.bg_stroke = egui::Stroke::new(1.0, t.border);
                let mut value = threshold;
                let response = ui.add(egui::DragValue::new(&mut value).range(-999..=999).prefix("≤ ")).on_hover_text(tr!("critical-threshold-tip"));
                if response.changed() && value != threshold {
                    chosen = Some(serde_json::json!({ "critical": "float", "threshold": value }));
                }
            });
        }
        if ui.radio(longest, tr!("critical-longest-path")).clicked() && !longest {
            chosen = Some(serde_json::json!({ "critical": "longest-path" }));
        }
    });
    ui.menu_button(tr!("option-progress"), |ui| {
        for (m, code, name) in [
            (ProgressMode::RetainedLogic, "retained-logic", tr!("progress-retained-logic")),
            (ProgressMode::ProgressOverride, "progress-override", tr!("progress-override")),
        ] {
            let tip = tr!(&format!("progress-{code}-tip"));
            if ui.radio(m == state.progress_mode, name).on_hover_text(tip).clicked() && m != state.progress_mode {
                chosen = Some(serde_json::json!({ "progress": code }));
            }
        }
    });
    chosen
}

/// Every action of the window that can be taken now, for the palette.
pub(crate) fn commands(ctx: &egui::Context, state: &State) -> Vec<Command> {
    let key = |modifiers, key| ctx.format_shortcut(&KeyboardShortcut::new(modifiers, key));
    let none = String::new;
    let (file, edit, project, view) = (tr!("file"), tr!("menu-edit"), tr!("menu-project"), tr!("menu-view"));
    let all = [
        (&project, tr!("schedule"), key(Modifiers::NONE, Key::F9), true, Action::Schedule),
        (&edit, tr!("add-activity"), key(Modifiers::NONE, Key::Insert), true, Action::AddActivity),
        (&edit, tr!("delete-activity"), key(Modifiers::NONE, Key::Delete), state.selected, Action::DeleteActivity),
        (&edit, tr!("link-activities"), none(), state.chosen >= 2, Action::Link),
        (&edit, tr!("unlink-activities"), none(), state.chosen >= 2, Action::Unlink),
        (&edit, tr!("indent"), none(), state.selected, Action::Indent),
        (&edit, tr!("outdent"), none(), state.nested, Action::Outdent),
        (&edit, tr!("comment-tool"), ctx.format_shortcut(&COMMENT), state.selected, Action::Comment),
        (&edit, tr!("undo"), key(Modifiers::COMMAND, Key::Z), state.undo.is_some(), Action::Undo),
        (&edit, tr!("redo"), key(Modifiers::COMMAND, Key::Y), state.redo.is_some(), Action::Redo),
        (&view, tr!("activities-view"), none(), true, Action::View(View::Activities)),
        (&view, tr!("resources-view"), none(), true, Action::View(View::Resources)),
        (&view, tr!("network-view"), none(), true, Action::View(View::Network)),
        (&view, tr!("pane-outline"), ctx.format_shortcut(&OUTLINE), true, Action::Outline),
        (&view, tr!("pane-calculation"), ctx.format_shortcut(&CALCULATION), true, Action::Calculation),
        (&view, tr!("activity-table"), none(), true, Action::Table),
        (&view, tr!("code-view"), ctx.format_shortcut(&CODE), true, Action::Code),
        (&view, tr!("filters"), none(), true, Action::Search),
        (&view, tr!("critical-only"), none(), true, Action::CriticalOnly),
        (&view, tr!("late-bars"), none(), true, Action::LateBars),
        (&view, tr!("links"), none(), true, Action::Links),
        (&view, tr!("baseline-bars"), none(), true, Action::BaselineBars),
        (&view, tr!("stripes"), none(), true, Action::Stripes),
        (&view, tr!("compact-rows"), none(), true, Action::Compact),
        (&view, tr!("time-wider"), none(), true, Action::TimeScale(1)),
        (&view, tr!("time-narrower"), none(), true, Action::TimeScale(-1)),
        (&view, tr!("time-fit"), none(), !state.fitted, Action::TimeScale(0)),
        (&view, tr!("go-today"), none(), state.today, Action::Today),
        (&view, tr!("go-selected"), none(), state.selected, Action::Locate),
        (&view, tr!("theme-light"), none(), true, Action::Theme(egui::ThemePreference::Light)),
        (&view, tr!("theme-dark"), none(), true, Action::Theme(egui::ThemePreference::Dark)),
        (&view, tr!("theme-system"), none(), true, Action::Theme(egui::ThemePreference::System)),
        (&view, tr!("present"), ctx.format_shortcut(&PRESENT), true, Action::Present),
        (&project, tr!("level-tool"), none(), true, Action::Level),
        (&project, tr!("pane-calendars"), none(), true, Action::Calendars),
        (&project, tr!("pane-levelling"), none(), true, Action::Levelling),
        (&project, tr!("pane-pert"), none(), true, Action::Pert),
        (&project, tr!("pane-baselines"), none(), true, Action::Baselines),
        (&project, tr!("pane-costs"), none(), true, Action::Costs),
        (&project, tr!("pane-budget"), none(), true, Action::Budget),
        (&project, tr!("pane-earned"), none(), true, Action::EarnedValue),
        (&project, tr!("pane-codes"), none(), true, Action::Codes),
        (&project, tr!("pane-organisation"), none(), true, Action::Organisation),
        (&file, tr!("autosave"), none(), true, Action::ToggleAutoSave),
    ];
    all.into_iter()
        .filter(|(.., enabled, _)| *enabled)
        .map(|(group, name, shortcut, _, action)| Command { group: group.clone(), name, shortcut, action })
        .collect()
}

/// The bar under the centre's tabs: the way down to the selected activity on the left, the tools
/// on the right as small single-colour icons, groups parted by space. Too narrow for them, they
/// scroll. Nothing when hidden.
pub(crate) fn toolbar(ui: &mut egui::Ui, state: &State) -> Option<Action> {
    if state.toolbar_hidden {
        return None;
    }
    let t = Tokens::get(ui.ctx());
    let mut action = None;
    let (band, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), crate::theme::BAR), egui::Sense::hover());
    ui.painter().rect_filled(band, 0.0, t.grid_bg);
    ui.painter().hline(band.x_range(), band.bottom() - 0.5, egui::Stroke::new(1.0, t.border));
    let inner = band.shrink2(egui::vec2(8.0, 0.0));
    // The tools' width as they were last drawn: they keep to the right edge.
    let key = egui::Id::unique("toolbar-width");
    let wide = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(720.0);
    let start = (inner.right() - wide).max(inner.left());
    path(ui, &t, egui::Rect::from_min_max(inner.min, egui::pos2(start - 16.0, inner.bottom())), state.path);
    let place = egui::Rect::from_min_max(egui::pos2(start, inner.top()), inner.max);
    let mut holder = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let bars = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
    let drawn = egui::ScrollArea::horizontal().id_salt("tools").scroll_bar_visibility(bars).show(&mut holder, |ui| {
        ui.set_height(inner.height());
        quiet(ui);
        ui.spacing_mut().item_spacing.x = 2.0;
        let mut go = |ui: &mut egui::Ui, icon: Icon, name: &str, tip: &str, enabled: bool, on: bool, then: Action| {
            // A tool with nothing to act on stays out of the bar.
            if enabled && tool(ui, icon, name, tip, enabled, on) {
                action = Some(then);
            }
        };
        match state.view {
            View::Activities => {
                let tip = format!("{} ({})", tr!("code-view-tip"), ui.ctx().format_shortcut(&CODE));
                go(ui, Icon::Code, &tr!("code-view"), &tip, true, state.code, Action::Code);
                gap(ui);
                go(ui, Icon::InsertCase, &tr!("add-activity"), &tr!("add-activity-tip"), true, false, Action::AddActivity);
                go(ui, Icon::Delete, &tr!("delete-activity"), &tr!("delete-activity-tip"), state.selected, false, Action::DeleteActivity);
                go(ui, Icon::Link, &tr!("link-activities"), &tr!("link-activities-tip"), state.chosen >= 2, false, Action::Link);
                go(ui, Icon::Unlink, &tr!("unlink-activities"), &tr!("unlink-activities-tip"), state.chosen >= 2, false, Action::Unlink);
                go(ui, Icon::Outdent, &tr!("outdent"), &tr!("outdent-tip"), state.nested, false, Action::Outdent);
                go(ui, Icon::Indent, &tr!("indent"), &tr!("indent-tip"), state.selected, false, Action::Indent);
                let tip = format!("{} ({})", tr!("comment-tool-tip"), ui.ctx().format_shortcut(&COMMENT));
                go(ui, Icon::Comment, &tr!("comment-tool"), &tip, state.selected, false, Action::Comment);
                gap(ui);
                go(ui, Icon::Critical, &tr!("critical-only"), &tr!("critical-only-tip"), true, state.critical_only, Action::CriticalOnly);
                go(ui, Icon::Gantt, &tr!("late-bars"), &tr!("late-bars-tip"), true, state.late_bars, Action::LateBars);
                go(ui, Icon::Network, &tr!("links"), &tr!("links-tip"), true, state.links, Action::Links);
                gap(ui);
                go(ui, Icon::Minus, &tr!("time-narrower"), &tr!("time-narrower-tip"), true, false, Action::TimeScale(-1));
                go(ui, Icon::Fit, &tr!("time-fit"), &tr!("time-fit-tip"), true, state.fitted, Action::TimeScale(0));
                go(ui, Icon::Plus, &tr!("time-wider"), &tr!("time-wider-tip"), true, false, Action::TimeScale(1));
                go(ui, Icon::Today, &tr!("go-today"), &tr!("go-today-tip"), state.today, false, Action::Today);
                go(ui, Icon::Locate, &tr!("go-selected"), &tr!("go-selected-tip"), state.selected, false, Action::Locate);
                gap(ui);
                go(ui, Icon::Level, &tr!("level-tool"), &tr!("level-tool-tip"), true, false, Action::Level);
                gap(ui);
            }
            View::Network => {
                go(ui, Icon::InsertCase, &tr!("add-activity"), &tr!("add-activity-tip"), true, false, Action::AddActivity);
                go(ui, Icon::Delete, &tr!("delete-activity"), &tr!("delete-activity-tip"), state.selected, false, Action::DeleteActivity);
                let tip = format!("{} ({})", tr!("comment-tool-tip"), ui.ctx().format_shortcut(&COMMENT));
                go(ui, Icon::Comment, &tr!("comment-tool"), &tip, state.selected, false, Action::Comment);
                gap(ui);
                go(ui, Icon::Level, &tr!("level-tool"), &tr!("level-tool-tip"), true, false, Action::Level);
                gap(ui);
            }
            View::Resources => {
                go(ui, Icon::Level, &tr!("level-tool"), &tr!("level-tool-tip"), true, false, Action::Level);
                gap(ui);
            }
        }
        let label = ui.label(egui::RichText::new(tr!("option-data-date")).size(12.0).color(t.text_dim));
        ui.add_space(6.0);
        ui.spacing_mut().button_padding = egui::vec2(6.0, 4.0);
        let date = crate::date_field(ui, egui::Id::unique("data-date"), label.id, state.data_date, 102.0);
        if let Some(d) = date {
            action = Some(Action::Options(serde_json::json!({ "data_date": d.map(|d| d.to_string()) })));
        }
    });
    let width = drawn.content_size.x;
    if (width - wide).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(key, width));
        ui.ctx().request_repaint();
    }
    action
}

/// The way down to the selected activity, each step after a small chevron, the last in the
/// text's colour; cut with "…" where the room ends.
fn path(ui: &egui::Ui, t: &Tokens, rect: egui::Rect, steps: &[String]) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let mut x = rect.left() + 6.0;
    for (k, step) in steps.iter().enumerate() {
        if k > 0 {
            let chevron = egui::Rect::from_center_size(egui::pos2(x + 8.0, rect.center().y), egui::vec2(7.0, 7.0));
            icons::paint_mono(&painter, chevron, Icon::ChevronRight, t.text_dim.gamma_multiply(0.7));
            x += 16.0;
        }
        let room = rect.right() - x;
        if room < 24.0 {
            return;
        }
        let ink = if k + 1 == steps.len() { t.text } else { t.text_dim };
        let mut job = egui::text::LayoutJob::simple_singleline(step.clone(), egui::FontId::proportional(12.5), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = painter.layout_job(job);
        let width = galley.size().x;
        painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, ink);
        x += width;
    }
}
