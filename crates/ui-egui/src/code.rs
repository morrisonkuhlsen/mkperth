//! The project as text, edited beside the chart in the activity table's place: the engine's
//! small Markdown (`mkperth_engine::script`) in colours, each line's dates dimmed at its end and
//! what is wrong said on its own line. What is typed lands on the project at once, as soon as it
//! reads; what changes elsewhere (a bar dragged, an undo) is written into the text.

use std::collections::HashMap;

use crate::show_date;
use crate::theme::Tokens;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{Align2, FontId, Key, Modifiers, Rect, Sense, Shape, Stroke, pos2, vec2};
use mkperth_engine::i18n::tr;
use mkperth_engine::script::{self, Problem, Token};
use mkperth_engine::{EngineError, Session};
use serde_json::json;

/// The line numbers' room, at the left.
const GUTTER: f32 = 46.0;
const LINE: f32 = 21.0;
const SIZE: f32 = 13.0;
/// A pause this long, in seconds, begins a new undo step.
const PAUSE: f64 = 1.0;
/// The most IDs offered at once.
const OFFERED: usize = 8;

/// The editor: its text, and how that stands to the project.
#[derive(Default)]
pub struct Code {
    pub text: String,
    /// What is wrong with the text: while anything is, the project stays as the last text that
    /// read left it.
    pub problems: Vec<Problem>,
    /// The project may have changed elsewhere since the text was last written.
    pub(crate) stale: bool,
    /// The project's own text when the two last met; `None` before the first.
    wrote: Option<String>,
    /// The activity of each line, by ID.
    lines: Vec<Option<String>>,
    /// The colours, and the text and theme they were worked out for.
    job: Option<(String, bool, LayoutJob)>,
    /// The line the cursor was on, and the activity last chosen, here or elsewhere.
    line: Option<usize>,
    chosen: Option<String>,
    /// A line to bring into view.
    goto: Option<usize>,
    /// When something was last typed; `None` once the project changed elsewhere.
    typed: Option<f64>,
    offer: Option<Offer>,
}

/// The IDs offered for the predecessor being typed.
struct Offer {
    /// Where what was typed of it begins, and the cursor, in bytes.
    from: usize,
    to: usize,
    ids: Vec<(String, String)>,
    at: usize,
}

/// What happened in the editor this frame.
#[derive(Default)]
pub(crate) struct Events {
    /// The text landed on the project, which changed.
    pub changed: bool,
    /// The cursor went to an activity's line.
    pub clicked: Option<usize>,
    pub undo: bool,
    pub redo: bool,
}

/// The byte `n` characters into `text`.
fn byte_at(text: &str, n: usize) -> usize {
    text.char_indices().nth(n).map_or(text.len(), |(k, _)| k)
}

