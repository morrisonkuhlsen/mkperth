//! The project as text: its WBS, activities, durations and relationships in a small Markdown
//! anyone can read, and that text read back onto the project.
//!
//! ```text
//! # A small building
//! start: 2026-11-02
//!
//! ## W1 Design
//! - M0 Project start | milestone
//! - A10 Survey of the site | 5d | after M0
//! - A30 Structural design | 10d | after A10, A20 SS+5
//!
//! ---
//! - M9 Handover | finish milestone | after A30
//! ```
//!
//! `#` is the project's name; `##` and deeper are summaries, holding what follows them; `-` is an
//! activity; `---` closes the innermost summary. What an activity has beyond its ID and name comes
//! after bars, in any order: a duration (`5d`, `2.5d`, `12h`, `90min`), a milestone, `after` and
//! its predecessors, each with its kind (FS when none is written) and lag (`+5` working days,
//! `+12h` and `+90min` working time, `+24eh` elapsed hours, `+50%` of the predecessor). The words
//! are written in the interface's language and read in any.
//!
//! `from 2026-11-16` is the day it starts on or after (a finish milestone, finishes), as a bar
//! dragged on the chart leaves it.
//!
//! What the text doesn't say (calendars, other constraints, progress, resources, costs, notes…) is
//! never lost: the text is laid over the project it came from, by ID, and the rest of each
//! activity stays. An ID that changed while the name stayed is a renamed activity.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use mkperth_core::{Activity, ActivityKind, Constraint, Date, LagKind, Project, Relationship, RelationshipType};
use mkperth_i18n::{Lang, message_in, tr};
use mkperth_sched::{MAX_ACTIVITIES, MAX_SPAN, ScheduleError};
use serde_json::Value;

use crate::{EngineError, Session};

/// The longest text read, in bytes.
const MAX_TEXT: usize = 64 << 20;
/// The longest ID or name, in characters.
const MAX_NAME: usize = 2000;
/// A new activity's working days when the text gives none, as `activity.add`'s.
const USUAL_DAYS: i64 = 5;

/// What is wrong with a line: the line (from 0), where in it (in bytes), and what to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub span: Range<usize>,
    pub message: String,
}

/// What a stretch of a line is, for an editor to colour it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    /// `#`, `-`, `|`, `---`.
    Mark,
    /// The project's name or a summary's.
    Title,
    /// An activity's own ID.
    Id,
    Name,
    /// A duration.
    Amount,
    /// `after`, `milestone`, `start:`.
    Word,
    /// A predecessor's ID.
    Tie,
    /// A relationship's kind and lag.
    Lag,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Duration {
    Days(i64),
    Minutes(i64),
    /// Part of a day: minutes on the activity's calendar.
    Part(f64),
}

#[derive(Debug, Clone, PartialEq)]
struct Tie {
    id: String,
    span: Range<usize>,
    kind: RelationshipType,
    lag: i64,
    minutes: Option<i64>,
    lag_kind: LagKind,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Item {
    /// A summary's level, from 0; none for a line of the list.
    level: Option<usize>,
    id: String,
    id_span: Range<usize>,
    name: String,
    duration: Option<Duration>,
    kind: Option<ActivityKind>,
    from: Option<(Date, Range<usize>)>,
    ties: Vec<Tie>,
}

#[derive(Debug, Clone, PartialEq)]
enum Line {
    Blank,
    Name(String),
    Start(Date),
    Close,
    Item(Item),
}

/// A line read: what it says, its stretches for an editor, and what is wrong with it.
struct Read {
    line: Line,
    pieces: Vec<(Range<usize>, Token)>,
    problems: Vec<(Range<usize>, String)>,
}

// ---- words

/// Lower case and without accents, so `Após`, `apos` and `APÓS` are one word.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Whether `text` is the message `id`'s word in any language.
fn is_word(text: &str, id: &str) -> bool {
    let text = fold(text);
    Lang::ALL.into_iter().any(|l| fold(&message_in(l, id, &[])) == text)
}

/// The length of the word `after`, in any language, that `text` begins with (then a space or
/// the end).
fn after_word(text: &str) -> Option<usize> {
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    text.get(..end).filter(|w| is_word(w, "script-after")).map(|_| end)
}

// ---- writing

/// Text with what would end it early escaped.
fn escape(text: &str, quoted: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '`' if quoted => out.push_str("\\`"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(c) => out.push(c),
            None => out.push('\\'),
        }
    }
    out
}

/// An ID as the text has it: bare, or between backticks when it holds a space or a mark.
pub fn id_text(id: &str) -> String {
    let bare = !id.is_empty() && !id.chars().any(|c| c.is_whitespace() || matches!(c, '`' | '\\' | '|' | ','));
    if bare { id.to_string() } else { format!("`{}`", escape(id, true)) }
}

fn duration_text(a: &Activity) -> String {
    match a.duration_minutes {
        None => format!("{}d", a.duration),
        Some(m) if m % 60 == 0 => format!("{}h", m / 60),
        Some(m) => format!("{m}min"),
    }
}

/// A relationship's kind and lag: nothing for a plain FS.
fn tie_text(kind: RelationshipType, lag: i64, minutes: Option<i64>, lag_kind: LagKind) -> String {
    let timed = |m: i64, elapsed: &str| if m % 60 == 0 { format!("{:+}{elapsed}h", m / 60) } else { format!("{m:+}{elapsed}min") };
    let lag = match (lag_kind, minutes) {
        (LagKind::Percent(p), _) if p % 100 == 0 => format!("{:+}%", p / 100),
        (LagKind::Percent(p), _) => format!("{}{}.{:02}%", if p < 0 { '-' } else { '+' }, p.unsigned_abs() / 100, p.unsigned_abs() % 100),
        (LagKind::Elapsed, m) => timed(m.unwrap_or(lag.saturating_mul(1440)), "e"),
        (LagKind::Working, Some(m)) => timed(m, ""),
        (LagKind::Working, None) if lag == 0 => String::new(),
        (LagKind::Working, None) => format!("{lag:+}"),
    };
    if kind == RelationshipType::FinishToStart && lag.is_empty() { lag } else { format!("{}{lag}", kind.code()) }
}

