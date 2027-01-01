//! Design tokens: the colours every part of the window is painted with, light and dark. The
//! layout is an editor's: one slim title bar with the menus in it, docks round a centre with its
//! tabs on top, and a status bar that opens and shuts the docks. The bars stand a shade off the
//! sheet, hairlines part everything, and nothing else has an edge. The greys are neutral with a
//! trace of blue, MK Perth's own; colour is left to the schedule and to what is switched on,
//! which is in Morrison Kühlsen's blue until MK Perth's brand is chosen (#18).

use egui::theme::{DefaultStyle, StyleProvider};
use egui::widget_style::{StyleArgs, TextEditStyle, WidgetState};
use egui::{Color32, Stroke, Visuals};

/// The corners of menus, buttons and dialogs: soft, as Pearl's. What runs to an edge of the
/// window (rails, bars, panes) stays square, and so do the text boxes ([`TextBoxes`]).
pub const RADIUS: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// Behind everything: the title bar, the menus, the toolbar, the rails and the status bar.
    pub window: Color32,
    /// Raised a step from the window: cards, dialogs.
    pub ribbon: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    /// A row chosen in a table, quieter than the accent's own tint.
    pub chosen: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub grid_bg: Color32,
    pub gridline: Color32,
    pub header_bg: Color32,
    pub header_text: Color32,
    pub header_line: Color32,
    /// Cells' text; dimmed for missing values.
    pub cell_text: Color32,
    pub input_bg: Color32,
    /// The panes' sheet beside the schedule.
    pub paper: Color32,
    /// Colours of the drawings beside the accent: data, analysis, charts, warnings.
    pub blue: Color32,
    pub green: Color32,
    pub orange: Color32,
    pub red: Color32,
    /// Durations and lags in the code.
    pub figure: Color32,
    pub danger: Color32,
    pub warn: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Tokens {
    pub fn light() -> Tokens {
        Tokens {
            dark: false,
            window: rgb(0xECEDF0),
            ribbon: rgb(0xF8F9FA),
            border: rgb(0xD8DADF),
            text: rgb(0x2A2D34),
            text_dim: rgb(0x646974),
            // Morrison Kühlsen's blue.
            accent: rgb(0x2540D8),
            accent_soft: rgb(0xE2E6F8),
            chosen: rgb(0xEAECF3),
            hover: rgb(0xE3E5E9),
            pressed: rgb(0xD9DCE2),
            grid_bg: rgb(0xFCFCFD),
            gridline: rgb(0xEBECEF),
            header_bg: rgb(0xF5F6F8),
            header_text: rgb(0x5D626C),
            header_line: rgb(0xD5D8DD),
            cell_text: rgb(0x23262C),
            input_bg: rgb(0xFFFFFF),
            paper: rgb(0xF5F6F8),
            blue: rgb(0x5B87C4),
            green: rgb(0x1E8A5A),
            orange: rgb(0xE07A1F),
            red: rgb(0xCF5B61),
            figure: rgb(0x96632B),
            danger: rgb(0xC42B1C),
            warn: rgb(0xA36200),
        }
    }

    pub fn dark() -> Tokens {
        Tokens {
            dark: true,
            window: rgb(0x2C2F36),
            ribbon: rgb(0x2A2D34),
            border: rgb(0x3A3E47),
            text: rgb(0xD9DCE2),
            text_dim: rgb(0x979DA9),
            accent: rgb(0x93A3FF),
            accent_soft: rgb(0x333A55),
            chosen: rgb(0x2F333D),
            hover: rgb(0x353942),
            pressed: rgb(0x3E434E),
            grid_bg: rgb(0x22252B),
            gridline: rgb(0x2D3038),
            header_bg: rgb(0x272A31),
            header_text: rgb(0xA3A9B5),
            header_line: rgb(0x454A55),
            cell_text: rgb(0xD3D6DD),
            input_bg: rgb(0x1E2126),
            paper: rgb(0x272A31),
            blue: rgb(0x7DA8E3),
            green: rgb(0x5CC58E),
            orange: rgb(0xF2A055),
            red: rgb(0xE0747D),
            figure: rgb(0xD3B48C),
            danger: rgb(0xFF9585),
            warn: rgb(0xF0C060),
        }
    }

    /// The palette of the theme in use.
    pub fn get(ctx: &egui::Context) -> Tokens {
        if ctx.theme() == egui::Theme::Dark { Tokens::dark() } else { Tokens::light() }
    }
}