/// The text with what changed in the project from `old` to `new` (its own text then and now),
/// line for line, so the person's own spacing and a line half typed stay; `None` when the
/// changes aren't of single lines.
fn patch(text: &str, old: &str, new: &str) -> Option<String> {
    let (before, after): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    if before.len() != after.len() {
        return None;
    }
    let (ids, mine) = (script::lines(old), script::lines(text));
    let mut place: HashMap<&str, usize> = HashMap::new();
    for (k, id) in mine.iter().enumerate() {
        if let Some(id) = id {
            place.entry(id).or_insert(k);
        }
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    for (k, (was, is)) in before.iter().zip(&after).enumerate().filter(|(_, (a, b))| a != b) {
        let at = match ids.get(k)? {
            Some(id) => *place.get(id.as_str())?,
            None => lines.iter().position(|l| l == was)?,
        };
        *lines.get_mut(at)? = is;
    }
    Some(lines.join("\n"))
}

impl Code {
    /// Brings the text up to a project changed elsewhere.
    fn refresh(&mut self, session: &mut Session) {
        if self.wrote.is_some() && !self.stale {
            return;
        }
        self.stale = false;
        let new = session.script();
        let Some(old) = self.wrote.replace(new.clone()) else {
            self.set(new);
            return;
        };
        if old == new {
            return;
        }
        self.typed = None;
        match patch(&self.text, &old, &new) {
            Some(text) => {
                let unread = !self.problems.is_empty();
                self.set(text);
                // What was wrong may be still: the text says so again.
                if unread {
                    self.problems = session.script_problems(&self.text, true);
                }
            }
            None => self.set(new),
        }
    }

    fn set(&mut self, text: String) {
        self.lines = script::lines(&text);
        self.text = text;
        self.problems.clear();
        self.offer = None;
    }

    /// Lays the text over the project. Whether the project changed.
    fn apply(&mut self, session: &mut Session, now: f64) -> bool {
        self.lines = script::lines(&self.text);
        let step = self.typed.is_none_or(|t| now - t > PAUSE);
        self.typed = Some(now);
        match session.run("project.script", &json!({"text": self.text, "continue": true, "step": step})) {
            Ok(()) => {
                self.problems.clear();
                let new = session.script();
                let changed = self.wrote.as_ref() != Some(&new);
                self.wrote = Some(new);
                changed
            }
            Err(e) => {
                self.problems = session.script_problems(&self.text, true);
                if self.problems.is_empty() {
                    let (line, message) = match e {
                        EngineError::Script(n, m) => (n.saturating_sub(1), m),
                        e => (0, e.to_string()),
                    };
                    self.problems.push(Problem { line, span: 0..0, message });
                }
                false
            }
        }
    }

    /// The IDs for the predecessor being typed before the cursor, if one is.
    fn offers(&self, session: &Session, cursor: usize) -> Option<Offer> {
        let to = byte_at(&self.text, cursor);
        let before = self.text.get(..to)?;
        let start = before.rfind('\n').map_or(0, |k| k + 1);
        let (from, typed) = script::typed_tie(before.get(start..)?)?;
        let typed = typed.to_lowercase();
        let own = self.lines.get(before.matches('\n').count()).cloned().flatten();
        let names: HashMap<&str, &str> = session.project.activities.iter().map(|a| (a.id.as_str(), a.name.as_str())).collect();
        let mut ids: Vec<(u8, String, String)> = Vec::new();
        for id in self.lines.iter().flatten().filter(|id| Some(*id) != own.as_ref()) {
            let name = names.get(id.as_str()).copied().unwrap_or_default();
            let low = id.to_lowercase();
            // Typed whole already: nothing to offer.
            if low == typed {
                return None;
            }
            let rank = if low.starts_with(&typed) {
                0
            } else if low.contains(&typed) {
                1
            } else if name.to_lowercase().contains(&typed) {
                2
            } else {
                continue;
            };
            ids.push((rank, id.clone(), name.to_string()));
        }
        ids.sort_by_key(|(rank, ..)| *rank);
        ids.truncate(OFFERED);
        let ids: Vec<_> = ids.into_iter().map(|(_, id, name)| (id, name)).collect();
        (!ids.is_empty()).then_some(Offer { from: start + from, to, ids, at: 0 })
    }

    /// Writes the `at`th ID offered in the place of what was typed of it.
    fn take(&mut self, ctx: &egui::Context, editor: egui::Id, at: usize) -> bool {
        let Some(offer) = self.offer.take() else { return false };
        let Some((id, _)) = offer.ids.get(at) else { return false };
        let id = script::id_text(id);
        if self.text.get(offer.from..offer.to).is_none() {
            return false;
        }
        self.text.replace_range(offer.from..offer.to, &id);
        let cursor = self.text.get(..offer.from + id.len()).map_or(0, |t| t.chars().count());
        let mut state = egui::TextEdit::load_state(ctx, editor).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
        state.store(ctx, editor);
        true
    }
}

fn color(t: &Tokens, token: Token) -> egui::Color32 {
    match token {
        Token::Mark => t.text_dim.gamma_multiply(0.5),
        Token::Title => t.text,
        Token::Id | Token::Tie => t.accent,
        Token::Name => t.cell_text,
        Token::Amount | Token::Lag => t.figure,
        Token::Word => t.text_dim,
    }
}

fn highlight(text: &str, t: &Tokens) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let format = |color| TextFormat { line_height: Some(LINE), ..TextFormat::simple(FontId::monospace(SIZE), color) };
    let plain = format(t.cell_text);
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            job.append("\n", 0.0, plain.clone());
        }
        let mut done = 0;
        for (span, token) in script::pieces(line) {
            let (Some(gap), Some(said)) = (line.get(done..span.start), line.get(span.clone())) else { continue };
            job.append(gap, 0.0, plain.clone());
            job.append(said, 0.0, format(color(t, token)));
            done = span.end;
        }
        job.append(line.get(done..).unwrap_or_default(), 0.0, plain.clone());
    }
    job
}

