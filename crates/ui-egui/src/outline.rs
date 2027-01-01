//! The Outline, docked at the left: the project's WBS as a tree, to find a place in a long
//! schedule by. Summaries fold and unfold; a click selects an activity and brings it into view.

use std::collections::BTreeSet;

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2, vec2};
use mkperth_engine::Session;
use mkperth_engine::i18n::tr;

use crate::activities;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

const ROW: f32 = 24.0;
/// How far each level of the WBS stands in from the one above it.
const STEP: f32 = 14.0;

/// The rows in view, as (activity, depth, whether it is a summary): what is under a folded
/// summary is left out.
pub(crate) fn rows(session: &Session, folded: &BTreeSet<String>) -> Vec<(usize, usize, bool)> {
    let all = activities::rows(session);
    let mut shown = Vec::with_capacity(all.len());
    // The depth of the folded summary the rows are under, if any.
    let mut under: Option<usize> = None;
    for (k, &(i, depth)) in all.iter().enumerate() {
        if under.is_some_and(|d| depth > d) {
            continue;
        }
        under = None;
        let summary = all.get(k + 1).is_some_and(|(_, next)| *next > depth);
        if summary && session.project.activities.get(i).is_some_and(|a| folded.contains(&a.id)) {
            under = Some(depth);
        }
        shown.push((i, depth, summary));
    }
    shown
}

/// Draws the outline; the activity clicked, if one was.
pub(crate) fn show(ui: &mut egui::Ui, session: &Session, selected: Option<usize>, folded: &mut BTreeSet<String>) -> Option<usize> {
    let t = Tokens::get(ui.ctx());
    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, response) = ui.allocate_exact_size(vec2(ui.available_width(), theme::BAR), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, tr!("pane-outline")));
    let clip = ui.painter().with_clip_rect(head.shrink2(vec2(10.0, 0.0)).intersect(ui.clip_rect()));
    clip.text(pos2(head.left() + 14.0, head.center().y), Align2::LEFT_CENTER, tr!("pane-outline"), FontId::proportional(12.0), t.text_dim);
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, Stroke::new(1.0, t.border));
    ui.add_space(4.0);

    let rows = rows(session, folded);
    let mut clicked = None;
    let mut turned = None;
    egui::ScrollArea::vertical().id_salt("outline").auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
        for &(i, depth, summary) in rows.get(range).unwrap_or_default() {
            let Some(a) = session.project.activities.get(i) else { continue };
            let on = selected == Some(i);
            let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::TreeItem, true, on, format!("{}: {}", a.id, a.name)));
            let painter = ui.painter();
            let tint = rect.shrink2(vec2(4.0, 0.0));
            if on {
                painter.rect_filled(tint, theme::RADIUS, t.pressed);
            } else if response.hovered() {
                painter.rect_filled(tint, theme::RADIUS, t.hover);
            }
            let left = rect.left() + 10.0;
            // A fine guide down each level the row is under.
            for level in 0..depth {
                painter.vline((left + STEP * level as f32 + 6.0).round() + 0.5, rect.y_range(), Stroke::new(1.0, t.border.gamma_multiply(0.7)));
            }
            let x = left + STEP * depth as f32;
            let mark = Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(9.0, 9.0));
            if summary {
                let shut = folded.contains(&a.id);
                icons::paint_mono(painter, mark, if shut { Icon::ChevronRight } else { Icon::ChevronDown }, t.text_dim);
            }
            // An activity is its name alone: what is critical, the chart says.
            let ink = if on || summary { t.text } else { t.text.lerp_to_gamma(t.text_dim, 0.45) };
            let at = x + if !summary && depth > 0 { 6.0 } else { 18.0 };
            let mut job = egui::text::LayoutJob::simple_singleline(a.name.clone(), FontId::proportional(12.5), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width((tint.right() - 6.0 - at).max(0.0));
            let galley = painter.layout_job(job);
            painter.galley(pos2(at, rect.center().y - galley.size().y / 2.0), galley, ink);
            if response.clicked() {
                // The chevron folds; the rest of the row selects.
                let on_mark = response.interact_pointer_pos().is_some_and(|p| p.x < x + 16.0);
                if summary && on_mark {
                    turned = Some(a.id.clone());
                } else {
                    clicked = Some(i);
                }
            }
            if summary && response.double_clicked() {
                turned = Some(a.id.clone());
            }
        }
    });
    if let Some(id) = turned
        && !folded.remove(&id)
    {
        folded.insert(id);
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folded_summary_hides_what_is_under_it_alone() {
        let s = Session::default();
        let all = rows(&s, &BTreeSet::new());
        assert_eq!(all.len(), s.project.activities.len());
        let folded: BTreeSet<String> = std::iter::once("W1".to_string()).collect();
        let ids: Vec<&str> = rows(&s, &folded).iter().map(|(i, _, _)| s.project.activities[*i].id.as_str()).collect();
        assert_eq!(ids.first(), Some(&"W1"));
        assert_eq!(ids.get(1), Some(&"W2"), "W1's activities are folded away");
        assert!(ids.contains(&"B10"), "W2's stay");
    }
}