/// The day `from` says: the one the activity starts on or after, or, a finish milestone,
/// finishes on or after.
fn from_of(a: &Activity) -> Option<Date> {
    match (a.kind, a.constraint) {
        (ActivityKind::FinishMilestone, Some(Constraint::FinishOnOrAfter(d))) => Some(d),
        (ActivityKind::StartMilestone | ActivityKind::Task, Some(Constraint::StartOnOrAfter(d))) => Some(d),
        _ => None,
    }
}

/// The WBS in order: each activity's index, its depth, and whether anything is under it.
fn tree(p: &Project) -> Vec<(usize, usize, bool)> {
    let index: HashMap<&str, usize> = p.activities.iter().enumerate().map(|(i, a)| (a.id.as_str(), i)).collect();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); p.activities.len()];
    let mut top = Vec::new();
    for (i, a) in p.activities.iter().enumerate() {
        match a.parent.as_deref().and_then(|x| index.get(x)).filter(|x| **x != i).and_then(|x| children.get_mut(*x)) {
            Some(under) => under.push(i),
            None => top.push(i),
        }
    }
    let mut out = Vec::with_capacity(p.activities.len());
    let mut stack: Vec<(usize, usize)> = top.into_iter().rev().map(|i| (i, 0)).collect();
    // Each activity has one parent, so none is met twice; a loop of parents is never reached.
    while let Some((i, depth)) = stack.pop() {
        let under = children.get(i).map_or(&[][..], Vec::as_slice);
        out.push((i, depth, !under.is_empty()));
        stack.extend(under.iter().rev().map(|c| (*c, depth + 1)));
    }
    out
}

/// The project as text, in the interface's language.
pub fn write(p: &Project) -> String {
    let ids: HashSet<&str> = p.activities.iter().map(|a| a.id.as_str()).collect();
    let mut ties: HashMap<&str, Vec<&Relationship>> = HashMap::new();
    for r in p.relationships.iter().filter(|r| ids.contains(r.predecessor.as_str())) {
        ties.entry(r.successor.as_str()).or_default().push(r);
    }
    let (after, start) = (tr!("script-after"), tr!("script-start"));
    let mut out = format!("# {}\n{start}: {}\n", escape(&p.name, false), p.start);
    let mut open = 0usize;
    let mut first = true;
    for (i, depth, summary) in tree(p) {
        let Some(a) = p.activities.get(i) else { continue };
        let mine = ties.get(a.id.as_str());
        // A summary with nothing under it yet reads as one still.
        let heading = summary || (a.kind == ActivityKind::Task && a.duration == 0 && a.duration_minutes.is_none() && mine.is_none());
        if heading {
            out.push('\n');
            out.push_str(&"#".repeat(depth + 2));
            open = depth + 1;
        } else {
            if open > depth {
                out.push('\n');
                out.push_str(&"---\n".repeat(open - depth));
            } else if first {
                out.push('\n');
            }
            open = depth;
            out.push('-');
        }
        first = false;
        out.push(' ');
        out.push_str(&id_text(&a.id));
        if !a.name.is_empty() {
            out.push(' ');
            out.push_str(&escape(&a.name, false));
        }
        match a.kind {
            ActivityKind::StartMilestone => out.push_str(&format!(" | {}", tr!("script-milestone"))),
            ActivityKind::FinishMilestone => out.push_str(&format!(" | {}", tr!("script-finish-milestone"))),
            ActivityKind::Task if heading => {}
            ActivityKind::Task => out.push_str(&format!(" | {}", duration_text(a))),
        }
        if let Some(d) = from_of(a) {
            out.push_str(&format!(" | {} {d}", tr!("script-from")));
        }
        for (k, r) in mine.into_iter().flatten().enumerate() {
            out.push_str(&if k == 0 { format!(" | {after} ") } else { ", ".to_string() });
            out.push_str(&id_text(&r.predecessor));
            let how = tie_text(r.kind, r.lag, r.lag_minutes, r.lag_kind);
            if !how.is_empty() {
                out.push(' ');
                out.push_str(&how);
            }
        }
        out.push('\n');
    }
    out
}

// ---- reading

/// Where `text` has `mark` outside backticks and not escaped.
fn cuts(text: &str, mark: char) -> Vec<usize> {
    let (mut out, mut skip, mut quoted) = (Vec::new(), false, false);
    for (k, c) in text.char_indices() {
        if skip {
            skip = false;
        } else if c == '\\' {
            skip = true;
        } else if c == '`' && mark == ',' {
            quoted = !quoted;
        } else if c == mark && !quoted {
            out.push(k);
        }
    }
    out
}

/// The parts of `text` between its `mark`s, each with the spaces round it left out, as ranges.
fn parts(text: &str, mark: char) -> Vec<Range<usize>> {
    let mut from = 0;
    let mut out = Vec::new();
    for to in cuts(text, mark).into_iter().chain([text.len()]) {
        out.push(trimmed(text, from..to));
        from = to + mark.len_utf8();
    }
    out
}

fn trimmed(text: &str, r: Range<usize>) -> Range<usize> {
    let part = text.get(r.clone()).unwrap_or_default();
    let from = r.start + (part.len() - part.trim_start().len());
    from..(from + part.trim().len())
}

fn slice(text: &str, r: &Range<usize>) -> String {
    text.get(r.clone()).unwrap_or_default().to_string()
}

/// An ID at the start of `text`: itself and how many bytes it takes.
fn take_id(text: &str) -> Option<(String, usize)> {
    if let Some(rest) = text.strip_prefix('`') {
        let mut skip = false;
        for (k, c) in rest.char_indices() {
            if skip {
                skip = false;
            } else if c == '\\' {
                skip = true;
            } else if c == '`' {
                return Some((unescape(rest.get(..k)?), k + 2)).filter(|(id, _)| !id.is_empty());
            }
        }
        return None;
    }
    let end = text.find(|c: char| c.is_whitespace() || matches!(c, '|' | ',')).unwrap_or(text.len());
    (end > 0).then(|| (text.get(..end).unwrap_or_default().to_string(), end))
}

