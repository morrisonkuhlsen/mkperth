//! The Activities view: the activity table beside the Gantt chart, one row per activity in WBS
//! order, only the visible rows painted, the table and the chart scrolling together.

use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use mkperth_engine::Session;
use mkperth_engine::core::{ActivityKind, Date, RelationshipType};
use mkperth_engine::i18n::tr;
use mkperth_engine::sched::{Scheduled, Status};

use crate::show_date;
use crate::theme::Tokens;

/// A row's height, comfortable; compact rows are shorter.
const ROW: f32 = 28.0;
const ROW_COMPACT: f32 = 24.0;
pub(crate) const HEADER: f32 = 40.0;

/// The table's columns: a message id and a width. The ID and the name are always shown.
pub const COLUMNS: [(&str, f32); 18] = [
    ("col-id", 64.0),
    ("col-name", 220.0),
    ("col-duration", 60.0),
    ("col-early-start", 84.0),
    ("col-early-finish", 84.0),
    ("col-late-start", 84.0),
    ("col-late-finish", 84.0),
    ("col-total-float", 88.0),
    ("col-free-float", 88.0),
    ("col-bl-start", 84.0),
    ("col-bl-finish", 84.0),
    ("col-start-variance", 72.0),
    ("col-finish-variance", 72.0),
    ("col-duration-variance", 72.0),
    ("col-budget-cost", 96.0),
    ("col-actual-cost", 96.0),
    ("col-at-completion-cost", 96.0),
    ("col-cost-variance", 96.0),
];

/// The columns of figures, aligned at the right: the duration, the floats, the variances and the
/// costs.
fn numeric(k: usize) -> bool {
    matches!(k, 2 | 7 | 8 | 11..=17)
}

/// The columns hidden at first, until asked for: the late dates and the free float, the
/// baseline's and the costs.
pub const HIDDEN: [bool; 18] = [false, false, false, false, false, true, true, false, true, true, true, true, true, true, true, true, true, true];

/// A table cell that can be edited in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Id,
    Name,
    Duration,
    /// The start and the finish, picked from a month of days or typed.
    Start,
    Finish,
}

/// The cell being edited: the activity's index, the column, the text so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editing {
    pub index: usize,
    pub column: Column,
    pub text: String,
}

/// What a row's context menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowAction {
    AddAfter,
    Delete,
    Comment,
    Details,
}

/// What dragging a bar changes: the whole bar (its start, the finish following), its start (the
/// finish kept) or its finish (the start kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarMode {
    Move,
    Start,
    Finish,
}

/// A bar dragged and let go: its activity, what moved, and the days it now starts and finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarEdit {
    pub index: usize,
    pub mode: BarMode,
    pub start: Date,
    pub finish: Date,
}

/// A bar being dragged: where the press began, and the days it started and finished on.
#[derive(Debug, Clone, Copy)]
struct BarDrag {
    index: usize,
    mode: BarMode,
    x: f32,
    start: i32,
    finish: i32,
}

impl BarDrag {
    /// The days it starts and finishes on with the pointer at `x`, a day being `scale` wide.
    fn days(&self, x: f32, scale: f32) -> (i32, i32) {
        let moved = ((x - self.x) / scale.max(0.1)).round() as i32;
        match self.mode {
            BarMode::Move => (self.start + moved, self.finish + moved),
            BarMode::Start => ((self.start + moved).min(self.finish), self.finish),
            BarMode::Finish => (self.start, (self.finish + moved).max(self.start)),
        }
    }
}

/// What happened in the view this frame.
#[derive(Debug, Default)]
pub(crate) struct Events {
    pub clicked: Option<usize>,
    /// Rows chosen together: dragged over (rows in the table, bars in the chart), or a click with
    /// Shift from the selected row.
    pub marked: Option<Vec<usize>>,
    /// A click with Ctrl (⌘): the row joins the selection, or leaves it.
    pub toggled: Option<usize>,
    /// A double click on a bar: its activity's details.
    pub open: Option<usize>,
    /// A double click on a day (on the ruler's days or the chart away from a bar), and on the
    /// ruler's months: a band, or a marked month, to add there; with where it was.
    pub add_band: Option<(Date, egui::Pos2)>,
    pub add_month: Option<(Date, egui::Pos2)>,
    /// What a row's context menu asked for, on which row.
    pub menu: Option<(usize, RowAction)>,
    /// A bar dragged to new days.
    pub bar: Option<BarEdit>,
    /// An edit to make: the activity's index, the column, the new text.
    pub commit: Option<(usize, Column, String)>,
    /// The table's width settled at its edge (`None`, its columns' own), to keep for the next run.
    pub table_width: Option<Option<f32>>,
}

/// What the view shows, from the toolbar, the View menu and the Filters pane.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub critical_only: bool,
    pub late_bars: bool,
    /// Relationship lines between the bars.
    pub links: bool,
    /// The time scale in points per day; `None` fits the whole project in the chart.
    pub scale: Option<f32>,
    /// Days scrolled past the chart's first day (with a set scale).
    pub offset: f32,
    /// Rows whose ID or name holds this text (any case), with their summaries.
    pub search: String,
    /// The columns hidden, by their place in `COLUMNS`.
    pub hidden: [bool; 18],
    /// The baseline in use as thin bars under the schedule's.
    pub baseline_bars: bool,
    /// Every other row tinted, as spreadsheets band them.
    pub striped: bool,
    /// The whole table hidden: the chart takes its width, the names beside the bars.
    pub table_hidden: bool,
    /// Today, drawn as a line on the chart.
    pub today: Option<Date>,
    /// A day to bring into view (a quarter in from the chart's left), once.
    pub goto: Option<Date>,
    /// An activity whose row to bring into view, once.
    pub goto_row: Option<usize>,
    /// The project's own columns shown after the others: activity codes and user-defined fields.
    pub custom_columns: Vec<Custom>,
    /// The rows in bands, one for each value of a code or a field, instead of the WBS.
    pub group_by: Option<Custom>,
    /// What the rows are sorted by, among their siblings (or in their band), and whether downwards.
    pub sort: Option<(SortBy, bool)>,
    /// The table's width, dragged at its edge with the chart; `None` is the columns' own.
    pub table_width: Option<f32>,
    /// Shorter rows, more of them in view.
    pub compact: bool,
    /// A relationship pointed at in the calculation: (the activity, the one at its other end),
    /// lit on the chart with the other's bar.
    pub focus: Option<(usize, usize)>,
    /// Only the activities with this value of this code, or a value under it: (code, value).
    pub code_filter: Option<(String, String)>,
}

/// A column of the project's own: an activity code's or a user-defined field's, by its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Custom {
    Code(String),
    Field(String),
}

impl Custom {
    pub fn name(&self) -> &str {
        match self {
            Custom::Code(n) | Custom::Field(n) => n,
        }
    }
}

/// What the rows are sorted by: one of the table's own columns (by its place in `COLUMNS`), or a
/// code's or a field's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortBy {
    Column(usize),
    Custom(Custom),
}

/// The width of a code's or a field's column.
const CUSTOM_WIDTH: f32 = 110.0;
/// The table's own columns rows can be sorted by: ID to free float.
const SORTABLE: usize = 9;
/// Rows from here on are band titles when the rows are grouped: `BAND + n` is the nth band.
pub(crate) const BAND: usize = usize::MAX / 2;

/// A field's value as the table shows it.
pub(crate) fn field_text(v: &mkperth_engine::core::FieldValue, currency: &str) -> String {
    use mkperth_engine::core::FieldValue;
    match v {
        FieldValue::Text(t) => t.clone(),
        FieldValue::Number(n) => mkperth_engine::i18n::decimal(format!("{:.6}", *n as f64 / 1e6).trim_end_matches('0').trim_end_matches('.')),
        FieldValue::Integer(n) => n.to_string(),
        FieldValue::Cost(c) => crate::costs_ui::money_text(*c, currency),
        FieldValue::Date(d) => show_date(*d),
        FieldValue::Indicator(i) => tr!(&format!("indicator-{}", i.code())),
    }
}

/// An activity's value of a code or a field, as the table shows it.
fn custom_text(project: &mkperth_engine::core::Project, a: &mkperth_engine::core::Activity, c: &Custom) -> String {
    match c {
        Custom::Code(n) => a.codes.get(n).cloned().unwrap_or_default(),
        Custom::Field(n) => a.fields.get(n).map(|v| field_text(v, &project.currency)).unwrap_or_default(),
    }
}

/// Where a code's value comes in the code's own order; none after every value.
fn code_rank(project: &mkperth_engine::core::Project, code: &str, value: Option<&String>) -> usize {
    let values = project.classification.code(code).map(|c| c.values.as_slice()).unwrap_or_default();
    value.and_then(|v| values.iter().position(|x| x.code == *v)).unwrap_or(usize::MAX)
}

/// How two activities compare by `by`; none comes after any value.
fn compare(session: &Session, i: usize, j: usize, by: &SortBy) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let acts = &session.project.activities;
    let (Some(a), Some(b)) = (acts.get(i), acts.get(j)) else { return Ordering::Equal };
    let s = session.schedule.as_ref().ok();
    let (sa, sb) = (s.and_then(|s| s.activities.get(i)), s.and_then(|s| s.activities.get(j)));
    match by {
        SortBy::Column(0) => a.id.cmp(&b.id),
        SortBy::Column(1) => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        SortBy::Column(2) => a.working_minutes(480).cmp(&b.working_minutes(480)),
        SortBy::Column(k) => match (sa, sb) {
            (Some(x), Some(y)) => match k {
                3 => x.early_start.cmp(&y.early_start),
                4 => x.early_finish.cmp(&y.early_finish),
                5 => x.late_start.cmp(&y.late_start),
                6 => x.late_finish.cmp(&y.late_finish),
                7 => x.total_float_minutes.cmp(&y.total_float_minutes),
                8 => x.free_float_minutes.cmp(&y.free_float_minutes),
                _ => Ordering::Equal,
            },
            _ => Ordering::Equal,
        },
        SortBy::Custom(Custom::Code(n)) => code_rank(&session.project, n, a.codes.get(n)).cmp(&code_rank(&session.project, n, b.codes.get(n))),
        SortBy::Custom(Custom::Field(n)) => match (a.fields.get(n), b.fields.get(n)) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        },
    }
}