/// A wavy line under `from..to`, as editors mark what is wrong.
fn wave(painter: &egui::Painter, from: f32, to: f32, y: f32, color: egui::Color32) {
    let steps = ((to - from) / 3.0).ceil().clamp(2.0, 400.0) as usize;
    let points = (0..=steps).map(|k| pos2(from + k as f32 * 3.0, y + if k % 2 == 0 { 1.0 } else { -1.0 })).collect();
    painter.add(Shape::line(points, Stroke::new(1.0, color)));
}

/// Paints the editor in the space given, its header as high as the chart's.
pub(crate) fn show(ui: &mut egui::Ui, session: &mut Session, code: &mut Code, selected: Option<usize>, header: f32) -> Events {
    let t = Tokens::get(ui.ctx());
    let mut events = Events::default();
    code.refresh(session);
    let full = ui.available_rect_before_wrap();
    let editor = egui::Id::unique("code-text");
    let now = ui.input(|i| i.time);
    let mut edited = false;

    // Keys the editor answers before the text box does.
    if ui.memory(|m| m.has_focus(editor)) {
        if let Some(offer) = &mut code.offer {
            let key = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            let last = offer.ids.len().saturating_sub(1);
            if key(Key::ArrowDown) {
                offer.at = if offer.at >= last { 0 } else { offer.at + 1 };
            }
            if key(Key::ArrowUp) {
                offer.at = offer.at.checked_sub(1).unwrap_or(last);
            }
            let at = offer.at;
            if key(Key::Escape) {
                code.offer = None;
            } else if key(Key::Enter) || key(Key::Tab) {
                edited = code.take(ui.ctx(), editor, at);
            }
        }
        // One history for the text and the chart: the session's.
        let pressed = |modifiers, key| ui.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(modifiers, key)));
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            events.redo = true;
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            if code.problems.is_empty() {
                events.undo = true;
            } else {
                // What never reached the project goes first.
                code.set(session.script());
                code.typed = None;
            }
        }
    }

    let top = Rect::from_min_size(full.min, vec2(full.width(), header));
    let body = Rect::from_min_max(top.left_bottom() + vec2(0.0, 1.0), full.max);
    ui.painter().rect_filled(full, 0.0, t.grid_bg);
    ui.painter().rect_filled(top, 0.0, t.header_bg);
    ui.painter().hline(top.x_range(), top.bottom(), Stroke::new(1.0, t.header_line));
    let row = Rect::from_min_max(top.min + vec2(12.0, 0.0), top.max - vec2(12.0, 0.0));
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let title = bar.label(egui::RichText::new(tr!("code-view")).size(12.0).color(t.header_text));
    bar.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match code.problems.first() {
        None => {}
        // The count goes to the first of them.
        Some(first) => {
            let count = egui::RichText::new(tr!("code-problems", n = code.problems.len())).size(12.0).color(t.danger);
            if ui.add(egui::Button::new(count).frame(false)).on_hover_text(&first.message).clicked() {
                code.goto = Some(first.line);
            }
        }
    });

    // Chosen elsewhere: its line comes into view.
    let id_of = |i: usize| session.project.activities.get(i).map(|a| a.id.clone());
    let chosen = selected.and_then(id_of);
    if chosen != code.chosen {
        code.chosen.clone_from(&chosen);
        if chosen.is_some() {
            code.goto = code.lines.iter().position(|l| *l == chosen);
        }
    }

    if code.job.as_ref().is_none_or(|(text, dark, _)| *text != code.text || *dark != t.dark) {
        code.job = Some((code.text.clone(), t.dark, highlight(&code.text, &t)));
    }
    let job = code.job.take();
    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _: f32| {
        let job = match &job {
            Some((cached, _, job)) if cached == text.as_str() => job.clone(),
            _ => highlight(text.as_str(), &t),
        };
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let index: HashMap<&str, usize> = session.project.activities.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    let page = Rect::from_min_max(body.min + vec2(GUTTER, 0.0), body.max);
    let mut holder = ui.new_child(egui::UiBuilder::new().max_rect(page).layout(egui::Layout::top_down(egui::Align::Min)));
    holder.set_clip_rect(page.intersect(ui.clip_rect()));
    let goto = code.goto.take();
    let offering = code.offer.is_some();
    let under = ui.painter().with_clip_rect(body.intersect(ui.clip_rect())).add(Shape::Noop);
    let output = egui::ScrollArea::both().id_salt("code").auto_shrink(false).show(&mut holder, |ui| {
        let output = egui::TextEdit::multiline(&mut code.text)
            .id(editor)
            .frame(egui::Frame::NONE)
            .background_color(egui::Color32::TRANSPARENT)
            // Room at the right for the dates after the longest line.
            .margin(egui::Margin { left: 4, right: 127, top: 8, bottom: 8 })
            .desired_width(f32::INFINITY)
            .min_size(vec2(0.0, page.height()))
            // Esc, Tab and the arrows are the offer's while there is one.
            .event_filter(egui::EventFilter { tab: offering, escape: offering, horizontal_arrows: true, vertical_arrows: true })
            .layouter(&mut layouter)
            .show(ui);
        if let Some(row) = goto.and_then(|n| output.galley.rows.get(n)) {
            let line = row.rect().translate(output.galley_pos.to_vec2());
            ui.scroll_to_rect(Rect::from_min_size(line.min, vec2(1.0, LINE)), (!page.contains_rect(line)).then_some(egui::Align::Center));
        }
        output
    });
    let output = output.inner;
    code.job = job;
    let response = output.response.response.clone().labelled_by(title.id);
    edited |= response.changed();

    // Where the cursor is; on another line, its activity is the one chosen.
    let caret = output.cursor_range.filter(|_| response.has_focus()).map(|r| (r.primary, r.primary == r.secondary));
    let line = caret.map(|(c, _)| code.text.chars().take(c.index.0).filter(|c| *c == '\n').count());
    let lines = if edited { script::lines(&code.text) } else { Vec::new() };
    let lines = if edited { &lines } else { &code.lines };
    if line != code.line || response.clicked() {
        code.line = line;
        if let Some(id) = line.and_then(|n| lines.get(n)).cloned().flatten()
            && let Some(&i) = index.get(id.as_str())
            && selected != Some(i)
        {
            events.clicked = Some(i);
            code.chosen = Some(id);
        }
    }

    // Around the text: the chosen line, the numbers, what is wrong, the dates.
    let painter = ui.painter().with_clip_rect(body.intersect(ui.clip_rect()));
    let paper = ui.painter().with_clip_rect(page.intersect(ui.clip_rect()));
    let origin = output.galley_pos.to_vec2();
    let mut wrong: HashMap<usize, &Problem> = HashMap::new();
    for p in &code.problems {
        wrong.entry(p.line).or_insert(p);
    }
    let schedule = session.schedule.as_ref().ok();
    for (n, row) in output.galley.rows.iter().enumerate() {
        let rect = row.rect().translate(origin);
        if rect.bottom() < body.top() {
            continue;
        }
        if rect.top() > body.bottom() {
            break;
        }
        let y = rect.center().y;
        let id = lines.get(n).and_then(Option::as_deref);
        let here = match line {
            Some(l) => l == n,
            None => id.is_some() && id == code.chosen.as_deref(),
        };
        if here {
            let band = Rect::from_x_y_ranges(body.x_range(), rect.y_range());
            painter.set(under, Shape::rect_filled(band, 0.0, t.chosen));
        }
        let problem = wrong.get(&n).filter(|_| !edited);
        let ink = if problem.is_some() {
            t.danger
        } else if here {
            t.text
        } else {
            t.text_dim.gamma_multiply(0.45)
        };
        painter.text(pos2(body.left() + GUTTER - 14.0, y), Align2::RIGHT_CENTER, (n + 1).to_string(), FontId::monospace(11.5), ink);
        let end = rect.right() + 24.0;
        if let Some(p) = problem {
            let said = code.text.split('\n').nth(n).unwrap_or_default();
            let chars = |to: usize| said.get(..to).map_or(0, |s| s.chars().count());
            let x = |k: usize| row.glyphs.get(k).map_or(rect.right(), |g| rect.left() + g.pos.x);
            let (from, to) = if p.span.is_empty() { (rect.left(), rect.right()) } else { (x(chars(p.span.start)), x(chars(p.span.end))) };
            wave(&paper, from, to.max(from + 8.0), rect.bottom() - 3.0, t.danger);
            paper.text(pos2(end, y), Align2::LEFT_CENTER, &p.message, FontId::proportional(12.0), t.danger.gamma_multiply(0.85));
            continue;
        }
        let Some(s) = id.and_then(|id| index.get(id)).and_then(|i| schedule?.activities.get(*i)) else { continue };
        let dates = if s.early_start == s.early_finish {
            show_date(s.early_start)
        } else {
            // The year once, when it is the same.
            let (from, to) = (show_date(s.early_start), show_date(s.early_finish));
            let year = from.rfind(['/', '-']).filter(|k| from.get(*k..) == to.get(*k..));
            format!("{} → {to}", year.and_then(|k| from.get(..k)).unwrap_or(&from))
        };
        paper.text(pos2(end, y), Align2::LEFT_CENTER, dates, FontId::proportional(11.5), t.text_dim.gamma_multiply(0.65));
    }

    // The IDs offered under the cursor: while one is being typed, until the cursor goes elsewhere.
    if edited {
        code.lines = script::lines(&code.text);
        code.offer = caret.filter(|(_, single)| *single).and_then(|(c, _)| code.offers(session, c.index.0));
    }
    let mut taken = None;
    if let Some(offer) = &code.offer
        && let Some(c) = output.cursor_range.map(|r| r.primary)
    {
        let at = output.galley.pos_from_cursor(c).translate(origin).left_bottom() + vec2(-8.0, 4.0);
        let area = egui::Area::new(editor.with("offer")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(4).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, (id, name)) in offer.ids.iter().enumerate() {
                    let (rect, row) = ui.allocate_exact_size(vec2(280.0, 24.0), Sense::click());
                    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, k == offer.at, format!("{id} {name}")));
                    if k == offer.at || row.hovered() {
                        ui.painter().rect_filled(rect, 4.0, if k == offer.at { t.accent_soft } else { t.hover });
                    }
                    let painter = ui.painter_at(rect);
                    let drawn = painter.text(rect.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, id, FontId::monospace(12.5), t.accent);
                    painter.text(pos2(drawn.right() + 12.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.5), t.text_dim);
                    // On the press: the click's end would find the text box without the keyboard.
                    if row.is_pointer_button_down_on() || row.clicked() {
                        taken = Some(k);
                    }
                }
            });
        });
        let over = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| area.response.rect.contains(p));
        let moved = !edited && byte_at(&code.text, c.index.0) != offer.to;
        if taken.is_none() && ((!response.has_focus() && !over) || moved) {
            code.offer = None;
        }
    }
    if let Some(k) = taken {
        edited |= code.take(ui.ctx(), editor, k);
        ui.memory_mut(|m| m.request_focus(editor));
    }
    if edited {
        events.changed = code.apply(session, now);
        // Where the text has put the activity the cursor went to.
        if events.clicked.is_some() {
            events.clicked = session.project.activities.iter().position(|a| Some(&a.id) == code.chosen.as_ref());
        }
        ui.ctx().request_repaint();
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_elsewhere_keeps_the_rest_of_the_text() {
        let old = "# P\nstart: 2026-11-02\n\n- A Dig | 5d\n- B Fill | 3d | after A\n";
        let new = old.replace("5d", "7d").replace("# P", "# Q");
        let mine = "# P\nstart: 2026-11-02\n\n\n- A   Dig|5d\n- B Fill | 3d | after\n";
        assert_eq!(patch(mine, old, &new).as_deref(), Some("# Q\nstart: 2026-11-02\n\n\n- A Dig | 7d\n- B Fill | 3d | after\n"));
        assert_eq!(patch(mine, old, &format!("{new}- C Pave | 1d\n")), None, "a line more: written anew");
    }
}