/// A number and the unit after it, the decimal mark a point or a comma.
fn amount(text: &str) -> Option<(f64, String)> {
    let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).unwrap_or(text.len());
    let n = text.get(..end)?.replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite())?;
    Some((n, fold(text.get(end..)?.trim())))
}

fn duration(text: &str) -> Option<Duration> {
    let (n, unit) = amount(text)?;
    let whole = n.fract() == 0.0;
    let most = MAX_SPAN as f64;
    match unit.as_str() {
        "" | "d" if whole && n <= most => Some(Duration::Days(n as i64)),
        "" | "d" if n <= most => Some(Duration::Part(n)),
        "h" if n * 60.0 <= most * 1440.0 => Some(Duration::Minutes((n * 60.0).round() as i64)),
        "min" if n <= most * 1440.0 => Some(Duration::Minutes(n.round() as i64)),
        _ => None,
    }
}

/// A relationship's kind and lag, the spaces in it left out: `SS+5`, `+10`, `FF-12h`.
fn how(text: &str) -> Option<(RelationshipType, i64, Option<i64>, LagKind)> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let letters = text.find(['+', '-']).unwrap_or(text.len());
    let (kind, lag) = text.split_at_checked(letters)?;
    let kind = match kind.to_ascii_uppercase().as_str() {
        "" => RelationshipType::FinishToStart,
        // As Portuguese writes them: término and início.
        "TI" => RelationshipType::FinishToStart,
        "II" => RelationshipType::StartToStart,
        "TT" => RelationshipType::FinishToFinish,
        "IT" => RelationshipType::StartToFinish,
        code => RelationshipType::from_code(code)?,
    };
    if lag.is_empty() {
        return Some((kind, 0, None, LagKind::Working));
    }
    let sign = if lag.starts_with('-') { -1.0 } else { 1.0 };
    let (n, unit) = amount(lag.get(1..)?)?;
    let n = n * sign;
    let most = MAX_SPAN as f64;
    let timed = |m: f64, k: LagKind, day: i64| (m.abs() <= most * 1440.0).then(|| (kind, m.round() as i64 / day, Some(m.round() as i64), k));
    match unit.as_str() {
        "" | "d" if n.fract() == 0.0 && n.abs() <= most => Some((kind, n as i64, None, LagKind::Working)),
        "h" => timed(n * 60.0, LagKind::Working, 480),
        "min" => timed(n, LagKind::Working, 480),
        "eh" => timed(n * 60.0, LagKind::Elapsed, 1440),
        "emin" => timed(n, LagKind::Elapsed, 1440),
        "%" if n.abs() <= most => Some((kind, 0, None, LagKind::Percent((n * 100.0).round() as i64))),
        _ => None,
    }
}

fn read_line(text: &str) -> Read {
    let mut read = Read { line: Line::Blank, pieces: Vec::new(), problems: Vec::new() };
    let all = trimmed(text, 0..text.len());
    let body = text.get(all.clone()).unwrap_or_default();
    if body.is_empty() {
        return read;
    }
    if body.len() >= 3 && body.chars().all(|c| c == '-') {
        read.pieces.push((all, Token::Mark));
        read.line = Line::Close;
        return read;
    }
    let hashes = body.chars().take_while(|c| *c == '#').count();
    let mark = if hashes > 0 { hashes } else { usize::from(body.starts_with(['-', '*'])) };
    let spaced = body.get(mark..).is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace));
    if mark == 0 || !spaced {
        // `start: 2026-11-02`.
        if let Some((word, _)) = body.split_once(':').filter(|(w, _)| is_word(w.trim(), "script-start")) {
            let colon = all.start + word.len() + 1;
            read.pieces.push((all.start..colon, Token::Word));
            let value = trimmed(text, colon..all.end);
            match Date::parse(&slice(text, &value)) {
                Some(d) => {
                    read.pieces.push((value, Token::Amount));
                    read.line = Line::Start(d);
                }
                None => read.problems.push((if value.is_empty() { all } else { value.clone() }, tr!("err-script-date", text = slice(text, &value)))),
            }
            return read;
        }
        read.problems.push((all, tr!("err-script-line")));
        return read;
    }
    read.pieces.push((all.start..all.start + mark, Token::Mark));
    let rest = trimmed(text, all.start + mark..all.end);
    if hashes == 1 {
        read.line = Line::Name(unescape(&slice(text, &rest)));
        read.pieces.push((rest, Token::Title));
        return read;
    }
    // A mark with nothing after it yet: being typed.
    if rest.is_empty() {
        return read;
    }
    item(text, rest, hashes.checked_sub(2), &mut read);
    read
}

/// The rest of a summary's or an activity's line, at `rest`.
fn item(text: &str, rest: Range<usize>, level: Option<usize>, read: &mut Read) {
    let body = text.get(rest.clone()).unwrap_or_default();
    let Some((id, len)) = take_id(body) else {
        read.problems.push((rest, tr!("err-script-no-id")));
        return;
    };
    let id_span = rest.start..rest.start + len;
    read.pieces.push((id_span.clone(), Token::Id));
    let mut item = Item { level, id, id_span: id_span.clone(), ..Item::default() };
    let tail = text.get(id_span.end..rest.end).unwrap_or_default();
    let mut from = id_span.end;
    for (n, part) in parts(tail, '|').into_iter().enumerate() {
        let span = id_span.end + part.start..id_span.end + part.end;
        if n > 0 {
            // The bar before this part.
            if let Some(bar) = text.get(from..span.start).and_then(|t| t.find('|')) {
                read.pieces.push((from + bar..from + bar + 1, Token::Mark));
            }
        }
        from = span.end;
        let said = text.get(span.clone()).unwrap_or_default();
        if n == 0 {
            item.name = unescape(said);
            if !said.is_empty() {
                read.pieces.push((span, if level.is_some() { Token::Title } else { Token::Name }));
            }
        } else if said.is_empty() {
            // A bar with nothing after it yet.
        } else if let Some(word) = after_word(said) {
            read.pieces.push((span.start..span.start + word, Token::Word));
            let list = span.start + word;
            for tie in parts(text.get(list..span.end).unwrap_or_default(), ',') {
                let tie = list + tie.start..list + tie.end;
                one_tie(text, tie, &mut item, read);
            }
        } else if is_word(said, "script-milestone") {
            item.kind = Some(ActivityKind::StartMilestone);
            read.pieces.push((span, Token::Word));
        } else if is_word(said, "script-finish-milestone") {
            item.kind = Some(ActivityKind::FinishMilestone);
            read.pieces.push((span, Token::Word));
        } else if let Some((word, d)) = said.rsplit_once(char::is_whitespace).filter(|(w, _)| is_word(w.trim(), "script-from")) {
            let day = span.end - d.len()..span.end;
            read.pieces.push((span.start..span.start + word.len(), Token::Word));
            match Date::parse(d) {
                Some(date) => {
                    item.from = Some((date, day.clone()));
                    read.pieces.push((day, Token::Amount));
                }
                None => read.problems.push((day, tr!("err-script-date", text = d))),
            }
        } else if is_word(said, "script-from") {
            // Its day not typed yet.
            read.pieces.push((span, Token::Word));
        } else if let Some(d) = duration(said) {
            item.duration = Some(d);
            read.pieces.push((span, Token::Amount));
        } else {
            read.problems.push((span, tr!("err-script-part", text = said)));
        }
    }
    if item.id.chars().count() > MAX_NAME || item.name.chars().count() > MAX_NAME {
        read.problems.push((rest, tr!("err-script-long", max = MAX_NAME)));
    }
    read.line = Line::Item(item);
}

