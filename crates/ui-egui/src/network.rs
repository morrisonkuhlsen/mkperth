//! The network view: a precedence diagram, activities as boxes, relationships as arrows. The
//! boxes are laid out in columns by the topological order (each activity one column after the
//! furthest of its predecessors) and, in each column, in the order of their predecessors' rows,
//! so arrows cross less. All of it without recursion over the network, so 5 000 activities lay
//! out at once; only the boxes and arrows in view are drawn. A relationship is drawn by dragging
//! from a box's end (its start at the left, its finish at the right) onto another box's.

use std::collections::HashMap;

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use mkperth_engine::Session;
use mkperth_engine::i18n::tr;
pub use mkperth_engine::network::{Layout, layout};

use crate::show_date;
use crate::theme::Tokens;

/// A box's size and the gaps between columns and rows, at a zoom of 1: the engine's, which
/// draws the network for print the same.
const BOX: Vec2 = vec2(mkperth_engine::network::BOX.0, mkperth_engine::network::BOX.1);
const GAP: Vec2 = vec2(mkperth_engine::network::GAP.0, mkperth_engine::network::GAP.1);

/// The ends of a box a relationship is drawn from: a dot at each side's middle, and how near the
/// pointer must be to take it.
const HANDLE: f32 = 4.5;
const HANDLE_REACH: f32 = 9.0;

/// The end of box `b` at `p`: `Some(true)` its start (the left dot), `Some(false)` its finish
/// (the right one), `None` neither.
pub fn handle_at(b: Rect, p: egui::Pos2, zoom: f32) -> Option<bool> {
    let reach = HANDLE_REACH * zoom.max(0.6);
    if p.distance(b.left_center()) <= reach {
        Some(true)
    } else if p.distance(b.right_center()) <= reach {
        Some(false)
    } else {
        None
    }
}

/// The kind of a relationship drawn from one box's start or finish onto the other's left half
/// (its start) or right half (its finish): FS, FF, SS or SF.
pub fn tie_kind(from_start: bool, onto_finish: bool) -> &'static str {
    match (from_start, onto_finish) {
        (false, false) => "FS",
        (false, true) => "FF",
        (true, false) => "SS",
        (true, true) => "SF",
    }
}

/// What the view keeps between frames: where it is scrolled and how near.
#[derive(Debug, Clone)]
pub struct NetworkView {
    pub offset: Vec2,
    pub zoom: f32,
    /// A relationship being drawn: the activity it comes from, and whether from its start.
    linking: Option<(usize, bool)>,
    /// The layout and the project it was made for.
    cache: Option<(mkperth_engine::core::Project, Layout)>,
}

impl Default for NetworkView {
    fn default() -> Self {
        NetworkView { offset: vec2(16.0, 16.0), zoom: 1.0, linking: None, cache: None }
    }
}