/// The activity holds `value` of `code`, or a value under it.
fn has_code(project: &mkperth_engine::core::Project, a: &mkperth_engine::core::Activity, code: &str, value: &str) -> bool {
    let Some(mut at) = a.codes.get(code).cloned() else { return false };
    let values = project.classification.code(code).map(|c| c.values.as_slice()).unwrap_or_default();
    // Up the values' hierarchy, never further than there are values.
    for _ in 0..=values.len() {
        if at == value {
            return true;
        }
        match values.iter().find(|v| v.code == at).and_then(|v| v.parent.clone()) {
            Some(parent) => at = parent,
            None => return false,
        }
    }
    false
}

impl Options {
    /// A row's height in points.
    pub fn row_height(&self) -> f32 {
        if self.compact { ROW_COMPACT } else { ROW }
    }

    /// The columns shown: their place in `COLUMNS`, message id and width.
    /// A code's or a field's column comes after them, at `COLUMNS.len()` and on, its title its
    /// own name (the message id is empty).
    pub fn columns(&self) -> Vec<(usize, &'static str, f32)> {
        COLUMNS
            .iter()
            .enumerate()
            .filter(|(k, _)| *k < 2 || !self.hidden.get(*k).copied().unwrap_or(false))
            .map(|(k, (id, w))| (k, *id, *w))
            .chain((0..self.custom_columns.len()).map(|n| (COLUMNS.len() + n, "", CUSTOM_WIDTH)))
            .collect()
    }

    /// What the column at `k` (as `columns` gives it) sorts by, if it can sort.
    pub fn sort_key(&self, k: usize) -> Option<SortBy> {
        if k < SORTABLE {
            Some(SortBy::Column(k))
        } else {
            k.checked_sub(COLUMNS.len()).and_then(|n| self.custom_columns.get(n)).map(|c| SortBy::Custom(c.clone()))
        }
    }
}

/// A note's colour: its own (`#rrggbb`), else the one given.
pub(crate) fn note_color(hex: &str, fallback: egui::Color32) -> egui::Color32 {
    let digits = hex.strip_prefix('#').filter(|h| h.len() == 6);
    let part = |k: usize| digits.and_then(|h| h.get(k..k + 2)).and_then(|p| u8::from_str_radix(p, 16).ok());
    match (part(0), part(2), part(4)) {
        (Some(r), Some(g), Some(b)) => egui::Color32::from_rgb(r, g, b),
        _ => fallback,
    }
}

/// The narrowest and the widest a day may be drawn, in points.
pub const MIN_SCALE: f32 = 0.5;
pub const MAX_SCALE: f32 = 80.0;

/// The narrowest the table may be dragged (its ID column), and the chart beside it.
const MIN_TABLE: f32 = 84.0;
pub(crate) const MIN_CHART: f32 = 120.0;
/// How far an arrow key moves the table's edge.
const EDGE_STEP: f32 = 8.0;

/// Which activities are summaries (have children), in one pass.
pub(crate) fn summaries(acts: &[mkperth_engine::core::Activity]) -> Vec<bool> {
    let parents: std::collections::HashSet<&str> = acts.iter().filter_map(|a| a.parent.as_deref()).collect();
    acts.iter().map(|a| parents.contains(a.id.as_str())).collect()
}

/// The rows: each activity's index and its depth in the WBS, depth first.
pub(crate) fn rows(session: &Session) -> Vec<(usize, usize)> {
    rows_sorted(session, None)
}

/// The rows in the WBS, each summary's children (and the top level) in the order `by` gives,
/// downwards when asked; the WBS's own order where it doesn't tell them apart.
fn rows_sorted(session: &Session, by: Option<&(SortBy, bool)>) -> Vec<(usize, usize)> {
    let acts = &session.project.activities;
    let index: std::collections::HashMap<&str, usize> = acts.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); acts.len()];
    let mut top = Vec::new();
    for (i, a) in acts.iter().enumerate() {
        match a.parent.as_deref().and_then(|p| index.get(p)) {
            Some(&p) if p != i => {
                if let Some(c) = children.get_mut(p) {
                    c.push(i);
                }
            }
            _ => top.push(i),
        }
    }
    if let Some((key, down)) = by {
        let order = |a: &usize, b: &usize| {
            let o = compare(session, *a, *b, key);
            if *down { o.reverse() } else { o }
        };
        top.sort_by(order);
        for c in &mut children {
            c.sort_by(order);
        }
    }
    // Without recursion; a node is never visited twice, so a loop can't trap it.
    let mut out = Vec::with_capacity(acts.len());
    let mut seen = vec![false; acts.len()];
    let mut stack: Vec<(usize, usize)> = top.into_iter().rev().map(|i| (i, 0)).collect();
    while let Some((i, depth)) = stack.pop() {
        if seen.get(i).copied().unwrap_or(true) {
            continue;
        }
        if let Some(s) = seen.get_mut(i) {
            *s = true;
        }
        out.push((i, depth));
        for &c in children.get(i).map_or(&[][..], Vec::as_slice).iter().rev() {
            stack.push((c, depth + 1));
        }
    }
    out
}

/// The rows the options let through: an activity that matches, and the summaries above it.
#[cfg(test)]
pub(crate) fn visible(session: &Session, options: &Options) -> Vec<(usize, usize)> {
    layout(session, options).0
}

/// The rows shown and, when they are grouped, the bands' titles. Grouped, the activities with
/// none under them come in a band for each value (in the code's order, or the field's values in
/// order; none last), `BAND + n` heading the nth; else they keep the WBS with their summaries.
/// Either way only those the filters keep, sorted as asked.
pub(crate) fn layout(session: &Session, options: &Options) -> (Vec<(usize, usize)>, Vec<String>) {
    let all = rows_sorted(session, options.sort.as_ref());
    let Ok(schedule) = &session.schedule else { return (all, Vec::new()) };
    let p = &session.project;
    let needle = options.search.trim().to_lowercase();
    let acts = &p.activities;
    let summary = summaries(acts);
    let matches = |i: usize| {
        let (Some(a), Some(s)) = (acts.get(i), schedule.activities.get(i)) else { return false };
        (!options.critical_only || s.critical)
            && (needle.is_empty() || a.id.to_lowercase().contains(&needle) || a.name.to_lowercase().contains(&needle))
            && options.code_filter.as_ref().is_none_or(|(code, value)| has_code(p, a, code, value))
    };
    if let Some(group) = &options.group_by {
        // The leaves kept, in the sorted WBS's order, each with its band's key.
        let leaves: Vec<usize> = all.iter().map(|(i, _)| *i).filter(|&i| summary.get(i) == Some(&false) && matches(i)).collect();
        type Key = (usize, bool, Option<mkperth_engine::core::FieldValue>);
        let mut keys: Vec<(Key, String)> = Vec::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        let key_of = |i: usize| -> (usize, Option<mkperth_engine::core::FieldValue>, String) {
            let Some(a) = acts.get(i) else { return (usize::MAX, None, String::new()) };
            match group {
                Custom::Code(n) => (code_rank(p, n, a.codes.get(n)), None, a.codes.get(n).cloned().unwrap_or_default()),
                Custom::Field(n) => (0, a.fields.get(n).cloned(), a.fields.get(n).map(|v| field_text(v, &p.currency)).unwrap_or_default()),
            }
        };
        let mut keyed: Vec<(Key, String, usize)> = leaves
            .into_iter()
            .map(|i| {
                let (rank, value, text) = key_of(i);
                let none = match group {
                    Custom::Code(_) => rank == usize::MAX,
                    Custom::Field(_) => value.is_none(),
                };
                ((rank, none, value), text, i)
            })
            .collect();
        // By the band's key, then as sorted (a stable sort keeps the WBS's or the asked order).
        keyed.sort_by(|a, b| (a.0.1, a.0.0, &a.0.2).cmp(&(b.0.1, b.0.0, &b.0.2)));
        for (key, text, i) in keyed {
            match keys.last() {
                Some((k, _)) if *k == key => {
                    if let Some(m) = members.last_mut() {
                        m.push(i);
                    }
                }
                _ => {
                    keys.push((key, text));
                    members.push(vec![i]);
                }
            }
        }
        let mut rows = Vec::new();
        let mut titles = Vec::new();
        for (n, ((_, text), list)) in keys.into_iter().zip(members).enumerate() {
            let value = if text.is_empty() {
                tr!("group-none")
            } else {
                match group {
                    Custom::Code(c) => {
                        let description = p
                            .classification
                            .code(c)
                            .and_then(|code| code.values.iter().find(|v| v.code == text))
                            .map(|v| v.description.clone())
                            .unwrap_or_default();
                        if description.is_empty() { text } else { format!("{text} — {description}") }
                    }
                    Custom::Field(_) => text,
                }
            };
            titles.push(format!("{}: {value} ({})", group.name(), list.len()));
            rows.push((BAND + n, 0));
            rows.extend(list.into_iter().map(|i| (i, 1)));
        }
        return (rows, titles);
    }
    let mut keep = vec![false; acts.len()];
    let index: std::collections::HashMap<&str, usize> = acts.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    for i in 0..acts.len() {
        if summary.get(i) == Some(&false) && matches(i) {
            // The activity and every summary above it.
            let mut at = Some(i);
            let mut steps = 0;
            while let Some(k) = at {
                if keep.get(k) == Some(&true) || steps > acts.len() {
                    break;
                }
                if let Some(slot) = keep.get_mut(k) {
                    *slot = true;
                }
                at = acts.get(k).and_then(|a| a.parent.as_deref()).and_then(|p| index.get(p).copied());
                steps += 1;
            }
        }
    }
    (all.into_iter().filter(|(i, _)| keep.get(*i) == Some(&true)).collect(), Vec::new())
}