fn one_tie(text: &str, span: Range<usize>, item: &mut Item, read: &mut Read) {
    let said = text.get(span.clone()).unwrap_or_default();
    // A comma with nothing after it yet.
    if said.is_empty() {
        return;
    }
    let Some((id, len)) = take_id(said) else {
        read.problems.push((span, tr!("err-script-tie", text = said)));
        return;
    };
    let id_span = span.start..span.start + len;
    read.pieces.push((id_span.clone(), Token::Tie));
    let lag = trimmed(text, id_span.end..span.end);
    match how(text.get(lag.clone()).unwrap_or_default()) {
        Some((kind, days, minutes, lag_kind)) => {
            if !lag.is_empty() {
                read.pieces.push((lag, Token::Lag));
            }
            item.ties.push(Tie { id, span: id_span, kind, lag: days, minutes, lag_kind });
        }
        None => read.problems.push((lag.clone(), tr!("err-script-tie", text = slice(text, &lag)))),
    }
}

/// A line's stretches, in order, for an editor to colour: those it has no name for left out.
pub fn pieces(line: &str) -> Vec<(Range<usize>, Token)> {
    let mut pieces = read_line(line).pieces;
    pieces.sort_by_key(|(r, _)| r.start);
    pieces
}

/// The activity or summary each line of `text` is, by ID.
pub fn lines(text: &str) -> Vec<Option<String>> {
    text.split('\n')
        .map(|l| match read_line(l).line {
            Line::Item(i) => Some(i.id),
            _ => None,
        })
        .collect()
}

/// What has been typed of a predecessor's ID at the end of `before`, the line up to the cursor:
/// its first byte and itself. None when no ID is being typed there.
pub fn typed_tie(before: &str) -> Option<(usize, String)> {
    let bar = cuts(before, '|').last().map(|k| k + 1)?;
    let part = before.get(bar..)?;
    let list = bar + (part.len() - part.trim_start().len());
    let word = after_word(before.get(list..)?)?;
    let from = list + word;
    let rest = before.get(from..).filter(|r| !r.is_empty())?;
    let start = from + cuts(rest, ',').last().map_or(0, |k| k + 1);
    let tie = before.get(start..)?;
    let typed = tie.trim_start();
    if typed.contains(char::is_whitespace) {
        return None;
    }
    Some((start + (tie.len() - typed.len()), typed.trim_start_matches('`').to_string()))
}

/// Who each ID of the text is in the project under it, where the two differ: (new, old).
pub(crate) type Renames = Vec<(String, String)>;