/// What happened in the view this frame: an activity clicked, or double-clicked to open; a
/// relationship drawn from one activity to another, with its kind (`FS`, `SS`, `FF`, `SF`).
#[derive(Debug, Default)]
pub struct NetworkEvents {
    pub clicked: Option<usize>,
    pub open: Option<usize>,
    pub tie: Option<(usize, usize, &'static str)>,
    /// The network asked for as a drawing to print.
    pub print: bool,
}

/// Paints the network in `rect`'s space: drag to move it, Ctrl and the wheel to zoom about the
/// pointer, a click to choose a box, a drag from a box's end onto another to tie them.
pub fn show(ui: &mut egui::Ui, session: &Session, view: &mut NetworkView, selected: Option<usize>) -> NetworkEvents {
    let t = Tokens::get(ui.ctx());
    let mut events = NetworkEvents::default();
    if view.cache.as_ref().is_none_or(|(p, _)| *p != session.project) {
        view.cache = Some((session.project.clone(), layout(session)));
    }
    let Some((_, lay)) = &view.cache else { return events };
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, t.grid_bg);
    // Where each box is now, before this frame's moves (a drag begins where it was pressed).
    let place_now = |i: usize, offset: Vec2, zoom: f32| {
        lay.place.get(i).copied().flatten().map(|(c, r)| {
            let cell = (BOX + GAP) * zoom;
            Rect::from_min_size(rect.min + offset + vec2(c as f32 * cell.x, r as f32 * cell.y), BOX * zoom)
        })
    };
    let n = session.project.activities.len();
    let box_under = |p: egui::Pos2, offset: Vec2, zoom: f32| (0..n).find(|&i| place_now(i, offset, zoom).is_some_and(|b| b.contains(p)));
    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin());
        view.linking = origin
            .and_then(|o| (0..n).find_map(|i| place_now(i, view.offset, view.zoom).and_then(|b| handle_at(b, o, view.zoom)).map(|start| (i, start))));
    }
    if response.dragged() && view.linking.is_none() {
        view.offset += response.drag_delta();
    }
    if let Some(p) = response.hover_pos() {
        let zoom = ui.input(|i| i.zoom_delta());
        if (zoom - 1.0).abs() > f32::EPSILON {
            let new = (view.zoom * zoom).clamp(0.2, 2.5);
            // About the pointer: the point under it stays under it.
            let at = (p - rect.min - view.offset) / view.zoom;
            view.zoom = new;
            view.offset = p - rect.min - at * new;
        } else {
            view.offset += ui.input(|i| i.smooth_scroll_delta);
        }
    }
    let z = view.zoom;
    let cell = (BOX + GAP) * z;
    let corner = |c: usize, r: usize| rect.min + view.offset + vec2(c as f32 * cell.x, r as f32 * cell.y);
    let box_of = |i: usize| lay.place.get(i).copied().flatten().map(|(c, r)| Rect::from_min_size(corner(c, r), BOX * z));
    let schedule = session.schedule.as_ref().ok();
    let acts = &session.project.activities;
    let critical = |i: usize| schedule.and_then(|s| s.activities.get(i)).is_some_and(|s| s.critical);
    let view_rect = rect.expand(BOX.x * z);
    // The arrows: out of the predecessor's side, into the successor's, with an elbow between.
    let index: HashMap<&str, usize> = acts.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    for r in &session.project.relationships {
        let (Some(&a), Some(&b)) = (index.get(r.predecessor.as_str()), index.get(r.successor.as_str())) else { continue };
        let (Some(ra), Some(rb)) = (box_of(a), box_of(b)) else { continue };
        if !view_rect.intersects(ra.union(rb)) {
            continue;
        }
        use mkperth_engine::core::RelationshipType as K;
        let from = if matches!(r.kind, K::StartToStart | K::StartToFinish) { ra.left_center() } else { ra.right_center() };
        let to = if matches!(r.kind, K::FinishToFinish | K::StartToFinish) { rb.right_center() } else { rb.left_center() };
        let color = if critical(a) && critical(b) { t.red } else { t.text_dim.gamma_multiply(0.65) };
        let mid = (from.x + to.x) / 2.0;
        let bend = if to.x > from.x + 8.0 { mid } else { from.x + 10.0 * z };
        let raw = [from, pos2(bend, from.y), pos2(bend, to.y), to];
        let mut points = vec![raw[0]];
        for (p0, (p1, p2)) in raw.iter().zip(raw.iter().skip(1).zip(raw.iter().skip(2))) {
            let (before, after) = (*p0 - *p1, *p2 - *p1);
            let round = (5.0 * z).min(before.length() / 2.0).min(after.length() / 2.0);
            if round > 0.5 {
                let (a, b) = (*p1 + before.normalized() * round, *p1 + after.normalized() * round);
                for k in 0..=4 {
                    let u = k as f32 / 4.0;
                    points.push(a.lerp(*p1, u).lerp(p1.lerp(b, u), u));
                }
            } else {
                points.push(*p1);
            }
        }
        let back = if to.x >= bend { -1.0 } else { 1.0 };
        let head = 5.5 * z.max(0.6);
        points.push(pos2(to.x + back * head * 0.6, to.y));
        painter.add(egui::Shape::line(points, Stroke::new(1.2, color)));
        painter.add(egui::Shape::convex_polygon(
            vec![to, pos2(to.x + back * head, to.y - head * 0.55), pos2(to.x + back * head, to.y + head * 0.55)],
            color,
            Stroke::NONE,
        ));
    }
    // The boxes in view: the ID and name over the dates, the float at the right.
    let pointer = response.interact_pointer_pos();
    let hover = response.hover_pos();
    let mut hit = None;
    for (i, a) in acts.iter().enumerate() {
        let Some(b) = box_of(i) else { continue };
        if !rect.intersects(b) {
            continue;
        }
        let s = schedule.and_then(|s| s.activities.get(i));
        let on = selected == Some(i);
        let hovered = hover.is_some_and(|p| b.contains(p));
        let radius = (crate::theme::RADIUS as f32 * z).clamp(1.0, crate::theme::RADIUS as f32);
        let edge = if critical(i) { t.red.gamma_multiply(0.85) } else { t.border };
        let fill = if on {
            t.accent_soft
        } else if hovered {
            t.hover
        } else {
            t.paper
        };
        painter.rect_filled(b, radius, fill);
        if critical(i) {
            let r = radius.round() as u8;
            let stripe = Rect::from_min_size(b.min, vec2(4.0 * z, b.height()));
            painter.rect_filled(stripe, egui::CornerRadius { nw: r, sw: r, ne: 0, se: 0 }, t.red);
        }
        painter.rect_stroke(b, radius, Stroke::new(if on { 1.8 } else { 1.0 }, if on { t.accent } else { edge }), StrokeKind::Inside);
        if z < 0.45 && b.width() > 28.0 {
            // Far out: the ID alone, as large as reads.
            let size = (12.5 * z).max(9.0).min(b.height() * 0.8);
            painter.with_clip_rect(b.shrink(1.0)).text(b.center(), Align2::CENTER_CENTER, &a.id, FontId::proportional(size), t.text);
        }
        if z >= 0.45 {
            let font = |size: f32| FontId::proportional(size * z);
            let clip = painter.with_clip_rect(b.shrink(2.0));
            let left = b.left() + 10.0 * z;
            crate::fonts::strong(&clip, pos2(left, b.top() + 6.0 * z), Align2::LEFT_TOP, &a.id, 12.5 * z, t.text);
            clip.text(pos2(left, b.top() + 23.0 * z), Align2::LEFT_TOP, &a.name, font(11.5), t.text_dim);
            if let Some(s) = s {
                let dates = format!("{} – {}", show_date(s.early_start), show_date(s.early_finish));
                clip.text(pos2(left, b.bottom() - 6.0 * z), Align2::LEFT_BOTTOM, dates, font(11.0), t.cell_text);
                let float = crate::days_text(s.total_float_minutes, session.project.calendar.day_minutes());
                let color: Color32 = if s.critical { t.red } else { t.text_dim };
                clip.text(
                    pos2(b.right() - 7.0 * z, b.top() + 6.0 * z),
                    Align2::RIGHT_TOP,
                    tr!("network-float", float = float.as_str()),
                    font(11.0),
                    color,
                );
            }
        }
        // The ends a relationship is drawn from, on the box under the pointer and the one
        // being drawn from.
        let near = hover.is_some_and(|p| b.expand(HANDLE_REACH * z).contains(p));
        if near || view.linking.is_some_and(|(from, _)| from == i) {
            for end in [b.left_center(), b.right_center()] {
                let lit = hover.is_some_and(|p| handle_at(b, p, z).is_some() && p.distance(end) <= HANDLE_REACH * z.max(0.6));
                painter.circle(end, HANDLE * z.max(0.6), if lit { t.accent } else { t.paper }, Stroke::new(1.2, t.accent));
            }
        }
        if pointer.is_some_and(|p| b.contains(p)) {
            hit = Some(i);
        }
    }
    // The relationship being drawn: a line from the end it leaves to the pointer, the box it
    // would tie to outlined; let go over a box, it is tied.
    if let Some((from, start)) = view.linking {
        let pointer = pointer.or(hover);
        let target = pointer.and_then(|p| box_under(p, view.offset, view.zoom).filter(|&b| b != from).map(|b| (b, p)));
        if let (Some(b), Some(p)) = (box_of(from), pointer) {
            let end = if start { b.left_center() } else { b.right_center() };
            painter.line_segment([end, p], Stroke::new(1.6, t.accent));
        }
        if let Some((to, p)) = target
            && let Some(b) = box_of(to)
        {
            let onto_finish = p.x > b.center().x;
            painter.rect_stroke(b, 0.0, Stroke::new(2.0, t.accent), StrokeKind::Outside);
            let end = if onto_finish { b.right_center() } else { b.left_center() };
            painter.circle_filled(end, HANDLE * z.max(0.6), t.accent);
            painter.text(b.center_top() - vec2(0.0, 4.0), Align2::CENTER_BOTTOM, tie_kind(start, onto_finish), FontId::proportional(12.0), t.accent);
            if response.drag_stopped() {
                events.tie = Some((from, to, tie_kind(start, onto_finish)));
            }
        }
        if response.drag_stopped() || !response.dragged() {
            view.linking = None;
        }
    }
    if response.clicked() {
        events.clicked = hit;
    }
    if response.double_clicked() {
        events.open = hit;
    }
    // In the bottom-right corner so it stays clear of the top row of nodes: zoom, fit, and print.
    let (columns, rows) = (lay.columns, lay.rows);
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(pos2(rect.right() - 104.0, rect.bottom() - 36.0), vec2(94.0, 28.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = 2.0;
    let paper = egui::Frame::new()
        .fill(t.ribbon)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(crate::theme::RADIUS)
        .shadow(ui.visuals().popup_shadow)
        .inner_margin(egui::Margin::same(3));
    paper.show(&mut bar, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut zoom_by = |ui: &mut egui::Ui, icon, name: String, factor: f32| {
                if crate::icon_button(ui, icon, &name) {
                    let centre = rect.center() - rect.min;
                    let at = (centre - view.offset) / view.zoom;
                    view.zoom = (view.zoom * factor).clamp(0.2, 2.5);
                    view.offset = centre - at * view.zoom;
                }
            };
            zoom_by(ui, crate::icons::Icon::Minus, tr!("network-zoom-out"), 0.8);
            zoom_by(ui, crate::icons::Icon::Plus, tr!("network-zoom-in"), 1.25);
            if crate::icon_button(ui, crate::icons::Icon::Fit, &tr!("network-fit")) {
                let whole = vec2(columns as f32 * (BOX.x + GAP.x), rows as f32 * (BOX.y + GAP.y)) + vec2(32.0, 32.0);
                view.zoom = (rect.width() / whole.x).min(rect.height() / whole.y).clamp(0.2, 1.0);
                view.offset = vec2(16.0, 16.0);
            }
            events.print = crate::icon_button(ui, crate::icons::Icon::Share, &tr!("network-print"));
        });
    });
    if columns == 0 {
        painter.text(rect.center(), Align2::CENTER_CENTER, tr!("network-empty"), FontId::proportional(13.0), t.text_dim);
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's ends and the four kinds drawn between them: from the right dot (its finish) or the
    /// left (its start), onto the other's left half (its start) or right half (its finish).
    #[test]
    fn the_ends_and_the_kinds() {
        let b = Rect::from_min_size(pos2(100.0, 100.0), BOX);
        assert_eq!(handle_at(b, b.left_center() + vec2(3.0, 2.0), 1.0), Some(true));
        assert_eq!(handle_at(b, b.right_center() - vec2(5.0, 0.0), 1.0), Some(false));
        assert_eq!(handle_at(b, b.center(), 1.0), None);
        assert_eq!(handle_at(b, b.right_center() + vec2(20.0, 0.0), 1.0), None);
        assert_eq!([tie_kind(false, false), tie_kind(false, true), tie_kind(true, false), tie_kind(true, true)], ["FS", "FF", "SS", "SF"]);
    }
}