/// Installs both palettes in egui's light and dark style slots and follows the system's choice
/// (light when the system doesn't say).
pub fn apply(ctx: &egui::Context) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let t = if theme == egui::Theme::Dark { Tokens::dark() } else { Tokens::light() };
        let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
        v.panel_fill = t.window;
        v.window_fill = t.ribbon;
        v.window_stroke = Stroke::new(1.0, t.border);
        v.extreme_bg_color = t.input_bg;
        v.faint_bg_color = t.header_bg;
        v.selection.bg_fill = t.accent_soft;
        v.selection.stroke = Stroke::new(1.0, t.accent);
        v.hyperlink_color = t.accent;
        v.warn_fg_color = t.warn;
        v.error_fg_color = t.danger;
        let control_border = if t.dark { rgb(0x4E5462) } else { rgb(0xC9CDD5) };
        let button_bg = if t.dark { rgb(0x31353E) } else { rgb(0xFFFFFF) };
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, t.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, t.text);
        v.widgets.inactive.weak_bg_fill = button_bg;
        v.widgets.inactive.bg_fill = button_bg;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, control_border);
        v.widgets.hovered.weak_bg_fill = t.hover;
        v.widgets.hovered.bg_fill = t.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, if t.dark { rgb(0x636B7C) } else { rgb(0xB4B9C4) });
        v.widgets.active.weak_bg_fill = t.pressed;
        v.widgets.active.bg_fill = t.pressed;
        v.widgets.active.bg_stroke = Stroke::new(1.0, t.accent);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = egui::CornerRadius::same(RADIUS);
        }
        v.window_corner_radius = egui::CornerRadius::same(RADIUS + 2);
        v.menu_corner_radius = egui::CornerRadius::same(RADIUS);
        // A dialog's title bar is the open state's fill: the faint header tone, not a grey band.
        v.widgets.open.weak_bg_fill = t.header_bg;
        v.widgets.open.bg_fill = t.header_bg;
        v.widgets.open.bg_stroke = Stroke::new(1.0, t.border);
        // A soft, wide shadow lifts dialogs and menus without a heavy edge.
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if t.dark { 90 } else { 24 }) };
        v.window_shadow = v.popup_shadow;
        v.striped = true;
        // A slider's handle a slim upright bar on a fine rail, as the house's status bars have it.
        v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.45 };
        v.slider_trailing_fill = true;
        ctx.set_visuals_of(theme, v);
    }
    ctx.replace_widget_theme::<TextEditStyle>(TextBoxes);
    ctx.options_mut(|o| {
        o.fallback_theme = egui::Theme::Light;
        o.theme_preference = egui::ThemePreference::System;
    });
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.window_margin = egui::Margin::same(14);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.slider_rail_height = 3.0;
        // Scroll bars thin and floating over what they scroll, widening under the pointer.
        s.spacing.scroll = egui::style::ScrollStyle::thin();
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
        s.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.5));
    });
}

/// The text boxes' look, everywhere: a square, quiet fill on a hairline, with no frame round it.
/// The line darkens under the pointer and is the accent's, twice as thick, while typing.
struct TextBoxes;