/// Paints the view in the space given. A double click on an ID, a name or a duration edits it in
/// place: Enter or leaving the cell keeps the text, Esc drops it. Presenting, the table's edge
/// with the chart stays where it is.
/// A short column name with its first letter a capital.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

pub(crate) fn show(
    ui: &mut egui::Ui,
    session: &Session,
    options: &mut Options,
    selected: Option<usize>,
    marked: &std::collections::BTreeSet<usize>,
    editing: &mut Option<Editing>,
    presenting: bool,
) -> Events {
    let t = Tokens::get(ui.ctx());
    let mut events = Events::default();
    let Ok(schedule) = &session.schedule else { return events };
    let (rows, bands) = layout(session, options);
    let acts = &session.project.activities;
    let s_of = |i: usize| schedule.activities.get(i);
    // The baseline in use: each activity's frozen dates, and its variances.
    let baseline: std::collections::HashMap<&str, &mkperth_engine::core::BaselineActivity> =
        session.project.baseline().map(|b| b.activities.iter().map(|x| (x.id.as_str(), x)).collect()).unwrap_or_default();
    let compared = !baseline.is_empty() && (options.baseline_bars || (9..14).any(|k| !options.hidden.get(k).copied().unwrap_or(true)));
    let variances = if compared || !options.hidden.get(17).copied().unwrap_or(true) {
        mkperth_engine::sched::variances(&session.project, schedule)
    } else {
        Vec::new()
    };
    // The costs, when a cost column is shown.
    let costs = if (14..17).any(|k| !options.hidden.get(k).copied().unwrap_or(true)) {
        mkperth_engine::sched::costs(&session.project, schedule)
    } else {
        Vec::new()
    };
    let full = ui.available_rect_before_wrap();
    let row_h = options.row_height();
    let mut columns = if options.table_hidden { Vec::new() } else { options.columns() };
    let natural: f32 = columns.iter().map(|(_, _, w)| w).sum();
    // The table as wide as it was dragged, never so wide the chart has no room: wider, the name
    // column takes the room gained; narrower, the columns at the right are cut where it ends.
    let widest = (full.width() - MIN_CHART).max(MIN_TABLE);
    let table_width =
        if columns.is_empty() { 0.0 } else { options.table_width.filter(|w| w.is_finite()).unwrap_or(natural).clamp(MIN_TABLE, widest) };
    if let Some(name) = columns.iter_mut().find(|(k, _, _)| *k == 1) {
        name.2 += (table_width - natural).max(0.0);
    }
    // Where a column starts, if shown.
    let left_of = |k: usize| columns.iter().position(|(c, _, _)| *c == k).map(|n| columns.iter().take(n).map(|(_, _, w)| w).sum::<f32>());
    let chart_left = full.left() + table_width + 1.0;
    let chart_width = (full.right() - chart_left).max(60.0);
    let mut first = session.project.start;
    let mut last = schedule.finish;
    for a in &schedule.activities {
        first = first.min(a.early_start).min(a.late_start);
        last = last.max(a.late_finish).max(a.early_finish);
    }
    let from = first.days() - 2;
    let days = (last.days() + 4 - from).max(7);
    // The time scale: the whole project fitted, or a scale the person chose and scrolled.
    let fit = chart_width / days as f32;
    let chart_area = Rect::from_min_max(pos2(chart_left, full.top()), full.max);
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|p| chart_area.contains(*p));
    if let Some(p) = pointer {
        let (zoom, pan) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta.x));
        let scale = options.scale.unwrap_or(fit);
        if (zoom - 1.0).abs() > f32::EPSILON {
            // Ctrl and the wheel (or a pinch): zoom about the day under the pointer.
            let day = options.offset + (p.x - chart_left) / scale;
            let new = (scale * zoom).clamp(MIN_SCALE, MAX_SCALE);
            options.scale = Some(new);
            options.offset = day - (p.x - chart_left) / new;
        } else if pan.abs() > 0.0 && options.scale.is_some() {
            // Shift and the wheel, or a sideways swipe: scroll in time.
            options.offset -= pan / scale;
        }
    }
    let scale = options.scale.unwrap_or(fit);
    // Never scrolled past either end.
    let visible_days = chart_width / scale;
    // A day asked for: a quarter in from the left (a fitted chart shows every day already).
    if let Some(d) = options.goto.take()
        && options.scale.is_some()
    {
        options.offset = (d.days() - from) as f32 - visible_days * 0.25;
    }
    options.offset = if options.scale.is_none() { 0.0 } else { options.offset.clamp(0.0, (days as f32 - visible_days).max(0.0)) };
    let offset = options.offset;
    let x_of = |d: i32, left: f32| left + ((d - from) as f32 - offset) * scale;
    // Only the days in view are drawn.
    let first_day = offset.floor() as i32;
    let last_day = (offset + visible_days).ceil() as i32 + 1;

    // The header: column titles; months, weeks and days over the chart, as the scale allows.
    let (header, header_response) = ui.allocate_exact_size(vec2(full.width(), HEADER), Sense::click_and_drag());
    let painter = ui.painter_at(header);
    painter.rect_filled(header, 0.0, t.header_bg);
    painter.hline(header.x_range(), header.bottom(), Stroke::new(1.0, t.header_line));
    let mut x = header.left();
    for &(k, id, w) in &columns {
        let cell = Rect::from_min_size(pos2(x, header.top()), vec2(w, HEADER));
        // A column's title is a short name, the whole one in its hint and for screen readers; a
        // code's or a field's column is named with its own name.
        let custom = k.checked_sub(COLUMNS.len()).and_then(|n| options.custom_columns.get(n));
        let (name, short) = match custom {
            Some(c) => (c.name().to_string(), c.name().to_string()),
            None if k == 0 => (tr!(id), tr!("col-id-short").to_uppercase()),
            None => (tr!(id), capital(&tr!(&format!("{id}-short")))),
        };
        // The column the rows are sorted by: a small triangle at its right, up or down.
        let sorted = options.sort.as_ref().filter(|(by, _)| options.sort_key(k).as_ref() == Some(by)).map(|(_, down)| *down);
        // Room at the right for the sort's triangle, or for a figure's margin.
        let room = if sorted.is_some() { 20.0 } else { 9.0 };
        let clip = cell.shrink(1.0).intersect(Rect::from_min_max(header.min, pos2(chart_left - 1.0, header.bottom())));
        let sortable = options.sort_key(k).is_some();
        let hovered = sortable && clip.width() > 4.0 && header_response.hover_pos().is_some_and(|p| clip.contains(p));
        if hovered {
            painter.rect_filled(clip, 0.0, t.hover.gamma_multiply(0.55));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let clipped = painter.with_clip_rect(clip);
        // Figures' titles at the right, over their figures; the others at the left.
        let ink = if hovered || sorted.is_some() { t.text } else { t.header_text };
        let mut job = egui::text::LayoutJob::simple_singleline(short, FontId::proportional(12.0), ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width((w - room - 6.0).max(1.0));
        let title = painter.layout_job(job);
        let right = x + w - room;
        let x_title = if numeric(k) { right - title.size().x } else { x + 8.0 };
        clipped.galley(pos2(x_title, header.center().y - title.size().y / 2.0), title, ink);
        if let Some(down) = sorted {
            let c = pos2(x + w - 9.0, header.center().y);
            let (tip, base) = if down { (c.y + 3.0, c.y - 2.0) } else { (c.y - 3.0, c.y + 2.0) };
            clipped.add(egui::Shape::convex_polygon(vec![pos2(c.x - 4.0, base), pos2(c.x + 4.0, base), pos2(c.x, tip)], t.accent, Stroke::NONE));
        }
        // The whole name: a hint under the pointer, and the title screen readers say.
        if clip.width() > 4.0 {
            let title = ui.interact(clip, ui.scope_id().with(("column-title", k)), Sense::hover());
            title.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, &name));
            title.on_hover_text(name);
        }
        x += w;
    }
    // The ruler's two tiers, parted by a hairline; the table parted from the chart by another.
    painter.hline(chart_left..=header.right(), header.center().y, Stroke::new(1.0, t.gridline));
    // A click on a column's title sorts the rows by it: upwards, then downwards, then as they were.
    if header_response.clicked()
        && let Some(p) = header_response.interact_pointer_pos().filter(|p| p.x < chart_left)
    {
        let mut at = header.left();
        for &(k, _, w) in &columns {
            if p.x >= at
                && p.x < at + w
                && let Some(key) = options.sort_key(k)
            {
                options.sort = match options.sort.take() {
                    Some((by, false)) if by == key => Some((by, true)),
                    Some((by, true)) if by == key => None,
                    _ => Some((key, false)),
                };
            }
            at += w;
        }
    }
    // Dragging the dates scrolls in time.
    if header_response.dragged() && header_response.interact_pointer_pos().is_some_and(|p| p.x > chart_left) {
        if options.scale.is_none() {
            options.scale = Some(scale);
        }
        options.offset -= header_response.drag_delta().x / scale;
    }
    // The day under `x` on the chart.
    let day_at = |x: f32| Date::from_days(from + (offset + (x - chart_left) / scale).floor() as i32);
    // A double click on the ruler: on its months, the month to mark; on its days, a band there.
    if header_response.double_clicked()
        && let Some(p) = header_response.interact_pointer_pos().or(header_response.hover_pos()).filter(|p| p.x > chart_left)
        && let Some(d) = day_at(p.x)
    {
        if p.y < header.center().y {
            let (y, m, _) = d.ymd();
            events.add_month = Date::from_ymd(y, m, 1).map(|first| (first, p));
        } else {
            events.add_band = Some((d, p));
        }
    }
    let chart_header = painter.with_clip_rect(Rect::from_min_max(pos2(chart_left, header.top()), header.max));
    if let Some(d) = session.project.data_date {
        let xd = x_of(d.days(), chart_left);
        chart_header.vline(xd, header.y_range(), Stroke::new(1.5, t.green.gamma_multiply(0.7)));
    }
    // Today, at the middle of its day: on the ruler's days, its number on a red tag.
    let today_x = options.today.map(|d| (d, x_of(d.days(), chart_left) + scale / 2.0));
    let mut month_end = f32::NEG_INFINITY;
    let mut last_year: Option<i32> = None;
    for k in first_day.max(0)..=last_day.min(days) {
        let Some(d) = Date::from_days(from + k) else { continue };
        let (y, m, day) = d.ymd();
        let xd = x_of(d.days(), chart_left);
        // A month's name at its first day (the first one in view at the left edge), when it
        // doesn't run into the one before. Repeat the year only on January, the first visible
        // month, marked months, or when the month column is wide enough.
        if day == 1 || k == first_day.max(0) {
            let mark = session.project.month_marks.iter().find(|x| x.month.ymd().0 == y && x.month.ymd().1 == m);
            let next_date = Date::from_ymd(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1);
            let next_x = next_date.map(|n| x_of(n.days(), chart_left));
            let at = if day == 1 { xd } else { xd.max(chart_left) };
            let span = next_x.map_or(f32::INFINITY, |n| n - at);
            // A marked month: a line along the foot of its strip of the ruler.
            if let Some(x) = mark {
                let color = note_color(&x.color, t.red);
                let first = x.month.days();
                let next = next_date.map_or(first + 31, |n| n.days());
                let strip = Rect::from_min_max(pos2(x_of(first, chart_left), header.top()), pos2(x_of(next, chart_left), header.center().y));
                chart_header.hline(strip.x_range(), strip.bottom() - 1.0, Stroke::new(1.5, color.gamma_multiply(0.75)));
            }
            // Only draw the month divider if it won't cut through a preceding month's label.
            if day == 1 && xd >= month_end - 2.0 {
                chart_header.vline(xd, header.top()..=header.center().y, Stroke::new(1.0, t.gridline));
            }
            let month_name = tr!(&format!("month-{m}"));
            let show_year = last_year != Some(y) || m == 1 || mark.is_some() || span >= 68.0;
            let text = match mark.filter(|x| !x.name.is_empty()) {
                Some(x) => format!("{month_name} {y} · {}", x.name),
                None if show_year => format!("{month_name} {y}"),
                None => month_name,
            };
            let galley = chart_header.layout_no_wrap(text, FontId::proportional(12.0), t.header_text);
            // The name held at the left edge gives way to the next month's when they'd meet.
            let crowded = day != 1 && next_x.is_some_and(|n| n < at + 4.0 + galley.size().x + 6.0);
            if at + 4.0 >= month_end && !crowded {
                month_end = at + 4.0 + galley.size().x + 8.0;
                last_year = Some(y);
                chart_header.galley(pos2(at + 4.0, header.top() + 11.0 - galley.size().y / 2.0), galley, t.header_text);
            }
        }
        // Every day when a day is wide; Mondays when a week is.
        let every_day = scale >= 18.0;
        if every_day || (d.weekday().index() == 0 && scale * 7.0 >= 22.0) {
            chart_header.text(pos2(xd + 3.0, header.bottom() - 10.0), Align2::LEFT_CENTER, day.to_string(), FontId::proportional(11.0), t.text_dim);
        }
    }
    if let Some((d, xd)) = today_x {
        let galley = chart_header.layout_no_wrap(d.ymd().2.to_string(), FontId::proportional(10.5), crate::theme::on_accent(&t));
        let tag = Rect::from_center_size(pos2(xd, header.bottom() - 10.0), galley.size() + vec2(8.0, 2.0));
        chart_header.vline(xd, header.center().y..=tag.top(), Stroke::new(1.0, t.accent.gamma_multiply(0.6)));
        chart_header.rect_filled(tag, 4.0, t.accent);
        chart_header.galley(tag.center() - galley.size() / 2.0, galley, crate::theme::on_accent(&t));
    }

    let calendar = &session.project.calendar;
    let data_date = session.project.data_date;
    let row_of: std::collections::HashMap<usize, usize> = rows.iter().enumerate().map(|(n, &(i, _))| (i, n)).collect();
    let index_of: std::collections::HashMap<&str, usize> = acts.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    let summary_of = summaries(acts);
    // Activities with a thread of comments still open: a mark in their ID's corner.
    let commented: std::collections::HashSet<&str> =
        session.project.comments.iter().filter(|c| c.reply_to.is_none() && !c.resolved).map(|c| c.activity.as_str()).collect();
    let is_summary = |i: usize| summary_of.get(i).copied().unwrap_or(false);
    let mut clicked = None;
    let mut double = None;
    // A rectangle dragged over the rows: from where the press began to the pointer now.
    let band_id = egui::Id::unique("activities-drag-select");
    let pointer_now = ui.input(|i| i.pointer.latest_pos());
    let band = ui.data(|d| d.get_temp::<egui::Pos2>(band_id)).zip(pointer_now).map(|(a, b)| Rect::from_two_pos(a, b));
    let released = ui.input(|i| !i.pointer.primary_down());
    let mut banded: Vec<usize> = Vec::new();
    let modifiers = ui.input(|i| i.modifiers);
    // A bar being dragged, and where its row is in view.
    let bar_id = egui::Id::unique("activities-bar-drag");
    let dragging = ui.data(|d| d.get_temp::<BarDrag>(bar_id));
    let mut drag_row: Option<Rect> = None;
    // A bar that can be dragged: not a summary's, not begun; its extent on the chart.
    let draggable = |i: usize| -> Option<(f32, f32)> {
        let s = schedule.activities.get(i).filter(|s| !is_summary(i) && s.status == Status::NotStarted)?;
        Some((x_of(s.early_start.days(), chart_left), x_of(s.early_finish.days(), chart_left) + scale))
    };
    // Where on a bar `x` is: its edges resize a task wide enough, anywhere else moves it.
    let mode_at = |i: usize, x: f32| -> Option<BarMode> {
        let (x0, x1) = draggable(i)?;
        if x < x0 - 4.0 || x > x1 + 4.0 || x <= chart_left {
            return None;
        }
        let short = acts.get(i).is_none_or(|a| a.kind.is_milestone() || a.working_days() == 0) || x1 - x0 < 14.0;
        Some(if short {
            BarMode::Move
        } else if (x - x0).abs() <= 5.0 {
            BarMode::Start
        } else if (x1 - x).abs() <= 5.0 {
            BarMode::Finish
        } else {
            BarMode::Move
        })
    };
    let position = |i: usize| rows.iter().position(|(r, _)| *r == i);
    // The chart's backdrop, the whole height under the ruler whatever the rows: the days off,
    // a faint line each month, the bands, the markers, today and the data date. The rows paint
    // over it only where they are chosen or striped.
    let body = Rect::from_min_max(pos2(full.left(), header.bottom() + 1.0), full.max);
    let chart_body = Rect::from_min_max(pos2(chart_left, body.top()), body.max);
    {
        let painter = ui.painter().with_clip_rect(chart_body.intersect(ui.clip_rect()));
        painter.rect_filled(body, 0.0, t.grid_bg);
        for k in first_day.max(0)..last_day.min(days) {
            let Some(d) = Date::from_days(from + k) else { continue };
            let xd = x_of(d.days(), chart_left);
            if scale >= 8.0 && !calendar.is_working(d) {
                painter.rect_filled(Rect::from_min_max(pos2(xd, body.top()), pos2(xd + scale, body.bottom())), 0.0, t.header_bg);
            }
            if d.ymd().2 == 1 {
                painter.vline(xd, body.y_range(), Stroke::new(1.0, t.gridline.gamma_multiply(0.7)));
            }
        }
        for b in &session.project.bands {
            let color = note_color(&b.color, t.blue);
            let (l, r) = (x_of(b.from.days(), chart_left), x_of(b.to.days(), chart_left) + scale);
            painter.rect_filled(Rect::from_min_max(pos2(l, body.top()), pos2(r, body.bottom())), 0.0, color.gamma_multiply(0.07));
        }
        for m in &session.project.markers {
            let x = x_of(m.date.days(), chart_left) + scale / 2.0;
            let color = note_color(&m.color, t.orange).gamma_multiply(0.8);
            painter.extend(egui::Shape::dashed_line(
                &[pos2(x, body.top()), pos2(x, body.bottom())],
                Stroke::new(1.0, color.gamma_multiply(0.8)),
                4.0,
                3.0,
            ));
        }
        if let Some((_, xd)) = today_x {
            // Today a hairline in the accent, apart from the markers' dashes and the critical red.
            painter.vline(xd, body.y_range(), Stroke::new(1.0, t.accent.gamma_multiply(0.55)));
        }
        if let Some(d) = data_date {
            painter.vline(x_of(d.days(), chart_left), body.y_range(), Stroke::new(1.5, t.green.gamma_multiply(0.7)));
        }
    }
    let mut area = egui::ScrollArea::vertical().id_salt("activities").auto_shrink(false);
    // A row asked for: a few rows down from the top.
    if let Some(i) = options.goto_row.take()
        && let Some(at) = rows.iter().position(|(r, _)| *r == i)
    {
        area = area.vertical_scroll_offset((at as f32 - 3.0).max(0.0) * row_h);
    }
    // Half a bar's height: room is left under it for the baseline's.
    let bar_half = (row_h - if options.baseline_bars && !baseline.is_empty() { 14.0 } else { 10.0 }) / 2.0;
    area.show_rows(ui, row_h, rows.len(), |ui, range| {
        // In layers: the rows' backgrounds, then the relationship lines, then the cells, bars and
        // names over them.
        let mut first_top = None;
        let mut placed = Vec::with_capacity(range.len());
        // The bar under the pointer: its relationships light up, as the chosen activity's do.
        let mut pointed_bar = None;
        // A row's own background: every other one tinted when striped.
        // A summary's a little tinted, so the WBS reads at a glance.
        // Summaries stand out by their bold names alone, as the rows around them are plain.
        let plain = |n: usize, _summary: bool| {
            if options.striped && n % 2 == 1 { t.grid_bg.lerp_to_gamma(t.header_bg, 0.5) } else { t.grid_bg }
        };
        for (k, &(i, depth)) in rows.iter().skip(range.start).take(range.len()).enumerate() {
            let n = range.start + k;
            let (rect, response) = ui.allocate_exact_size(vec2(full.width(), row_h), Sense::click_and_drag());
            first_top.get_or_insert(rect.top());
            // A band's title, in its own row across the table and the chart: nothing to choose.
            if let Some(title) = i.checked_sub(BAND).and_then(|b| bands.get(b)) {
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 0.0, t.header_bg);
                painter.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, t.header_line));
                crate::fonts::strong(&painter, pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, title, 12.5, t.text);
                continue;
            }
            // A press on a bar drags the bar; anywhere else, a rectangle to choose rows. Both
            // from where the press began, not where the drag was noticed.
            if response.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos())
            {
                match (mode_at(i, p.x), schedule.activities.get(i)) {
                    (Some(mode), Some(s)) => {
                        let drag = BarDrag { index: i, mode, x: p.x, start: s.early_start.days(), finish: s.early_finish.days() };
                        ui.data_mut(|d| d.insert_temp(bar_id, drag));
                    }
                    _ => {
                        ui.data_mut(|d| d.insert_temp(band_id, p));
                    }
                }
            }
            if dragging.is_some_and(|d| d.index == i) {
                drag_row = Some(rect);
            }
            // The pointer says what a press there would do.
            if let Some(h) = response.hover_pos().filter(|_| dragging.is_none() && band.is_none()) {
                match mode_at(i, h.x) {
                    Some(BarMode::Move) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
                    Some(_) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                    None => {}
                }
            }
            if response.clicked() {
                if modifiers.command {
                    events.toggled = Some(i);
                } else if modifiers.shift
                    && let (Some(a), Some(b)) = (selected.and_then(position), position(i))
                {
                    events.marked = Some(rows.iter().skip(a.min(b)).take(a.max(b) - a.min(b) + 1).map(|(r, _)| *r).filter(|r| *r < BAND).collect());
                    clicked = Some(i);
                } else {
                    clicked = Some(i);
                }
            }
            // A right click picks the row, unless it is already among those chosen.
            if response.secondary_clicked() && selected != Some(i) && !marked.contains(&i) {
                clicked = Some(i);
            }
            response.context_menu(|ui| {
                for (action, name) in [
                    (RowAction::AddAfter, tr!("row-add-after")),
                    (RowAction::Delete, tr!("row-delete")),
                    (RowAction::Comment, tr!("comment-menu")),
                    (RowAction::Details, tr!("pane-details")),
                ] {
                    if ui.button(name).clicked() {
                        events.menu = Some((i, action));
                    }
                }
            });
            if response.double_clicked()
                && let Some(pos) = response.interact_pointer_pos().or(response.hover_pos())
            {
                let x = pos.x - rect.left();
                let (mut at, mut hit) = (0.0, None);
                for &(k, _, w) in &columns {
                    if x >= at && x < at + w && pos.x < chart_left {
                        hit = Some(k);
                    }
                    at += w;
                }
                double = match hit {
                    Some(0) => Some((i, Column::Id)),
                    Some(1) => Some((i, Column::Name)),
                    Some(2) => Some((i, Column::Duration)),
                    Some(3) => Some((i, Column::Start)),
                    Some(4) => Some((i, Column::Finish)),
                    _ => None,
                };
                // On the chart: a bar opens its activity; anywhere else, a band from that day.
                if pos.x > chart_left
                    && let Some(s) = schedule.activities.get(i)
                {
                    let (x0, x1) = (x_of(s.early_start.days(), chart_left), x_of(s.early_finish.days(), chart_left) + scale);
                    if pos.x >= x0 - 3.0 && pos.x <= x1 + 3.0 {
                        events.open = Some(i);
                    } else if let Some(d) = day_at(pos.x) {
                        events.add_band = Some((d, pos));
                    }
                }
            }
            if acts.get(i).is_none() || schedule.activities.get(i).is_none() {
                continue;
            }
            let painter = ui.painter_at(rect);
            // Under a rectangle being dragged: from the table, every row it spans; on the chart,
            // the bars it touches.
            if let Some(b) = band
                && b.y_range().intersects(rect.y_range())
                && let Some(s) = schedule.activities.get(i)
            {
                let (x0, x1) = (x_of(s.early_start.days(), chart_left), x_of(s.early_finish.days(), chart_left) + scale);
                if b.left() < chart_left || (b.right() >= x0 && b.left() <= x1) {
                    banded.push(i);
                }
            }
            let chosen = selected == Some(i) || marked.contains(&i) || banded.last() == Some(&i);
            // The table's part of the row opaque; the chart's lets the backdrop through.
            let table_part = Rect::from_min_max(rect.min, pos2(chart_left, rect.bottom()));
            let chart_part = Rect::from_min_max(pos2(chart_left, rect.top()), rect.max);
            // The row under the pointer tinted across the table and the chart, as a ruler laid on it.
            if dragging.is_none()
                && band.is_none()
                && let (Some(h), Some(s)) = (response.hover_pos(), schedule.activities.get(i))
                && h.x > chart_left
                && h.x >= x_of(s.early_start.days(), chart_left) - 6.0
                && h.x <= x_of(s.early_finish.days(), chart_left) + scale + 6.0
            {
                pointed_bar = Some(i);
            }
            let hovered = !chosen && response.hovered() && dragging.is_none() && band.is_none();
            let fill = if chosen {
                t.chosen
            } else if hovered {
                plain(n, is_summary(i)).lerp_to_gamma(t.hover, 0.5)
            } else {
                plain(n, is_summary(i))
            };
            painter.rect_filled(table_part, 0.0, fill);
            if chosen || hovered || (options.striped && n % 2 == 1) {
                painter.rect_filled(chart_part, 0.0, fill.gamma_multiply(if chosen { 0.75 } else { 0.6 }));
            }
            if chosen && selected == Some(i) {
                painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), 0.0, t.accent);
            }
            placed.push((i, depth, rect, n, hovered));
        }
        // The names of bands and markers, turned along their lines, over the rows in view.
        let view = ui.clip_rect().intersect(Rect::from_min_max(pos2(chart_left, ui.clip_rect().top()), full.max));
        let names = ui.painter().with_clip_rect(view);
        let turned = |x: f32, y: f32, text: &str, color: egui::Color32| {
            let galley = names.layout_no_wrap(text.to_string(), FontId::proportional(11.0), color);
            // A quarter turn clockwise: it reads downwards, its height to the left of `x`.
            names.add(egui::epaint::TextShape::new(pos2(x + galley.size().y + 2.0, y), galley, color).with_angle(std::f32::consts::FRAC_PI_2));
        };
        // A band's name at the foot, where the chart is emptiest.
        for b in &session.project.bands {
            let color = note_color(&b.color, t.text_dim).gamma_multiply(0.75);
            let long = names.layout_no_wrap(b.name.clone(), FontId::proportional(11.0), color).size().x;
            turned(x_of(b.from.days(), chart_left) + 3.0, (view.bottom() - 14.0 - long).max(view.top() + 8.0), &b.name, color);
        }
        for m in &session.project.markers {
            let y = view.top() + 6.0 + (view.height() - 60.0).max(0.0) * f32::from(m.label_at) / 100.0;
            turned(x_of(m.date.days(), chart_left) + scale / 2.0 + 1.0, y, &m.name, note_color(&m.color, t.orange).gamma_multiply(0.85));
        }
        // The relationship lines, under the bars, from the predecessor's start or finish to the
        // successor's; rows scrolled out of view still anchor them, clipped to the chart.
        if options.links
            && let Some(top) = first_top
        {
            let clip = Rect::from_min_max(pos2(chart_left, ui.clip_rect().top()), pos2(full.right(), ui.clip_rect().bottom()));
            let painter = ui.painter().with_clip_rect(clip);
            let y_of = |n: usize| top + (n as f32 - range.start as f32) * row_h + row_h / 2.0;
            // Where an activity's bar begins and ends on the chart; a milestone's diamond.
            let ends = |i: usize| -> Option<(f32, f32)> {
                let (a, s) = (acts.get(i)?, schedule.activities.get(i)?);
                let start = x_of(s.early_start.days(), chart_left);
                let finish = x_of(s.early_finish.days(), chart_left) + scale;
                Some(match a.kind {
                    ActivityKind::FinishMilestone => (finish - DIAMOND, finish + DIAMOND),
                    ActivityKind::StartMilestone => (start - DIAMOND, start + DIAMOND),
                    ActivityKind::Task if s.early_start > s.early_finish => (start - DIAMOND, start + DIAMOND),
                    ActivityKind::Task => (start, finish.max(start + 3.0)),
                })
            };
            let active = pointed_bar.or(selected);
            // Those that light up last, over the others.
            let mut lit = Vec::new();
            for r in &session.project.relationships {
                let (Some(&p), Some(&q)) = (index_of.get(r.predecessor.as_str()), index_of.get(r.successor.as_str())) else { continue };
                if is_summary(p) || is_summary(q) {
                    continue;
                }
                let (Some(&np), Some(&nq)) = (row_of.get(&p), row_of.get(&q)) else { continue };
                // Only the lines that touch the rows in view.
                let (lo, hi) = (np.min(nq), np.max(nq));
                if hi < range.start || lo > range.end {
                    continue;
                }
                let (Some(pe), Some(qe)) = (ends(p), ends(q)) else { continue };
                let points = route(r.kind, pe, qe, (y_of(np), y_of(nq)), if qe.1 - qe.0 == 2.0 * DIAMOND { DIAMOND } else { bar_half }, row_h / 2.0);
                let critical = schedule.activities.get(p).is_some_and(|s| s.critical) && schedule.activities.get(q).is_some_and(|s| s.critical);
                let color = if critical { t.red } else { t.text_dim };
                if options.focus.is_some_and(|f| f == (p, q) || f == (q, p)) {
                    lit.push((points, t.accent));
                } else if active.is_some_and(|i| i == p || i == q) {
                    lit.push((points, color));
                } else {
                    link(&painter, &points, color.gamma_multiply(if critical { 0.45 } else { 0.35 }), 1.0);
                }
            }
            for (points, color) in lit {
                link(&painter, &points, color, 1.5);
            }
        }
        for (i, depth, rect, n, hovered) in placed {
            let (Some(a), Some(s)) = (acts.get(i), schedule.activities.get(i)) else { continue };
            let painter = ui.painter_at(rect);
            let summary = is_summary(i);
            let day = session
                .project
                .activities
                .get(i)
                .and_then(|a| a.calendar.as_deref())
                .and_then(|n| session.project.calendars.iter().find(|c| c.name == n))
                .map_or(session.project.calendar.day_minutes(), |c| c.day_minutes());
            let duration = if summary { String::new() } else { crate::days_text(a.working_minutes(day), day) };
            // The float in red only when it is negative: behind its finish. The critical path is
            // the chart's to show.
            let float_color = if s.total_float_minutes < 0 { t.red } else { t.cell_text };
            let b = baseline.get(a.id.as_str()).copied();
            let v = variances.get(i).copied().flatten();
            let c = costs.get(i).copied();
            // Late (a negative variance) in red.
            let late = |x: Option<i64>| if x.is_some_and(|x| x < 0) { t.red } else { t.cell_text };
            let signed = |m: i64| if m < 0 { format!("-{}", crate::days_text(-m, day)) } else { crate::days_text(m, day) };
            let mut cells = vec![
                (a.id.clone(), t.cell_text, 0.0),
                (a.name.clone(), if summary { t.text } else { t.cell_text }, depth as f32 * 14.0),
                (duration, t.cell_text, 0.0),
                (show_date(s.early_start), t.cell_text, 0.0),
                (show_date(s.early_finish), t.cell_text, 0.0),
                (show_date(s.late_start), t.text_dim, 0.0),
                (show_date(s.late_finish), t.text_dim, 0.0),
                (crate::days_text(s.total_float_minutes, day), float_color, 0.0),
                (crate::days_text(s.free_float_minutes, day), t.cell_text, 0.0),
                (b.map(|b| show_date(b.start)).unwrap_or_default(), t.text_dim, 0.0),
                (b.map(|b| show_date(b.finish)).unwrap_or_default(), t.text_dim, 0.0),
                (v.map(|v| v.start.to_string()).unwrap_or_default(), late(v.map(|v| v.start)), 0.0),
                (v.map(|v| v.finish.to_string()).unwrap_or_default(), late(v.map(|v| v.finish)), 0.0),
                (v.map(|v| signed(v.duration)).unwrap_or_default(), late(v.map(|v| v.duration)), 0.0),
                (c.map(|c| crate::costs_ui::money_text(c.budget, "")).unwrap_or_default(), t.cell_text, 0.0),
                (c.map(|c| crate::costs_ui::money_text(c.actual, "")).unwrap_or_default(), t.cell_text, 0.0),
                (c.map(|c| crate::costs_ui::money_text(c.at_completion(), "")).unwrap_or_default(), t.cell_text, 0.0),
                (v.map(|v| crate::costs_ui::money_text(v.cost, "")).unwrap_or_default(), late(v.map(|v| v.cost)), 0.0),
            ];
            // The project's own columns after the table's: a code's value, a field's (an indicator
            // in its colour).
            for c in &options.custom_columns {
                let color = match c {
                    Custom::Field(n) => match a.fields.get(n) {
                        Some(mkperth_engine::core::FieldValue::Indicator(i)) => match i {
                            mkperth_engine::core::Indicator::Red => t.red,
                            mkperth_engine::core::Indicator::Yellow => t.orange,
                            mkperth_engine::core::Indicator::Green => t.green,
                            mkperth_engine::core::Indicator::Blue => t.blue,
                        },
                        _ => t.cell_text,
                    },
                    Custom::Code(_) => t.cell_text,
                };
                cells.push((custom_text(&session.project, a, c), color, 0.0));
            }
            let mut x = rect.left();
            for (k, (text, color, indent)) in cells.into_iter().enumerate() {
                let Some(&(_, _, w)) = columns.iter().find(|(c, _, _)| *c == k) else { continue };
                let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(w, row_h));
                let painter = painter.with_clip_rect(cell.shrink(1.0).intersect(Rect::from_min_max(rect.min, pos2(chart_left - 1.0, rect.bottom()))));
                // Figures at the right, as columns of figures line up; text at the left.
                let (at, align) = if numeric(k) {
                    (pos2(x + w - 9.0, rect.center().y), Align2::RIGHT_CENTER)
                } else {
                    (pos2(x + 8.0 + indent, rect.center().y), Align2::LEFT_CENTER)
                };
                if summary {
                    crate::fonts::strong(&painter, at, align, &text, 12.5, color);
                } else {
                    painter.text(at, align, &text, FontId::proportional(12.5), color);
                }
                if k == 0 && acts.get(i).is_some_and(|a| commented.contains(a.id.as_str())) {
                    let corner = pos2(x + w - 1.0, rect.top() + 1.0);
                    painter.add(egui::Shape::convex_polygon(
                        vec![corner, pos2(corner.x, corner.y + 8.0), pos2(corner.x - 8.0, corner.y)],
                        t.orange,
                        Stroke::NONE,
                    ));
                }
                x += w;
            }
            // The cell being edited: a text box over it; a date, a month of days under it.
            if let Some(e) = editing.as_mut().filter(|e| e.index == i) {
                let k = match e.column {
                    Column::Id => 0,
                    Column::Name => 1,
                    Column::Duration => 2,
                    Column::Start => 3,
                    Column::Finish => 4,
                };
                // A hidden column isn't edited.
                let (Some(left), Some(width)) = (left_of(k), columns.iter().find(|c| c.0 == k).map(|c| c.2)) else {
                    *editing = None;
                    continue;
                };
                // A column cut at the chart's edge is edited in what shows of it.
                let width = width.min(chart_left - 1.0 - rect.left() - left);
                if width < 20.0 {
                    *editing = None;
                    continue;
                }
                let cell = Rect::from_min_size(pos2(rect.left() + left, rect.top() + 1.0), vec2(width, row_h - 2.0));
                if matches!(e.column, Column::Start | Column::Finish) {
                    let start = e.column == Column::Start;
                    ui.painter().rect_stroke(cell, 0.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
                    let current = s_of(i).map(|s| if start { s.early_start } else { s.early_finish });
                    let shown = crate::read_date(&e.text).or(current);
                    let pick = egui::Id::unique("date-pick").with((i, start));
                    let mut chosen = None;
                    let area =
                        egui::Area::new(pick).order(egui::Order::Foreground).fixed_pos(cell.left_bottom() + vec2(0.0, 2.0)).show(ui.ctx(), |ui| {
                            egui::Frame::popup(ui.style()).show(ui, |ui| {
                                let label = ui.label(egui::RichText::new(tr!("date-type")).size(11.5).color(t.text_dim));
                                let field = ui
                                    .add(egui::TextEdit::singleline(&mut e.text).id_salt(("date-text", i)).desired_width(150.0))
                                    .labelled_by(label.id);
                                if field.lost_focus() && ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                                    chosen = Some(e.text.clone());
                                }
                                ui.add_space(4.0);
                                if let Some(d) = shown.and_then(|d| crate::datepick::month_grid(ui, pick, d, options.today)) {
                                    chosen = Some(d.to_string());
                                }
                            });
                        });
                    // Esc, or a press anywhere but on it and its cell, closes it as it was.
                    let away = ui.input(|inp| {
                        inp.key_pressed(egui::Key::Escape)
                            || (inp.pointer.any_pressed()
                                && inp.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !cell.contains(p)))
                    });
                    let done = away || chosen.is_some();
                    if let Some(text) = chosen {
                        events.commit = Some((e.index, e.column, text));
                    }
                    if done {
                        *editing = None;
                        crate::datepick::forget(ui.ctx(), pick);
                    }
                    continue;
                }
                let edit = ui.put(cell, egui::TextEdit::singleline(&mut e.text).id_salt(("cell", i)).margin(vec2(4.0, 2.0)));
                if !edit.has_focus() && !edit.lost_focus() {
                    edit.request_focus();
                }
                if ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                    *editing = None;
                } else if edit.lost_focus() {
                    events.commit = Some((e.index, e.column, e.text.clone()));
                    *editing = None;
                }
            }
            let chart = painter.with_clip_rect(Rect::from_min_max(pos2(chart_left, rect.top()), rect.max));
            // A hairline under the row in the table; the chart stays clear.
            painter.hline(rect.left()..=(chart_left - 1.0), rect.bottom() - 0.5, Stroke::new(1.0, t.gridline.gamma_multiply(0.8)));
            let chosen = selected == Some(i) || marked.contains(&i) || banded.contains(&i);
            // The activity at the other end of a relationship pointed at in the calculation is
            // ringed as the chosen one is.
            let pointed = options.focus.is_some_and(|(_, o)| o == i);
            let backdrop = if chosen {
                t.grid_bg.lerp_to_gamma(t.chosen, 0.75)
            } else if hovered {
                t.grid_bg.lerp_to_gamma(t.hover, 0.3)
            } else if options.striped && n % 2 == 1 {
                t.grid_bg.lerp_to_gamma(t.header_bg, 0.3)
            } else {
                t.grid_bg
            };
            let look = Look { summary, selected: chosen || pointed, float: options.late_bars, data_date, half: bar_half, backdrop };
            // The baseline's bar, thin, under the schedule's.
            if options.baseline_bars
                && let Some(b) = b
            {
                let (l, r) = (x_of(b.start.days(), chart_left), x_of(b.finish.days(), chart_left) + scale);
                let y = rect.center().y + bar_half + 1.0;
                chart.rect_filled(Rect::from_min_max(pos2(l, y), pos2(r.max(l + 3.0), y + 3.0)), 1.5, t.orange.gamma_multiply(0.85));
            }
            bar(&chart, a.kind, &a.name, s, rect, &|d: Date| x_of(d.days(), chart_left), scale, look, &t);
        }
        // The bar where it would go, over its row, with its new days beside the pointer.
        if let (Some(drag), Some(row), Some(p)) = (dragging, drag_row, pointer_now) {
            let (start, finish) = drag.days(p.x, scale);
            let ghost =
                Rect::from_min_max(pos2(x_of(start, chart_left), row.top() + 5.0), pos2(x_of(finish, chart_left) + scale, row.bottom() - 5.0));
            let clip =
                ui.painter().with_clip_rect(Rect::from_min_max(pos2(chart_left, ui.clip_rect().top()), pos2(full.right(), ui.clip_rect().bottom())));
            clip.rect_filled(ghost, CORNER, t.accent.gamma_multiply(0.25));
            clip.rect_stroke(ghost, CORNER, Stroke::new(1.0, t.accent), StrokeKind::Inside);
            if let (Some(s), Some(f)) = (Date::from_days(start), Date::from_days(finish)) {
                let text = format!("{} – {}", show_date(s), show_date(f));
                let galley = clip.layout_no_wrap(text, FontId::proportional(12.0), t.text);
                let at = pos2(p.x + 12.0, row.top() - galley.size().y - 4.0);
                clip.rect_filled(Rect::from_min_size(at - vec2(4.0, 2.0), galley.size() + vec2(8.0, 4.0)), 4.0, t.paper);
                clip.galley(at, galley, t.text);
            }
            ui.ctx().set_cursor_icon(if drag.mode == BarMode::Move { egui::CursorIcon::Grabbing } else { egui::CursorIcon::ResizeHorizontal });
        }
    });
    // The chosen activity's days, a line along the ruler's foot.
    if let Some(s) = selected.filter(|i| row_of.contains_key(i)).and_then(|i| schedule.activities.get(i))
        && s.early_start <= s.early_finish
    {
        let days = x_of(s.early_start.days(), chart_left)..=x_of(s.early_finish.days(), chart_left) + scale;
        chart_header.hline(days, header.bottom() - 1.0, Stroke::new(2.0, t.accent));
    }
    // A bar let go: its new days, when they changed.
    if let Some(drag) = dragging
        && released
    {
        ui.data_mut(|d| d.remove::<BarDrag>(bar_id));
        if let Some(p) = pointer_now {
            let (start, finish) = drag.days(p.x, scale);
            if (start, finish) != (drag.start, drag.finish)
                && let (Some(s), Some(f)) = (Date::from_days(start), Date::from_days(finish))
            {
                events.bar = Some(BarEdit { index: drag.index, mode: drag.mode, start: s, finish: f });
            }
        }
    }
    // The table parted from the chart, down the whole height; the line dragged sideways makes
    // the table wider or narrower, a double click gives it back its columns' own width. With the
    // keyboard's focus on it (Tab), the arrows move it. Presenting, it stays where it is.
    if !columns.is_empty() && !presenting {
        let grip = Rect::from_min_max(pos2(chart_left - 4.0, full.top()), pos2(chart_left + 3.0, full.bottom()));
        let edge = ui.interact(grip, ui.scope_id().with("table-chart-edge"), Sense::click_and_drag());
        edge.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, tr!("table-edge")));
        let edge = edge.on_hover_cursor(egui::CursorIcon::ResizeHorizontal).on_hover_text(tr!("table-edge-hint"));
        if edge.dragged() {
            options.table_width = Some((table_width + edge.drag_delta().x).clamp(MIN_TABLE, widest));
        }
        if edge.drag_stopped() {
            events.table_width = Some(options.table_width);
        }
        if edge.double_clicked() {
            options.table_width = None;
            events.table_width = Some(None);
        }
        if edge.has_focus() {
            // The arrows move the edge, not the keyboard's focus.
            ui.memory_mut(|m| m.set_focus_lock_filter(edge.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            let step = ui.input_mut(|i| {
                f32::from(u8::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)))
                    - f32::from(u8::from(i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)))
            });
            if step != 0.0 {
                let width = (table_width + step * EDGE_STEP).clamp(MIN_TABLE, widest);
                options.table_width = Some(width);
                events.table_width = Some(Some(width));
            }
        }
        let (width, color) = if edge.hovered() || edge.dragged() || edge.has_focus() { (2.0, t.accent) } else { (1.0, t.header_line) };
        ui.painter().with_clip_rect(full).vline(chart_left - 0.5, full.y_range(), Stroke::new(width, color));
    } else if !columns.is_empty() {
        ui.painter().with_clip_rect(full).vline(chart_left - 0.5, full.y_range(), Stroke::new(1.0, t.header_line));
    }
    // A thin scroll bar under the chart when part of it is out of view.
    if options.scale.is_some() && visible_days < days as f32 {
        let track = Rect::from_min_max(pos2(chart_left + 2.0, full.bottom() - 9.0), pos2(full.right() - 2.0, full.bottom() - 3.0));
        let response = ui.interact(track, ui.scope_id().with("time-scroll"), Sense::drag());
        let share = (visible_days / days as f32).clamp(0.05, 1.0);
        let thumb_width = track.width() * share;
        let at = track.left() + (track.width() - thumb_width) * (options.offset / (days as f32 - visible_days).max(1.0));
        let thumb = Rect::from_min_size(pos2(at, track.top()), vec2(thumb_width, track.height()));
        ui.painter().rect_filled(
            thumb.shrink2(vec2(0.0, 1.0)),
            2.0,
            if response.hovered() || response.dragged() { t.text_dim } else { t.header_line },
        );
        if response.dragged() {
            options.offset += response.drag_delta().x / (track.width() - thumb_width).max(1.0) * (days as f32 - visible_days);
        }
    }
    if rows.is_empty() {
        ui.painter().text(full.center(), Align2::CENTER_CENTER, tr!("activities-none"), FontId::proportional(13.0), t.text_dim);
    }
    if let Some((i, column)) = double {
        let summary = is_summary(i);
        // Dates are a summary's children's, and what happened once begun: only those not begun
        // are picked.
        let dated = matches!(column, Column::Start | Column::Finish);
        let open = !(summary && (column == Column::Duration || dated)) && !(dated && s_of(i).is_none_or(|s| s.status != Status::NotStarted));
        if let Some(a) = acts.get(i).filter(|_| open) {
            let text = match column {
                Column::Id => a.id.clone(),
                Column::Name => a.name.clone(),
                Column::Duration => {
                    let day = session.project.calendar.day_minutes();
                    crate::days_text(a.working_minutes(day), day)
                }
                Column::Start => s_of(i).map(|s| show_date(s.early_start)).unwrap_or_default(),
                Column::Finish => s_of(i).map(|s| show_date(s.early_finish)).unwrap_or_default(),
            };
            *editing = Some(Editing { index: i, column, text });
        }
    }
    // The rectangle while it is dragged; let go, what it spans is chosen.
    if let Some(b) = band {
        if released {
            ui.data_mut(|d| d.remove::<egui::Pos2>(band_id));
            if b.width() > 4.0 || b.height() > 4.0 {
                events.marked = Some(banded);
            }
        } else {
            let painter = ui.painter().with_clip_rect(full);
            painter.rect_filled(b, 0.0, t.accent_soft.gamma_multiply(0.5));
            painter.rect_stroke(b, 0.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
    }
    events.clicked = clicked;
    events
}

/// How a bar is drawn beyond its dates.
#[derive(Clone, Copy)]
struct Look {
    summary: bool,
    selected: bool,
    /// The total float as a light bar to the late finish.
    float: bool,
    /// Where the work done ends on an activity under way.
    data_date: Option<Date>,
    /// Half the bar's height.
    half: f32,
    /// The row's colour behind the bar's name, so lines under it don't cross it.
    backdrop: egui::Color32,
}

/// A bar's corners, and half a milestone's width.
const CORNER: f32 = 4.0;
const DIAMOND: f32 = 5.5;

/// An activity's bar: a soft tint (red on the critical path, blue with float, green for what is
/// done) with its name in it, or beside it when it is too short; its float a fainter stretch of
/// the bar to the late finish; a summary as a thin line over its span; a milestone as a diamond.
#[allow(clippy::too_many_arguments)]
fn bar(
    painter: &egui::Painter,
    kind: ActivityKind,
    name: &str,
    s: &Scheduled,
    row: Rect,
    x_of: &dyn Fn(Date) -> f32,
    scale: f32,
    look: Look,
    t: &Tokens,
) {
    let mid = row.center().y;
    let span = |a: Date, b: Date| (x_of(a), x_of(b) + scale);
    let size = if look.half < 8.0 { 11.0 } else { 12.0 };
    let written = |color: egui::Color32| painter.layout_no_wrap(name.to_string(), FontId::proportional(size), color);
    // Beside the bar, on the row's own colour, so the lines it lies over pass under it;
    // truncated with "…" if it meets the chart's right edge.
    let beside = |x: f32, color: egui::Color32, backdrop: egui::Color32| {
        let left = x + 8.0;
        let room = painter.clip_rect().right() - left - 4.0;
        if room < 12.0 {
            return;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), FontId::proportional(size), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = painter.layout_job(job);
        let at = pos2(left, mid - galley.size().y / 2.0);
        painter.rect_filled(Rect::from_min_size(at, galley.size()).expand2(vec2(3.0, 0.0)), 3.0, backdrop.gamma_multiply(0.75));
        painter.galley(at, galley, color);
    };
    if look.summary {
        let (l, r) = span(s.early_start, s.early_finish);
        let r = r.max(l + 6.0);
        let ink = if look.selected { t.accent } else { look.backdrop.lerp_to_gamma(t.text_dim, 0.52) };
        let body = Rect::from_min_max(pos2(l, mid - 1.5), pos2(r, mid + 1.5));
        painter.rect_filled(body, 1.0, ink);
        // Subtle downward end-caps so summary spans read as WBS brackets at a glance.
        painter.rect_filled(Rect::from_min_max(pos2(l, mid), pos2(l + 2.0, mid + 4.5)), 0.0, ink);
        painter.rect_filled(Rect::from_min_max(pos2(r - 2.0, mid), pos2(r, mid + 4.5)), 0.0, ink);
        beside(r, t.text_dim, look.backdrop);
        return;
    }
    // What happened in green: a completed activity whole, an activity under way up to the data date.
    let color = if s.status == Status::Completed {
        t.green
    } else if s.critical {
        t.red
    } else {
        t.blue
    };
    let tint = |by: f32| look.backdrop.lerp_to_gamma(color, by);
    if kind.is_milestone() || s.early_start > s.early_finish {
        // A start milestone at the morning of its day, a finish milestone at the evening.
        let x = if kind == ActivityKind::FinishMilestone { x_of(s.early_finish) + scale } else { x_of(s.early_start) };
        let r = DIAMOND;
        let diamond = vec![pos2(x, mid - r), pos2(x + r, mid), pos2(x, mid + r), pos2(x - r, mid)];
        painter.add(egui::Shape::convex_polygon(diamond.clone(), tint(0.85), Stroke::NONE));
        if look.selected {
            painter.add(egui::Shape::closed_line(diamond, Stroke::new(1.5, t.accent)));
        }
        beside(x + r, t.text, look.backdrop);
        return;
    }
    let (l, r) = span(s.early_start, s.early_finish);
    let r = r.max(l + 3.0);
    let radius = CORNER.min((r - l) / 2.0);
    let body = Rect::from_min_max(pos2(l, mid - look.half), pos2(r, mid + look.half));
    // The float first: the bar's own shape, fainter, as far as it may slide.
    // See-through, as the lines of others may cross it.
    let slack = color.gamma_multiply(if t.dark { 0.18 } else { 0.15 });
    let late = if look.float && s.total_float > 0 { span(s.late_start, s.late_finish).1 } else { r };
    if late > r {
        let stretch = Rect::from_min_max(body.min, pos2(late, body.bottom()));
        painter.rect_filled(stretch, radius, slack);
        painter.rect_stroke(stretch, radius, Stroke::new(1.0, color.gamma_multiply(0.32)), StrokeKind::Inside);
    }
    painter.rect_filled(body, radius, tint(if t.dark { 0.48 } else { 0.34 }));
    if s.status == Status::InProgress
        && let Some(d) = look.data_date
    {
        let done = x_of(d).clamp(l, r);
        if done > l {
            let part = Rect::from_min_max(body.min, pos2(done, body.bottom()));
            let corners = egui::CornerRadius { nw: radius as u8, sw: radius as u8, ne: 0, se: 0 };
            painter.rect_filled(part, corners, look.backdrop.lerp_to_gamma(t.green, if t.dark { 0.5 } else { 0.42 }));
        }
    }
    if look.selected {
        painter.rect_stroke(body, radius, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    // The name in the part of the bar in view, when it fits there.
    let galley = written(t.text);
    let from = l.max(painter.clip_rect().left());
    if galley.size().x + 16.0 <= r - from {
        painter.galley(pos2(from + 8.0, mid - galley.size().y / 2.0), galley, t.text);
    } else {
        let fits = r + 11.0 + galley.size().x <= late;
        beside(r, t.text, if fits { egui::Color32::TRANSPARENT } else { look.backdrop });
    }
}

/// A relationship's way from the predecessor's bar to the successor's (each its left and right
/// ends), with as few turns as it can: from under the bar straight to the successor's row and into
/// its side, or onto it when it begins before the predecessor ends. `head` is half the
/// successor's height. What of the line is under a bar is painted over by it.
fn route(kind: RelationshipType, p: (f32, f32), q: (f32, f32), (y0, y1): (f32, f32), head: f32, half_row: f32) -> Vec<egui::Pos2> {
    let stub: f32 = 7.0;
    let inset = |(l, r): (f32, f32)| stub.min((r - l) / 2.0);
    let down = if y1 >= y0 { 1.0 } else { -1.0 };
    // Around: out, half a row towards the target, across, then along and in.
    let around = |x0: f32, out: f32, into: f32, x1: f32| {
        let mid = y0 + down * half_row;
        vec![pos2(x0, y0), pos2(out, y0), pos2(out, mid), pos2(into, mid), pos2(into, y1), pos2(x1, y1)]
    };
    match kind {
        RelationshipType::FinishToStart => {
            let (leave, enter) = (p.1 - inset(p), q.0 + inset(q));
            if q.0 - leave >= stub {
                vec![pos2(leave, y0), pos2(leave, y1), pos2(q.0, y1)]
            } else if enter >= p.0 {
                let x = enter.min(p.1 - inset(p).min(4.0));
                vec![pos2(x, y0), pos2(x, y1 - down * head)]
            } else {
                around(p.1, p.1 + stub, q.0 - stub, q.0)
            }
        }
        RelationshipType::StartToStart => {
            let leave = p.0 + inset(p);
            if q.0 - leave >= stub {
                vec![pos2(leave, y0), pos2(leave, y1), pos2(q.0, y1)]
            } else {
                let x = p.0.min(q.0) - stub;
                vec![pos2(p.0, y0), pos2(x, y0), pos2(x, y1), pos2(q.0, y1)]
            }
        }
        RelationshipType::FinishToFinish => {
            let x = p.1.max(q.1) + stub;
            vec![pos2(p.1, y0), pos2(x, y0), pos2(x, y1), pos2(q.1, y1)]
        }
        RelationshipType::StartToFinish => around(p.0, p.0 - stub, q.1 + stub, q.1),
    }
}

/// A relationship's line along `points`, its turns rounded, a small arrowhead at the end.
fn link(painter: &egui::Painter, points: &[egui::Pos2], color: egui::Color32, width: f32) {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else { return };
    let mut line = vec![first];
    for (a, (b, c)) in points.iter().zip(points.iter().skip(1).zip(points.iter().skip(2))) {
        let (before, after) = (*a - *b, *c - *b);
        let round = 5.0_f32.min(before.length() / 2.0).min(after.length() / 2.0);
        let (from, to) = (*b + before.normalized() * round, *b + after.normalized() * round);
        for k in 0..=4 {
            let u = k as f32 / 4.0;
            line.push(from.lerp(*b, u).lerp(b.lerp(to, u), u));
        }
    }
    // The line stops inside the head, which alone makes the point.
    let Some(way) = points.iter().rev().nth(1).map(|a| (last - *a).normalized()) else { return };
    let side = vec2(-way.y, way.x);
    line.push(last - way * 3.0);
    painter.add(egui::Shape::line(line, Stroke::new(width, color)));
    painter.add(egui::Shape::convex_polygon(vec![last, last - way * 5.0 + side * 3.0, last - way * 5.0 - side * 3.0], color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines turn once when there is room before the successor, go straight onto one that begins
    /// before the predecessor ends, and go around one that is wholly before it.
    #[test]
    fn lines_turn_as_little_as_they_can() {
        let way = |kind, p, q| route(kind, p, q, (14.0, 42.0), 9.0, 14.0);
        let fs = RelationshipType::FinishToStart;
        assert_eq!(way(fs, (0.0, 50.0), (50.0, 90.0)), [pos2(43.0, 14.0), pos2(43.0, 42.0), pos2(50.0, 42.0)]);
        assert_eq!(way(fs, (0.0, 50.0), (30.0, 90.0)), [pos2(37.0, 14.0), pos2(37.0, 33.0)]);
        assert_eq!(way(fs, (60.0, 90.0), (0.0, 30.0)).len(), 6);
        // Upwards, onto the successor's foot.
        assert_eq!(route(fs, (0.0, 50.0), (30.0, 90.0), (42.0, 14.0), 9.0, 14.0), [pos2(37.0, 42.0), pos2(37.0, 23.0)]);
        // From start to start: under the start with a lag, around both without one.
        let ss = RelationshipType::StartToStart;
        assert_eq!(way(ss, (0.0, 50.0), (20.0, 90.0)), [pos2(7.0, 14.0), pos2(7.0, 42.0), pos2(20.0, 42.0)]);
        assert_eq!(way(ss, (0.0, 50.0), (0.0, 90.0)).len(), 4);
        // Every line ends at the successor: its start or its finish.
        for (kind, x) in [(RelationshipType::FinishToFinish, 90.0), (RelationshipType::StartToFinish, 90.0)] {
            assert_eq!(way(kind, (0.0, 50.0), (60.0, 90.0)).last(), Some(&pos2(x, 42.0)));
        }
    }
}