/// The text laid over `base`: the project it says, and the activities it renamed. `known` are
/// the renames earlier texts of the same editing made, and `now` the project the last one left.
fn merge(text: &str, base: &Project, known: &Renames, now: &Project) -> Result<(Project, Renames), Vec<Problem>> {
    let mut problems = Vec::new();
    let mut items: Vec<(usize, Option<usize>, Item)> = Vec::new();
    let (mut name, mut start) = (None, None);
    // The summaries open at a line: each one's level and its place among the items.
    let mut open: Vec<(usize, usize)> = Vec::new();
    for (n, line) in text.split('\n').enumerate() {
        let read = read_line(line);
        problems.extend(read.problems.into_iter().map(|(span, message)| Problem { line: n, span, message }));
        match read.line {
            Line::Blank => {}
            Line::Name(t) => name = Some(t),
            Line::Start(d) => start = Some(d),
            Line::Close => {
                open.pop();
            }
            Line::Item(item) => {
                if let Some(level) = item.level {
                    while open.last().is_some_and(|(l, _)| *l >= level) {
                        open.pop();
                    }
                }
                let parent = open.last().map(|(_, k)| *k);
                if let Some(level) = item.level {
                    open.push((level, items.len()));
                }
                items.push((n, parent, item));
            }
        }
    }
    if items.len() > MAX_ACTIVITIES {
        problems.push(Problem { line: 0, span: 0..0, message: ScheduleError::TooMany(tr!("what-activities"), MAX_ACTIVITIES).to_string() });
    }
    let mut ids: HashSet<&str> = HashSet::with_capacity(items.len());
    for (n, _, item) in &items {
        if !ids.insert(&item.id) {
            problems.push(Problem { line: *n, span: item.id_span.clone(), message: EngineError::DuplicateId(item.id.clone()).to_string() });
        }
    }
    for (n, _, item) in &items {
        let mut seen: HashSet<(&str, &str)> = HashSet::new();
        for tie in &item.ties {
            let message = if tie.id == item.id {
                ScheduleError::SelfRelationship(item.id.clone()).to_string()
            } else if !ids.contains(tie.id.as_str()) {
                EngineError::UnknownActivity(tie.id.clone()).to_string()
            } else if !seen.insert((&tie.id, tie.kind.code())) {
                EngineError::DuplicateRelationship(tie.id.clone(), item.id.clone()).to_string()
            } else {
                continue;
            };
            problems.push(Problem { line: *n, span: tie.span.clone(), message });
        }
    }
    if !problems.is_empty() {
        problems.sort_by_key(|p| (p.line, p.span.start));
        return Err(problems);
    }

    // Who each item is in the project under the text: the same ID; an ID it had before; or, with
    // neither, the one whose line went and whose name this is.
    let at: HashMap<&str, usize> = base.activities.iter().enumerate().map(|(k, a)| (a.id.as_str(), k)).collect();
    let mut was: Vec<Option<usize>> = items.iter().map(|(_, _, i)| at.get(i.id.as_str()).copied()).collect();
    let mut taken: HashSet<usize> = was.iter().flatten().copied().collect();
    let earlier: HashMap<&str, &str> = known.iter().map(|(new, old)| (new.as_str(), old.as_str())).collect();
    for (w, (_, _, item)) in was.iter_mut().zip(&items).filter(|(w, _)| w.is_none()) {
        *w = earlier.get(item.id.as_str()).and_then(|old| at.get(old)).copied().filter(|k| taken.insert(*k));
    }
    let named: HashMap<&str, &Activity> = now.activities.iter().filter(|a| !ids.contains(a.id.as_str())).map(|a| (a.name.trim(), a)).collect();
    for (w, (_, _, item)) in was.iter_mut().zip(&items).filter(|(w, i)| w.is_none() && !i.2.name.is_empty()) {
        let before = named.get(item.name.as_str()).map(|a| a.id.as_str());
        *w = before.and_then(|b| earlier.get(b).or(Some(&b)).and_then(|old| at.get(old))).copied().filter(|k| taken.insert(*k));
    }
    let mut gone: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, a) in base.activities.iter().enumerate().rev().filter(|(k, _)| !taken.contains(k)) {
        gone.entry(a.name.trim()).or_default().push(k);
    }
    for (w, (_, _, item)) in was.iter_mut().zip(&items).filter(|(w, i)| w.is_none() && !i.2.name.is_empty()) {
        *w = gone.get_mut(item.name.as_str()).and_then(Vec::pop);
        taken.extend(*w);
    }

    let mut p = base.clone();
    let removed: HashSet<String> = base.activities.iter().enumerate().filter(|(k, _)| !taken.contains(k)).map(|(_, a)| a.id.clone()).collect();
    crate::edit::forget(&mut p, &removed);
    let mut renames: Renames = known.iter().filter(|(new, _)| !ids.contains(new.as_str())).cloned().collect();
    let mut changed = HashMap::new();
    for (w, (_, _, item)) in was.iter().zip(&items) {
        if let Some(old) = w.and_then(|k| base.activities.get(k)).filter(|a| a.id != item.id) {
            renames.push((item.id.clone(), old.id.clone()));
            changed.insert(old.id.clone(), item.id.clone());
        }
    }
    crate::edit::rename(&mut p, &changed);

    // The activities in the text's order, each with what the text doesn't say as it was.
    let mut resized = Vec::new();
    let mut activities = Vec::with_capacity(items.len());
    for (k, (w, (line, parent, item))) in was.iter().zip(&items).enumerate() {
        let old = w.and_then(|k| base.activities.get(k));
        let mut a = old.cloned().unwrap_or_else(|| Activity { duration: if item.level.is_some() { 0 } else { USUAL_DAYS }, ..Activity::default() });
        a.id = item.id.clone();
        if a.name.trim() != item.name {
            a.name = item.name.clone();
        }
        let parent = parent.and_then(|k| items.get(k)).map(|(_, _, i)| i.id.clone());
        a.parent = parent;
        let held = from_of(&a);
        let was_milestone = a.kind.is_milestone();
        a.kind = item.kind.unwrap_or(ActivityKind::Task);
        // No longer a milestone, and no duration said yet.
        if was_milestone && !a.kind.is_milestone() && item.level.is_none() && a.working_days() == 0 {
            a.duration = USUAL_DAYS;
        }
        match &item.from {
            Some((d, span)) => {
                a.constraint = Some(match a.kind {
                    ActivityKind::FinishMilestone => Constraint::FinishOnOrAfter(*d),
                    _ => Constraint::StartOnOrAfter(*d),
                });
                if let (Some(c), Some(s)) = (a.constraint, a.secondary_constraint)
                    && !Constraint::pairs(c, s)
                {
                    let message = EngineError::ConstraintPair(a.id.clone()).to_string();
                    return Err(vec![Problem { line: *line, span: span.clone(), message }]);
                }
            }
            // Taken out of the text: a second constraint beside it stands alone.
            None if held.is_some() => a.constraint = a.secondary_constraint.take(),
            None => {}
        }
        if let Some(d) = item.duration {
            let calendar = a.calendar.as_deref().and_then(|n| base.calendars.iter().find(|c| c.name == n)).unwrap_or(&base.calendar);
            let (days, minutes) = match d {
                Duration::Days(d) => (d, None),
                Duration::Minutes(m) => ((m + 479) / 480, Some(m)),
                Duration::Part(d) => {
                    let m = (d * calendar.day_minutes() as f64).round() as i64;
                    ((m + 479) / 480, Some(m))
                }
            };
            let same = a.duration_minutes == minutes && (minutes.is_some() || a.duration == days);
            if !same {
                if old.is_some() {
                    resized.push((k, a.working_minutes(calendar.day_minutes())));
                }
                (a.duration, a.duration_minutes) = (days, minutes);
            }
        }
        activities.push(a);
    }
    p.activities = activities;

    // The relationships: those still said as they were, in their places; then the new ones.
    let mut wanted: HashMap<(&str, &str, String), &Tie> = HashMap::new();
    for (_, _, item) in &items {
        for t in &item.ties {
            wanted.insert((&t.id, &item.id, tie_text(t.kind, t.lag, t.minutes, t.lag_kind)), t);
        }
    }
    let mut ties = Vec::with_capacity(wanted.len());
    for r in &p.relationships {
        if wanted.remove(&(r.predecessor.as_str(), r.successor.as_str(), tie_text(r.kind, r.lag, r.lag_minutes, r.lag_kind))).is_some() {
            ties.push(r.clone());
        }
    }
    for (_, _, item) in &items {
        for t in &item.ties {
            if wanted.remove(&(t.id.as_str(), item.id.as_str(), tie_text(t.kind, t.lag, t.minutes, t.lag_kind))).is_some() {
                ties.push(Relationship {
                    predecessor: t.id.clone(),
                    successor: item.id.clone(),
                    kind: t.kind,
                    lag: t.lag,
                    lag_minutes: t.minutes,
                    lag_kind: t.lag_kind,
                });
            }
        }
    }
    p.relationships = ties;
    // Assignments follow a new duration by their activity's duration type, as in `activity.edit`.
    for (k, before) in resized {
        crate::resources::before_duration(&mut p, k, before);
        crate::resources::after_duration(&mut p, k);
    }
    if let Some(n) = name.filter(|n| n != p.name.trim()) {
        p.name = n;
    }
    if let Some(d) = start {
        p.start = d;
    }
    Ok((p, renames))
}