impl StyleProvider<TextEditStyle> for TextBoxes {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut style: TextEditStyle = DefaultStyle.style(args);
        let visuals = &args.style.visuals;
        let (thick, color) = match args.state {
            WidgetState::Active => (2, visuals.selection.stroke.color),
            WidgetState::Hovered => (1, visuals.text_color()),
            WidgetState::Inactive | WidgetState::Noninteractive => (1, visuals.weak_text_color().gamma_multiply(0.6)),
        };
        // The line's room comes out of the padding: boxes on rows that touch stay apart, and no
        // row grows.
        let (above, below) = (1, 2);
        let mut inner = egui::Margin::from(args.style.spacing.button_padding);
        inner.top = (inner.top - above).max(0);
        inner.bottom = (inner.bottom - below).max(0);
        // A frame's stroke goes all the way round: the line is a hard shadow under the fill, which
        // takes no room, so nothing moves when it thickens.
        let line = egui::epaint::Shadow { offset: [0, thick], blur: 0, spread: 0, color };
        let fill = style.atom_layout.frame.fill;
        style.atom_layout.frame = egui::Frame::new()
            .fill(fill)
            .inner_margin(inner)
            .outer_margin(egui::Margin { left: 0, right: 0, top: above, bottom: below })
            .shadow(line);
        style
    }
}

/// A panel with a hairline border and soft corners: a card inside a pane.
pub fn card(t: &Tokens) -> egui::Frame {
    egui::Frame::new().fill(t.ribbon).stroke(Stroke::new(1.0, t.border)).corner_radius(RADIUS).inner_margin(egui::Margin::symmetric(12, 8))
}

/// A sheet flush with what is round it, edged by the hairlines its neighbours draw: the panes
/// and the calculation.
pub fn sheet(t: &Tokens) -> egui::Frame {
    egui::Frame::new().fill(t.paper).inner_margin(egui::Margin { left: 14, right: 14, top: 0, bottom: 8 })
}

/// Text and icons on the accent colour: white on the light theme's deep blue, near-black on the
/// dark theme's pale one, so both read clearly.
pub fn on_accent(t: &Tokens) -> Color32 {
    if t.dark { t.window } else { Color32::WHITE }
}

/// Height of the bars over the centre and the docks: the tabs', the tools', the panes' headers.
pub const BAR: f32 = 34.0;

/// Height of a pane's header row.
pub const HEADER_HEIGHT: f32 = 26.0;

/// A pane's header, the same in every pane: the title on the left, `actions` laid out from the
/// right, and a hairline under the row aligned with the tabs and the Outline's header (`BAR`).
pub fn pane_header<R>(ui: &mut egui::Ui, title: &str, tip: &str, actions: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    let allocated = ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), BAR), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(egui::vec2(ui.available_width(), BAR));
        ui.spacing_mut().item_spacing.x = 6.0;
        let label = ui.label(egui::RichText::new(title).size(12.0).color(t.text_dim));
        if !tip.is_empty() {
            label.on_hover_text(tip);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            actions(ui)
        })
        .inner
    });
    let row_rect = allocated.response.rect;
    let inner = allocated.inner;
    // Flush edge-to-edge across the sheet's left/right inner margin (14px each side).
    let y = row_rect.bottom() - 0.5;
    ui.painter().hline((row_rect.left() - 14.0)..=(row_rect.right() + 14.0), y, Stroke::new(1.0, t.border));
    ui.add_space(6.0);
    inner
}

/// A quiet action in a header or beside an Output item: text in the dim colour, a tint only
/// under the pointer. Disabled, it fades.
pub fn ghost(ui: &mut egui::Ui, text: &str, tip: &str, enabled: bool) -> bool {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.5), t.text_dim);
    let size = egui::vec2(galley.size().x + 14.0, 22.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text));
    let color = if !enabled {
        t.text_dim.gamma_multiply(0.45)
    } else if response.hovered() {
        ui.painter().rect_filled(rect, RADIUS, t.hover);
        t.text
    } else {
        t.text_dim
    };
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
    let response = if tip.is_empty() { response } else { response.on_hover_text(tip) };
    response.clicked()
}

/// The width of a pane's form labels: one column, so the fields after them line up.
pub const LABEL_WIDTH: f32 = 118.0;

/// A section of a pane: space above, its title small and quiet.
pub fn section(ui: &mut egui::Ui, title: &str) -> egui::Id {
    let t = Tokens::get(ui.ctx());
    ui.add_space(10.0);
    let galley = ui.painter().layout(title.to_string(), egui::FontId::proportional(12.0), t.text_dim, ui.available_width());
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    ui.painter().galley(rect.min, galley, t.text_dim);
    ui.add_space(2.0);
    response.id
}

/// Dim text under a section: what is empty, a line of help.
pub fn hint(ui: &mut egui::Ui, text: &str) {
    let t = Tokens::get(ui.ctx());
    ui.label(egui::RichText::new(text).size(12.0).color(t.text_dim));
}

/// A form's row: `label` in the label column, then what `add` puts after it, given the label's
/// id (for `labelled_by`) and filling the rest of the width.
pub fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui, egui::Id) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        let id = ui
            .allocate_ui_with_layout(egui::vec2(LABEL_WIDTH, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(LABEL_WIDTH);
                ui.add(egui::Label::new(egui::RichText::new(label).size(12.5).color(t.text_dim)).wrap()).id
            })
            .inner;
        add(ui, id)
    })
    .inner
}

/// An item of a list in a pane: a colour swatch if it has one, its text, quieter detail after
/// it, and a button to delete it at the row's right edge. True when that button is clicked.
pub fn list_item(ui: &mut egui::Ui, swatch: Option<Color32>, text: &str, detail: &str, delete: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(22.0);
        if let Some(color) = swatch {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 0.0, color);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let deleted = crate::icon_button(ui, crate::icons::Icon::Close, delete);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).size(12.5).color(t.text)).truncate());
                if !detail.is_empty() {
                    ui.add(egui::Label::new(egui::RichText::new(detail).size(12.0).color(t.text_dim)).truncate());
                }
            });
            deleted
        })
        .inner
    })
    .inner
}

/// A fact in a pane: its name in the label column, its value at the row's right edge, as
/// figures line up in a table.
pub fn fact(ui: &mut egui::Ui, name: &str, value: &str, color: Color32) {
    row(ui, name, |ui, _| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).size(12.5).color(color));
        });
    });
}

/// The space a button under a form's fields leaves on its left, so it starts where they do.
pub fn under_fields(ui: &mut egui::Ui) {
    ui.add_space(LABEL_WIDTH + ui.spacing().item_spacing.x);
}

/// The width a text field or a combo box is given to fill the rest of a row: their frames add
/// a margin on each side to the width asked for.
pub fn fill(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 2.0 * ui.spacing().button_padding.x - 2.0).max(40.0)
}

/// The edge of a dock at `line` (a vertical one for `vertical`), dragged to resize it: how far
/// it was moved this frame, and whether it was double-clicked (back to its usual size).
pub fn dock_edge(ui: &mut egui::Ui, salt: &str, line: egui::Rect, vertical: bool) -> (f32, bool) {
    let t = Tokens::get(ui.ctx());
    let grip = line.expand2(if vertical { egui::vec2(3.0, 0.0) } else { egui::vec2(0.0, 3.0) });
    let response = ui.interact(grip, ui.scope_id().with(("dock", salt)), egui::Sense::click_and_drag());
    let response = response.on_hover_cursor(if vertical { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
    let stroke = if response.hovered() || response.dragged() { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.border) };
    if vertical {
        ui.painter().vline(line.center().x, line.y_range(), stroke);
    } else {
        ui.painter().hline(line.x_range(), line.center().y, stroke);
    }
    let delta = if response.dragged() { response.drag_delta() } else { egui::Vec2::ZERO };
    (if vertical { delta.x } else { delta.y }, response.double_clicked())
}