impl Session {
    /// The project as text.
    pub fn script(&self) -> String {
        write(&self.project)
    }

    /// The project a text is laid over, and the renames made so far. Going on with the same
    /// editing, the project as it was when that began: a line cut and put back has lost nothing.
    fn script_base(&self, go_on: bool) -> (&Project, Renames) {
        self.script.as_ref().filter(|_| go_on).map_or((&self.project, Renames::new()), |(p, r)| (p, r.clone()))
    }

    /// What is wrong with `text`, line by line: empty when `project.script` would take it.
    pub fn script_problems(&self, text: &str, go_on: bool) -> Vec<Problem> {
        let (base, known) = self.script_base(go_on);
        match merge(text, base, &known, &self.project) {
            Err(problems) => problems,
            Ok((p, _)) => match self.compute(&p) {
                Err(e) if fatal(&e) => vec![placed(text, &e)],
                _ => Vec::new(),
            },
        }
    }

    /// `project.script`: `text` laid over the project. With `continue`, it goes on with the
    /// editing the texts before it began: what they took out and this one has again comes back
    /// whole. With `step` false, it is one change with the text before it: one undo for both.
    pub(crate) fn run_script(&mut self, params: &Value) -> Result<(), EngineError> {
        const C: &str = "project.script";
        let text = params.get("text").and_then(Value::as_str).ok_or_else(|| EngineError::Param(C.into(), "text".into()))?;
        if text.len() > MAX_TEXT {
            return Err(EngineError::Value(C.into(), "text".into()));
        }
        let flag = |name: &str, usual: bool| params.get(name).and_then(Value::as_bool).unwrap_or(usual);
        let (go_on, step) = (flag("continue", false), flag("step", true));
        let (base, known) = self.script_base(go_on);
        let (project, renames) = merge(text, base, &known, &self.project).map_err(|p| script_error(p.into_iter().next()))?;
        if project == self.project {
            return Ok(());
        }
        let schedule = self.compute(&project);
        if let Err(e) = &schedule
            && fatal(e)
        {
            return Err(script_error(Some(placed(text, e))));
        }
        let old = std::mem::replace(&mut self.project, project);
        let base = self.script.take().filter(|_| go_on).map_or_else(|| old.clone(), |(p, _)| p);
        self.script = Some((base, renames));
        let joined = go_on && !step && self.redo.is_empty() && self.undo_label() == Some(tr!("undo-script").as_str());
        if !joined {
            self.push_undo(tr!("undo-script"), old);
        } else if self.undo.last().is_some_and(|(_, before)| *before == self.project) {
            // Back to where the step began: nothing left to undo.
            self.undo.pop();
        }
        self.redo.clear();
        self.schedule = schedule;
        self.modified = true;
        Ok(())
    }
}

/// An error no project is kept with.
fn fatal(e: &ScheduleError) -> bool {
    matches!(e, ScheduleError::Loop(_) | ScheduleError::ParentLoop(_) | ScheduleError::MilestoneParent(_))
}

fn script_error(problem: Option<Problem>) -> EngineError {
    let (line, message) = problem.map_or((0, String::new()), |p| (p.line, p.message));
    EngineError::Script(line + 1, message)
}

/// The scheduler's error at the first line of an activity it names.
fn placed(text: &str, e: &ScheduleError) -> Problem {
    let ids = match e {
        ScheduleError::Loop(ids) | ScheduleError::ParentLoop(ids) => ids.as_slice(),
        ScheduleError::MilestoneParent(id) => std::slice::from_ref(id),
        _ => &[],
    };
    let found = text.split('\n').enumerate().find_map(|(n, l)| match read_line(l).line {
        Line::Item(i) if ids.contains(&i.id) => Some((n, i.id_span)),
        _ => None,
    });
    let (line, span) = found.unwrap_or((0, 0..0));
    Problem { line, span, message: e.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apply(s: &mut Session, text: &str, go_on: bool) -> Result<(), EngineError> {
        s.run("project.script", &json!({"text": text, "continue": go_on, "step": !go_on}))
    }

    fn activity<'a>(s: &'a Session, id: &str) -> &'a Activity {
        s.project.activities.iter().find(|a| a.id == id).unwrap()
    }

    #[test]
    fn the_sample_reads_back_as_it_was() {
        let mut s = Session::default();
        let text = s.script();
        assert!(text.starts_with("# Sample — a small building\nstart: 2026-11-02\n\n## W1 Design\n- M0 Project start | milestone\n"), "{text}");
        assert!(text.contains("- A30 Structural design | 10d | after A20 SS+5\n"), "{text}");
        assert!(text.contains("- C40 Plaster | 12d | after C20, C30, C10 FF+5\n"), "{text}");
        assert!(text.ends_with("\n---\n- M9 Handover | finish milestone | after C50\n"), "{text}");
        let before = s.project.clone();
        apply(&mut s, &text, false).unwrap();
        assert_eq!(s.project, before);
        assert!(!s.modified && s.undo_label().is_none(), "nothing changed, nothing to undo");
    }

    /// Everything a relationship and a duration can be, odd IDs and names, nested summaries and
    /// an activity after one of them: the text says it all back.
    #[test]
    fn odd_projects_read_back_as_they_were() {
        let mut s = Session::default();
        let p = &mut s.project;
        p.name = "A | B \\ C".into();
        let a = |id: &str, name: &str, parent: Option<&str>| Activity {
            id: id.into(),
            name: name.into(),
            duration: 3,
            parent: parent.map(str::to_string),
            ..Activity::default()
        };
        p.activities = vec![
            a("top", "", None),
            a("S", "Outer", None),
            a("S.1", "Inner", Some("S")),
            a("A 1", "with | bar", Some("S.1")),
            a("x,`y|", "two\nlines after 5d", Some("S.1")),
            a("Z", "after the inner summary", Some("S")),
            a("E", "an empty summary", None),
            a("L", "last", None),
        ];
        p.activities[3].duration_minutes = Some(90);
        p.activities[5].duration_minutes = Some(720);
        p.activities[6].duration = 0;
        let r = |a: &str, b: &str, kind, lag, lag_minutes, lag_kind| Relationship {
            predecessor: a.into(),
            successor: b.into(),
            kind,
            lag,
            lag_minutes,
            lag_kind,
        };
        use RelationshipType::*;
        p.relationships = vec![
            r("A 1", "x,`y|", StartToStart, 0, None, LagKind::Percent(3350)),
            r("A 1", "x,`y|", FinishToFinish, -2, None, LagKind::Working),
            r("x,`y|", "Z", FinishToStart, 1, None, LagKind::Elapsed),
            r("A 1", "Z", FinishToStart, 0, Some(-90), LagKind::Working),
            r("Z", "L", StartToFinish, 0, Some(120), LagKind::Working),
            r("top", "L", FinishToStart, 0, None, LagKind::Percent(-50)),
        ];
        s.reschedule();
        for lang in Lang::ALL {
            let mut problems = Vec::new();
            let text = {
                mkperth_i18n::set(lang);
                let text = s.script();
                problems.extend(s.script_problems(&text, false));
                text
            };
            mkperth_i18n::set(Lang::En);
            assert_eq!(problems, [], "{text}");
            let (back, renames) = merge(&text, &s.project, &Renames::new(), &s.project).unwrap();
            assert_eq!(back, s.project, "{text}");
            assert!(renames.is_empty());
        }
    }

    /// The duration, a relationship, a new activity and a section, typed; the constraint and the
    /// calendar the text doesn't say stay.
    #[test]
    fn edits_land_and_the_rest_stays() {
        let mut s = Session::default();
        let text = s
            .script()
            .replace("Painting | 10d | after C40", "Painting | 12d | after C40 FS+2")
            .replace("- B40 Frame cure | 7d", "- B35 Inspect the frame | 1d | após B30\n- B40 Frame cure | 1.5d");
        apply(&mut s, &(text + "\n## W4 Garden\n- D10 Trees | após C50 TI + 3\n"), false).unwrap();
        assert_eq!((activity(&s, "C50").duration, activity(&s, "C50").constraint.is_some()), (12, true));
        assert_eq!(activity(&s, "B40").duration_minutes, Some(720), "a day and a half of eight hours");
        assert_eq!(activity(&s, "B40").calendar.as_deref(), Some("Seven days"));
        assert_eq!(activity(&s, "B35").parent.as_deref(), Some("W2"));
        assert_eq!((activity(&s, "D10").parent.as_deref(), activity(&s, "D10").duration), (Some("W4"), USUAL_DAYS));
        let tie = |a: &str, b: &str| s.project.relationships.iter().find(|r| r.predecessor == a && r.successor == b).map(|r| r.lag);
        assert_eq!((tie("C40", "C50"), tie("B30", "B35"), tie("C50", "D10")), (Some(2), Some(0), Some(3)));
        s.run("edit.undo", &Value::Null).unwrap();
        assert_eq!(s.project, Session::default().project, "one undo");
    }

    /// An editing in many steps: a line cut and put back elsewhere keeps its resources; an ID and
    /// then a name changed is the same activity; one undo takes it all back.
    #[test]
    fn lines_moved_and_renamed_keep_what_they_had() {
        let mut s = Session::default();
        s.run("resource.add", &json!({"id": "ANA", "name": "Ana"})).unwrap();
        s.run("assignment.add", &json!({"activity": "M9", "resource": "ANA"})).ok();
        s.run("assignment.add", &json!({"activity": "C50", "resource": "ANA"})).unwrap();
        s.run("comment.add", &json!({"activity": "C50", "text": "Which colour?"})).unwrap();
        let before = s.project.clone();
        let text = s.script();
        let line = "- C50 Painting | 10d | after C40\n";
        // Cut (M9 no longer after it), then pasted under Design.
        let cut = text.replace(line, "").replace(" | after C50", "");
        apply(&mut s, &cut, true).unwrap();
        assert!(!s.project.assignments.iter().any(|a| a.activity == "C50"), "its assignment goes with it");
        let pasted = cut.replace("## W2", &format!("{line}\n## W2"));
        apply(&mut s, &pasted, true).unwrap();
        assert!(s.project.assignments.iter().any(|a| a.activity == "C50"), "and comes back with it");
        assert_eq!(activity(&s, "C50").parent.as_deref(), Some("W1"));
        let renamed = pasted.replace("C50 Painting", "P1 Painting");
        apply(&mut s, &renamed, true).unwrap();
        apply(&mut s, &renamed.replace("P1 Painting", "P1 Paint the walls"), true).unwrap();
        assert_eq!(activity(&s, "P1").name, "Paint the walls");
        assert!(activity(&s, "P1").constraint.is_some());
        apply(&mut s, &renamed.replace("P1 Painting", "P2 Paint the walls"), true).unwrap();
        apply(&mut s, &renamed.replace("P1 Painting", "P1 Paint the walls"), true).unwrap();
        assert!(s.project.assignments.iter().any(|a| a.activity == "P1") && s.project.comments.iter().any(|c| c.activity == "P1"));
        s.run("edit.undo", &Value::Null).unwrap();
        assert_eq!(s.project, before);
    }

    /// Steps of one editing undone one by one, and a line put back after an undo still whole;
    /// another command ends the editing.
    #[test]
    fn steps_undo_one_by_one() {
        let mut s = Session::default();
        s.run("comment.add", &json!({"activity": "C50", "text": "Which colour?"})).unwrap();
        let text = s.script();
        let step = |s: &mut Session, text: &str| s.run("project.script", &json!({"text": text, "continue": true})).unwrap();
        let cut = text.replace("- C50 Painting | 10d | after C40\n", "").replace(" | after C50", "");
        step(&mut s, &text.replace("Masonry | 15d", "Masonry | 16d"));
        step(&mut s, &cut);
        step(&mut s, &cut.replace("Masonry | 15d", "Masonry | 17d"));
        s.run("edit.undo", &Value::Null).unwrap();
        assert_eq!((activity(&s, "C10").duration, s.project.comments.len()), (15, 0));
        step(&mut s, &text);
        assert_eq!(s.project.comments.len(), 1);
        s.run("edit.undo", &Value::Null).unwrap();
        s.run("edit.undo", &Value::Null).unwrap();
        assert_eq!(activity(&s, "C10").duration, 16);
        s.run("activity.edit", &json!({"id": "C10", "notes": "kept"})).unwrap();
        step(&mut s, &text);
        assert_eq!(activity(&s, "C10").notes, "kept");
    }

    /// A day to start from, as a dragged bar sets it: written, changed and taken out.
    #[test]
    fn the_day_to_start_from() {
        let mut s = Session::default();
        s.run("activity.edit", &json!({"id": "B10", "constraint": {"type": "start-on-or-after", "date": "2026-12-07"}})).unwrap();
        s.run("activity.edit", &json!({"id": "M9", "constraint": {"type": "finish-on-or-after", "date": "2027-08-02"}})).unwrap();
        let text = s.script();
        assert!(text.contains("- B10 Earthworks | 6d | from 2026-12-07 | after A10 FS+10\n"), "{text}");
        assert!(text.contains("- M9 Handover | finish milestone | from 2027-08-02 | after C50\n"), "{text}");
        let text = text.replace("| from 2026-12-07", "| a partir de 2026-12-14").replace(" | from 2027-08-02", "");
        apply(&mut s, &text, false).unwrap();
        assert_eq!(activity(&s, "B10").constraint, Date::parse("2026-12-14").map(Constraint::StartOnOrAfter));
        assert_eq!(activity(&s, "M9").constraint, None);
        assert!(s.script_problems("- A x | from soon", false).len() == 1 && s.script_problems("- A x | from", false).is_empty());
    }

    #[test]
    fn a_new_duration_moves_the_assignments_as_an_edit_does() {
        let mut by_text = Session::default();
        by_text.run("resource.add", &json!({"id": "ANA", "name": "Ana"})).unwrap();
        by_text.run("assignment.add", &json!({"activity": "A20", "resource": "ANA"})).unwrap();
        let mut by_edit = by_text.clone();
        by_edit.run("activity.edit", &json!({"id": "A20", "duration": 30})).unwrap();
        let text = by_text.script().replace("design | 15d", "design | 30d");
        apply(&mut by_text, &text, false).unwrap();
        assert_eq!(by_text.project, by_edit.project);
    }

    #[test]
    fn problems_say_where_they_are_and_change_nothing() {
        let mut s = Session::default();
        let before = s.project.clone();
        for (text, line, at, says) in [
            ("# P\n- A10 Dig | 5d | after A99", 1, "A99", "A99"),
            ("- A10 Dig | soon", 0, "soon", "soon"),
            ("- A Dig\n- B Fill | after A XX", 1, "XX", "XX"),
            ("- A Dig\n- A Fill", 1, "A", "A"),
            ("- A Dig | after A", 0, "A", "itself"),
            ("hello", 0, "hello", "#"),
            ("start: someday", 0, "someday", "someday"),
            ("- A Dig | after B\n- B Fill | after A", 0, "A", "loop"),
            ("## M Gate | milestone\n- A Dig", 0, "M", "milestone"),
        ] {
            let found = s.script_problems(text, false);
            let first = found.first().unwrap_or_else(|| panic!("{text}"));
            let written = text.split('\n').nth(line).and_then(|l| l.get(first.span.clone()));
            assert_eq!((first.line, written), (line, Some(at)), "{text}: {first:?}");
            assert!(first.message.contains(says), "{text}: {}", first.message);
            assert!(matches!(apply(&mut s, text, false), Err(EngineError::Script(n, _)) if n == line + 1), "{text}");
        }
        assert_eq!(s.project, before);
        // Half-typed lines are no problem.
        assert_eq!(s.script_problems("#\n##\n-\n- A Dig |\n- B Fill | after\n- C Pave | after A,", false), []);
    }

    /// Any text at all is read without a panic, its stretches inside their lines.
    #[test]
    fn hostile_text_is_only_ever_an_error() {
        let long = format!("- A x | {}d", "9".repeat(400));
        let deep = format!("{} A x", "#".repeat(5000));
        for text in [
            "- `",
            "- `a",
            "- \\",
            "- A \\",
            "|||",
            "- | | |",
            "- é`ç|ã | após `",
            "- A | after `b`c+",
            "- A | 1e9d",
            "- A | -5d",
            "- A | after B +",
            "- A | after B SS+1e99",
            "- A | after B +999999999999999999",
            "#\u{a0}x",
            "-\u{3000}ç",
            "* A b | 0,5d",
            "início:",
            "- A | .d",
            "\r\n- A b\r",
            &long,
            &deep,
        ] {
            let s = Session::default();
            s.script_problems(text, false);
            for line in text.split('\n') {
                for (span, _) in pieces(line) {
                    assert!(line.get(span.clone()).is_some(), "{line}: {span:?}");
                }
                for (k, _) in line.char_indices() {
                    typed_tie(&line[..k]);
                }
            }
        }
    }

    #[test]
    fn the_id_being_typed_after_after() {
        assert_eq!(typed_tie("- A20 x | 5d | after A1"), Some((21, "A1".into())));
        assert_eq!(typed_tie("- A20 x | after A10, "), Some((21, String::new())));
        assert_eq!(typed_tie("- A20 x | after A10 S"), None, "its kind now");
        assert_eq!(typed_tie("- A20 x | after"), None);
        assert_eq!(typed_tie("- A20 the day after A"), None);
    }
}
