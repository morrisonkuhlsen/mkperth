//! MK Perth's window, laid out as an editor: a slim title bar with the menus; in the middle, the
//! open views as tabs over a bar of tools and the view itself (the table beside the Gantt
//! chart), the selected activity's calculation docked under it; the project's outline docked at
//! the left and one pane (details, filters…) at the right; a status bar that opens and shuts
//! them. Every action is in the command palette too. The UI only reads the session and acts
//! through `Session::run`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod activities;
pub mod backstage;
mod baselines_ui;
mod budget_ui;
mod calendars;
mod chrome;
pub mod code;
mod codes_ui;
mod comments_ui;
mod costs_ui;
mod datepick;
mod earned_ui;
mod external_ui;
pub mod fonts;
pub mod icons;
mod levelling_ui;
pub mod mark;
pub mod network;
mod outline;
mod palette;
mod pert_ui;
mod resources_view;
pub mod splash;
pub mod theme;

use std::path::{Path, PathBuf};

use mkperth_engine::Session;
use mkperth_engine::core::{ActivityKind, RelationshipType};
use mkperth_engine::i18n::{Lang, current, tr};
use mkperth_engine::sched::constraint_name;
use serde_json::json;

pub use activities::{Column, Editing, Options};
pub use calendars::{CalendarForm, periods_text, read_periods};
pub use comments_ui::CommentForm;
pub use mkperth_engine::core::Date;
pub use mkperth_engine::file_text;
pub use mkperth_engine::i18n;
pub use palette::Palette;
pub use resources_view::ResourceForm;
pub use theme::Tokens;

use icons::Icon;

/// Shows an open-file dialog; `None` when cancelled.
pub type PickOpen = Box<dyn Fn() -> Option<PathBuf>>;
/// Shows a save-file dialog suggesting a file name; `None` when cancelled.
pub type PickSave = Box<dyn Fn(&str) -> Option<PathBuf>>;
pub type Today = Box<dyn Fn() -> Option<Date>>;
/// The typeface families the system has; the bytes of one's face, bold and italic as asked
/// (the regular one when it has none such), the system's own interface face for an empty
/// family; keeping the choice for the next run.
pub type ListFonts = Box<dyn Fn() -> Vec<String>>;
pub type LoadFont = Box<dyn Fn(&str, bool, bool) -> Option<Vec<u8>>>;
pub type SaveFont = Box<dyn Fn(&fonts::FontChoice)>;
/// Who is using the app (signs comments), and the time now as comments show it.
pub type Who = Box<dyn Fn() -> String>;
/// Keeps the recent projects, newest first, for the next run.
pub type SaveRecent = Box<dyn Fn(&[PathBuf])>;
/// Keeps the activity table's width (`None`, its columns' own) for the next run.
pub type SaveTableWidth = Box<dyn Fn(Option<f32>)>;
/// In a browser: shows its file picker; the file chosen arrives later, through `TakeOpened`.
pub type StartOpen = Box<dyn Fn()>;
/// In a browser: a file picked, once it has arrived: its name and its text.
pub type TakeOpened = Box<dyn Fn() -> Option<(String, String)>>;
/// In a browser: hands the person a file to keep, by its name.
pub type Download = Box<dyn Fn(&str, &[u8])>;

/// What the platform provides: dialogs come in from the app, so the UI stays testable.
#[derive(Default)]
pub struct Services {
    pub pick_open: Option<PickOpen>,
    pub pick_save: Option<PickSave>,
    /// Today where the person is, for the chart's line.
    pub today: Option<Today>,
    pub save_recent: Option<SaveRecent>,
    pub save_table_width: Option<SaveTableWidth>,
    /// The person's name, for the comments they write.
    pub user: Option<Who>,
    /// The time now (`2026-10-23 14:05`), for the comments written.
    pub now: Option<Who>,
    pub fonts: Option<ListFonts>,
    pub load_font: Option<LoadFont>,
    pub save_font: Option<SaveFont>,
    /// In a browser, where there are no paths: files are picked and arrive later, and are
    /// downloaded to be kept.
    pub start_open: Option<StartOpen>,
    pub take_opened: Option<TakeOpened>,
    pub download: Option<Download>,
}

/// The views the rail switches between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Activities,
    /// The resources, the roles they fill and their assignments.
    Resources,
    /// The precedence diagram: activities as boxes, relationships as arrows.
    Network,
}

/// The Details pane's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetailsTab {
    #[default]
    General,
    Status,
    Relationships,
    Notes,
    /// Threads of comments on the activity.
    Comments,
    /// The resources assigned to the activity.
    Resources,
    /// Its costs and expenses.
    Costs,
}

/// The panes the strip at the right edge opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Details,
    Filters,
    /// The chart's notes: bands, markers, marked months.
    Notes,
    /// The calendars: weeks, work periods, holidays.
    Calendars,
    /// Resource levelling: what is over-allocated, the options, what was held.
    Levelling,
    /// PERT's analysis: the expected finish, its spread and its chances.
    Pert,
    /// The baselines: assigned, the one in use, deleted.
    Baselines,
    /// The costs: the currency, the project's, its spending, the cost accounts.
    Costs,
    /// The budget: the project's and its WBS's, the spending plan, the log, the funding.
    Budget,
    /// Earned value: the measures at the data date, the S-curve, the financial periods.
    EarnedValue,
    /// The activity codes and user-defined fields.
    Codes,
    /// The project's place in the EPS, the OBS and who answers for it.
    Organisation,
}

/// The note the Notes pane is making: its kind (0 a band, 1 a marker, 2 a month), name, dates
/// and colour (`#rrggbb`, empty for the default).
#[derive(Debug, Clone, Default)]
pub struct NoteForm {
    pub kind: u8,
    pub name: String,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub color: String,
}

/// A band (`month: false`, from and to) or a marked month (`month: true`, its first day) being
/// added where a double click was, its name typed in a small window there.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickNote {
    pub month: bool,
    pub from: Date,
    pub to: Date,
    pub name: String,
    pub at: egui::Pos2,
}

/// The colours a note can take besides its default: original picks, readable in both themes.
const NOTE_COLORS: [&str; 6] = ["#4a7fd4", "#3a9a5b", "#d08a2b", "#c4473f", "#8a5cc7", "#6b7280"];

/// What the last action said, for the status bar.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Info(String),
    Warning(String),
    Error(String),
}

const STATUS_HEIGHT: f32 = 26.0;
/// The docks' widths and the calculation's height until they are dragged, and how far they go.
const OUTLINE_WIDTH: f32 = 220.0;
const SIDE_WIDTH: f32 = 320.0;
const CALCULATION_HEIGHT: f32 = 220.0;
const CODE_WIDTH: f32 = 600.0;
const MIN_CODE: f32 = 240.0;
const OUTLINE_RANGE: (f32, f32) = (150.0, 420.0);
const SIDE_RANGE: (f32, f32) = (300.0, 560.0);
/// The least the centre keeps beside the docks: the outline gives way before it.
const MIN_CENTRE: f32 = 420.0;
/// The calculation folded: its header alone.
const CALCULATION_FOLDED: f32 = theme::BAR;

pub struct PerthApp {
    pub session: Session,
    pub services: Services,
    /// The activity selected, by index in the project.
    pub selected: Option<usize>,
    pub status: Option<Status>,
    /// The toolbar under the menus is hidden (Ctrl+F1).
    pub toolbar_hidden: bool,
    /// Presenting: the activities and the chart alone, full screen (F5; Esc ends it).
    pub presenting: bool,
    /// The interface's typeface, size and style; the one last set in egui, and the families the
    /// system has (asked once, when the menu needs them).
    pub font: fonts::FontChoice,
    font_set: Option<fonts::FontChoice>,
    font_families: Option<Vec<String>>,
    /// The File backstage, when it is open, and the page it shows.
    pub backstage: Option<backstage::Page>,
    /// The projects opened or saved lately, newest first.
    pub recent: Vec<PathBuf>,
    pub view: View,
    /// The views open as tabs over the main area, in the order they were opened; the
    /// activities always among them.
    pub open_views: Vec<View>,
    pub options: Options,
    /// The pane open beside the strip at the right edge, if any.
    pub side: Option<Side>,
    /// The Outline is open at the left; its summaries folded, by ID.
    pub outline: bool,
    pub outline_folded: std::collections::BTreeSet<String>,
    /// The project as text in the table's place, beside the chart, and its editor.
    pub code: bool,
    pub code_editor: code::Code,
    /// The docks' sizes, dragged at their edges.
    code_width: f32,
    outline_width: f32,
    side_width: f32,
    calculation_height: f32,
    /// The command palette, while it is open.
    pub palette: Option<Palette>,
    /// Save after every change (only when the project has a file).
    pub autosave: bool,
    /// The interface's zoom, in percent.
    pub zoom: u32,
    /// The table cell being edited in place.
    pub editing: Option<Editing>,
    /// The Details pane's new predecessor: its ID, the kind (FS, SS, FF, SF) and the lag.
    link: (String, RelationshipType, i64),
    /// The Details pane's tab.
    pub details_tab: DetailsTab,
    /// The Notes pane's new note.
    pub note_form: NoteForm,
    /// The activities chosen together (dragged over, Ctrl- or Shift-clicked), by index; the
    /// selected one among them.
    pub marked: std::collections::BTreeSet<usize>,
    /// A band or a marked month being added from a double click on the chart, in a small window
    /// where it happened.
    pub quick_note: Option<QuickNote>,
    /// What the Calendars pane is editing.
    pub calendar_form: CalendarForm,
    /// The levelling options as the Levelling pane edits them, and the project's they began as.
    /// The Levelling pane's form, and the options and activity codes it was made from.
    level_form: Option<(mkperth_engine::core::LevellingOptions, Vec<String>, levelling_ui::LevelForm)>,
    /// PERT's analysis and the project it was worked out for; the day its chance is asked for.
    pert_cache: Option<(mkperth_engine::core::Project, Result<mkperth_engine::sched::PertAnalysis, String>)>,
    pert_target: Option<Date>,
    /// The name typed for the next baseline.
    baseline_name: String,
    /// The new expense and cost account being typed.
    expense_form: costs_ui::ExpenseForm,
    costs_form: costs_ui::CostsForm,
    /// What the Budget pane shows and is typing.
    pub budget_form: budget_ui::BudgetForm,
    /// What the Codes and fields pane is typing.
    pub codes_form: codes_ui::CodesForm,
    /// The network view's scroll and zoom, and its layout.
    pub network: network::NetworkView,
    /// What the Organisation pane is typing.
    pub organisation_form: codes_ui::OrganisationForm,
    /// What Details' ties to other projects are typing.
    pub external_form: external_ui::ExternalForm,
    /// The resource selected in the Resources view, by index, and what that view is typing.
    pub resource_selected: Option<usize>,
    pub resource_form: ResourceForm,
    /// What the Comments tab is typing.
    pub comment_form: CommentForm,
    /// The selected activity's calculation, in words: (its index, the lines).
    calculation: Option<(usize, Calculation)>,
    /// The calculation folded down to its header, the table taking its room.
    pub calculation_folded: bool,
    themed: bool,
    title: String,
}

impl Default for PerthApp {
    fn default() -> Self {
        PerthApp::new(Services::default())
    }
}

/// Working minutes in days of `day_minutes`, with the decimals they need, in the language's
/// decimal mark.
pub fn days_text(minutes: i64, day_minutes: i64) -> String {
    let d = day_minutes.max(1);
    let text =
        if minutes % d == 0 { (minutes / d).to_string() } else { format!("{:.2}", minutes as f64 / d as f64).trim_end_matches('0').to_string() };
    i18n::decimal(&text)
}

/// A date as the language writes it.
/// A date typed as it's shown (31/12/2026, 31-Dec-26) or as 2026-12-31.
pub fn read_date(text: &str) -> Option<Date> {
    let text = text.trim();
    if let Some(d) = Date::parse(text) {
        return Some(d);
    }
    let parts: Vec<&str> = text.split(['/', '-', '.', ' ']).filter(|p| !p.is_empty()).collect();
    let [day, month, year] = parts.as_slice() else { return None };
    let month = month.parse::<u32>().ok().or_else(|| {
        (1..=12u32).find(|m| {
            let name = tr!(&format!("month-{m}"));
            name.eq_ignore_ascii_case(month) || name.get(..3).zip(month.get(..3)).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
        })
    })?;
    let year = year.parse::<i32>().ok().map(|y| if (0..100).contains(&y) && year.len() <= 2 { 2000 + y } else { y })?;
    Date::from_ymd(year, month, day.parse().ok()?)
}

/// A date that can be typed: shown as the language writes it, set when Enter is pressed or the
/// field is left. Returns the change: a date, or none when emptied. `label` names it.
pub(crate) fn date_field(ui: &mut egui::Ui, id: egui::Id, label: egui::Id, current: Option<Date>, width: f32) -> Option<Option<Date>> {
    let shown = current.map(show_date).unwrap_or_default();
    // The text typed so far, kept while the field has focus.
    let key = id.with("text");
    let mut text = ui.data_mut(|d| d.get_temp::<(String, String)>(key)).filter(|(was, _)| *was == shown).map_or(shown.clone(), |(_, t)| t);
    let response = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(width).hint_text(tr!("date-hint"))).labelled_by(label);
    let mut changed = None;
    if response.lost_focus() {
        let typed = text.trim();
        if typed.is_empty() {
            changed = current.is_some().then_some(None);
        } else if let Some(d) = read_date(typed) {
            changed = (Some(d) != current).then_some(Some(d));
        }
        ui.data_mut(|d| d.remove::<(String, String)>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, (shown, text)));
    }
    changed
}

pub fn show_date(d: Date) -> String {
    let (y, m, day) = d.ymd();
    match current() {
        Lang::PtBr => format!("{day:02}/{m:02}/{y:04}"),
        Lang::En => format!("{day:02}-{}-{:02}", tr!(&format!("month-{m}")), y.rem_euclid(100)),
    }
}

impl PerthApp {
    pub fn new(services: Services) -> Self {
        PerthApp {
            session: Session::default(),
            services,
            selected: None,
            status: None,
            toolbar_hidden: false,
            presenting: false,
            font: fonts::FontChoice::default(),
            font_set: None,
            font_families: None,
            backstage: None,
            recent: Vec::new(),
            view: View::default(),
            open_views: vec![View::Activities],
            options: Options { late_bars: true, links: true, baseline_bars: true, hidden: activities::HIDDEN, ..Options::default() },
            side: None,
            outline: true,
            outline_folded: Default::default(),
            code: false,
            code_editor: code::Code::default(),
            code_width: CODE_WIDTH,
            outline_width: OUTLINE_WIDTH,
            side_width: SIDE_WIDTH,
            calculation_height: CALCULATION_HEIGHT,
            palette: None,
            autosave: false,
            zoom: 100,
            editing: None,
            link: (String::new(), RelationshipType::FinishToStart, 0),
            details_tab: DetailsTab::default(),
            note_form: NoteForm::default(),
            marked: std::collections::BTreeSet::new(),
            quick_note: None,
            calendar_form: CalendarForm::default(),
            level_form: None,
            pert_cache: None,
            pert_target: None,
            baseline_name: String::new(),
            expense_form: Default::default(),
            costs_form: Default::default(),
            budget_form: Default::default(),
            codes_form: Default::default(),
            network: Default::default(),
            organisation_form: Default::default(),
            external_form: Default::default(),
            resource_selected: None,
            resource_form: ResourceForm::default(),
            comment_form: CommentForm::default(),
            calculation: None,
            calculation_folded: false,
            themed: false,
            title: String::new(),
        }
    }

    /// Runs a command, keeping what it said for the status bar.
    pub fn run(&mut self, id: &str, params: serde_json::Value) {
        self.status = Some(match self.session.run(id, &params) {
            Ok(()) => match id {
                "project.open" | "project.sample" if !self.session.warnings.is_empty() => Status::Warning(format!(
                    "{} {}",
                    tr!("status-opened", name = self.session.project.name.as_str()),
                    self.session.warnings.join("; ")
                )),
                "project.open" | "project.sample" => Status::Info(tr!("status-opened", name = self.session.project.name.as_str())),
                "project.new" => Status::Info(tr!("status-new")),
                "project.save" => {
                    Status::Info(tr!("status-saved", path = self.session.path.as_deref().map(|p| p.display().to_string()).unwrap_or_default()))
                }
                "edit.undo" => Status::Info(tr!("status-undone")),
                "edit.redo" => Status::Info(tr!("status-redone")),
                "project.schedule" => Status::Info(tr!("status-scheduled")),
                _ if self.session.schedule.is_err() => Status::Warning(tr!("status-not-scheduled")),
                _ => Status::Info(tr!("status-changed")),
            },
            Err(e) => Status::Error(e.to_string()),
        });
        if matches!(id, "project.open" | "project.save") && matches!(self.status, Some(Status::Info(_) | Status::Warning(_))) {
            self.remember();
        }
        if matches!(id, "project.new" | "project.open" | "project.sample") {
            self.selected = None;
        }
        // The text is another project's, or this one's as it was before the command.
        if matches!(id, "project.new" | "project.open" | "project.open-text" | "project.sample") {
            self.code_editor = code::Code::default();
        }
        self.code_editor.stale = true;
        // A selection past the end (an activity deleted, an undo) goes.
        if self.selected.is_some_and(|i| i >= self.session.project.activities.len()) {
            self.selected = None;
        }
        self.calculation = None;
    }

    /// Puts the open project's file first among the recent ones, and keeps the list.
    fn remember(&mut self) {
        let Some(path) = self.session.path.clone() else { return };
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(backstage::RECENT);
        if let Some(save) = &self.services.save_recent {
            save(&self.recent);
        }
    }

    /// A bar dragged on the chart, as a change to its activity (one undo): moved, it starts on or
    /// after its new day; its finish dragged, its duration is the working days from its start
    /// to the new finish on its calendar; its start dragged, both, the finish kept.
    fn edit_bar(&mut self, edit: activities::BarEdit) {
        use mkperth_engine::core::Constraint;
        let p = &self.session.project;
        let Some(a) = p.activities.get(edit.index) else { return };
        let calendar = a.calendar.as_deref().and_then(|n| p.calendars.iter().find(|c| c.name == n)).unwrap_or(&p.calendar);
        let working = |from: Date, to: Date| -> i64 {
            let (mut d, mut n) = (from, 0i64);
            while d <= to && n < mkperth_engine::sched::MAX_SPAN {
                n += i64::from(calendar.is_working(d));
                match d.succ() {
                    Some(next) => d = next,
                    None => break,
                }
            }
            n.max(1)
        };
        // A finish milestone holds its finish; anything else its start.
        let (code, date, constraint) = match a.kind {
            ActivityKind::FinishMilestone => ("finish-on-or-after", edit.finish, Constraint::FinishOnOrAfter(edit.finish)),
            _ => ("start-on-or-after", edit.start, Constraint::StartOnOrAfter(edit.start)),
        };
        let mut params = json!({"id": a.id});
        if let Some(map) = params.as_object_mut() {
            if edit.mode != activities::BarMode::Finish {
                map.insert("constraint".into(), json!({"type": code, "date": date.to_string()}));
                // A secondary that wouldn't stand beside the new one goes.
                if a.secondary_constraint.is_some_and(|s| !Constraint::pairs(constraint, s)) {
                    map.insert("secondary_constraint".into(), serde_json::Value::Null);
                }
            }
            if edit.mode != activities::BarMode::Move {
                map.insert("duration".into(), json!(working(edit.start, edit.finish)));
            }
        }
        self.run("activity.edit", params);
        self.selected = Some(edit.index);
        self.marked = std::iter::once(edit.index).collect();
    }

    /// The small window a double click on the chart opens: a band's name and days, or a marked
    /// month's name; Enter or Add adds it, Esc or Cancel drops it.
    fn quick_note_window(&mut self, ctx: &egui::Context) {
        let Some(mut note) = self.quick_note.clone() else { return };
        let mut add = false;
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let title = if note.month {
            let (y, m, _) = note.from.ymd();
            tr!("quick-month", month = format!("{} {y}", tr!(&format!("month-{m}"))).as_str())
        } else {
            tr!("quick-band")
        };
        egui::Window::new(title)
            .id(egui::Id::unique("quick-note"))
            .collapsible(false)
            .resizable(false)
            .fixed_pos(note.at + egui::vec2(8.0, 8.0))
            .show(ctx, |ui| {
                let label = ui.label(tr!("notes-name")).id;
                let response =
                    ui.add(egui::TextEdit::singleline(&mut note.name).desired_width(220.0).hint_text(tr!("quick-name-hint"))).labelled_by(label);
                if !response.has_focus() && note.name.is_empty() {
                    response.request_focus();
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    add = true;
                }
                if !note.month {
                    egui::Grid::new("quick-note-days").num_columns(2).show(ui, |ui| {
                        let from = ui.label(tr!("notes-from")).id;
                        if let Some(Some(d)) = date_field(ui, egui::Id::unique("quick-from"), from, Some(note.from), 110.0) {
                            note.from = d;
                            note.to = note.to.max(d);
                        }
                        ui.end_row();
                        let to = ui.label(tr!("notes-to")).id;
                        if let Some(Some(d)) = date_field(ui, egui::Id::unique("quick-to"), to, Some(note.to), 110.0) {
                            note.to = d.max(note.from);
                        }
                        ui.end_row();
                    });
                }
                ui.horizontal(|ui| {
                    add |= ui.add_enabled(!note.name.trim().is_empty(), egui::Button::new(tr!("notes-add"))).clicked();
                    cancel |= ui.button(tr!("comments-cancel")).clicked();
                });
            });
        if add && !note.name.trim().is_empty() {
            let (command, params) = if note.month {
                ("month-mark.add", json!({"month": note.from.to_string(), "name": note.name.trim()}))
            } else {
                ("band.add", json!({"name": note.name.trim(), "from": note.from.to_string(), "to": note.to.to_string()}))
            };
            self.run(command, params);
            self.quick_note = None;
        } else if cancel {
            self.quick_note = None;
        } else {
            self.quick_note = Some(note);
        }
    }

    /// A copy of the project in `format`, where the person picks; the open project stays as it was.
    pub fn export(&mut self, format: mkperth_engine::Format) {
        let extension = format.extension();
        let suggested = format!("{}.{extension}", self.session.project.name.replace(['/', '\\'], "-"));
        if let (None, Some(download)) = (&self.services.pick_save, &self.services.download) {
            let (text, warnings) = self.session.text(Some(format));
            download(&suggested, &mkperth_engine::file_bytes(&text, format));
            self.session.warnings = warnings;
            return;
        }
        if let Some(path) = self.services.pick_save.as_ref().and_then(|pick| pick(&suggested)) {
            self.run("project.export", json!({"path": path.display().to_string(), "format": format.code()}));
        }
    }

    /// What the File backstage asked for.
    fn backstage_act(&mut self, ctx: &egui::Context, action: backstage::Action) {
        use backstage::Action;
        let close = |app: &mut Self| {
            if matches!(app.status, Some(Status::Info(_) | Status::Warning(_))) {
                app.backstage = None;
            }
        };
        match action {
            Action::Back => self.backstage = None,
            Action::Page(page) => self.backstage = Some(page),
            Action::Blank => {
                self.new_project();
                close(self);
            }
            Action::Sample => {
                self.run("project.sample", json!(null));
                close(self);
            }
            Action::Open(path) => {
                self.open(&path);
                close(self);
            }
            Action::Browse => {
                let before = self.session.path.clone();
                self.pick_and_open();
                if self.session.path != before {
                    close(self);
                }
            }
            Action::Save => self.save(),
            Action::SaveAs => self.save_as(),
            Action::Export(extension) => self.export(extension),
            Action::Latex => self.export_latex(),
            Action::NetworkSvg => self.export_network(),
            Action::ToggleAutoSave => self.toggle_autosave(),
            Action::Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// A new, empty project from today (or, without a clock, from the open project's start).
    pub fn new_project(&mut self) {
        let start = self.services.today.as_ref().and_then(|today| today()).unwrap_or(self.session.project.start);
        self.run("project.new", json!({"start": start.to_string()}));
    }

    pub fn open(&mut self, path: &Path) {
        self.run("project.open", json!({"path": path.display().to_string()}));
    }

    fn pick_and_open(&mut self) {
        if let Some(path) = self.services.pick_open.as_ref().and_then(|pick| pick()) {
            self.open(&path);
        } else if let Some(start) = &self.services.start_open {
            // In a browser: the file arrives later (see `ui`).
            start();
        }
    }

    /// In a browser: the project downloaded as `name` in `format`; it counts as saved.
    fn deliver(&mut self, name: &str, format: mkperth_engine::Format) {
        let Some(download) = &self.services.download else { return };
        let (text, warnings) = self.session.text(Some(format));
        download(name, &mkperth_engine::file_bytes(&text, format));
        self.session.mark_saved(name, format, warnings);
        self.status = Some(Status::Info(tr!("status-downloaded", name = name)));
    }

    pub fn save(&mut self) {
        if self.services.download.is_some() {
            let name = self.session.path.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
            let format = self.session.format.unwrap_or(mkperth_engine::Format::Perth);
            let name = name.unwrap_or_else(|| format!("{}.json", self.session.project.name.replace(['/', '\\'], "-")));
            self.deliver(&name, format);
        } else if self.session.path.is_some() {
            self.run("project.save", json!(null));
        } else {
            self.save_as();
        }
    }

    /// AutoSave on or off; it needs a file, so switching it on asks for one first. In a browser
    /// there is none to save to: saving is a download.
    pub fn toggle_autosave(&mut self) {
        if self.services.download.is_some() {
            self.status = Some(Status::Info(tr!("status-no-autosave-web")));
            return;
        }
        if self.autosave {
            self.autosave = false;
        } else {
            if self.session.path.is_none() {
                self.save_as();
            }
            self.autosave = self.session.path.is_some();
        }
    }

    pub fn save_as(&mut self) {
        let suggested = format!("{}.json", self.session.project.name.replace(['/', '\\'], "-"));
        if self.services.pick_save.is_none() && self.services.download.is_some() {
            self.deliver(&suggested, mkperth_engine::Format::Perth);
            return;
        }
        if let Some(path) = self.services.pick_save.as_ref().and_then(|pick| pick(&suggested)) {
            self.run("project.save", json!({"path": path.display().to_string()}));
        }
    }

    fn act(&mut self, ctx: &egui::Context, action: chrome::Action) {
        use chrome::Action;
        match action {
            Action::Backstage => self.backstage = Some(backstage::Page::Home),
            Action::Schedule => self.run("project.schedule", json!(null)),
            Action::Undo => self.run("edit.undo", json!(null)),
            Action::Redo => self.run("edit.redo", json!(null)),
            Action::AddActivity => self.add_activity(),
            Action::DeleteActivity => self.delete_activity(),
            Action::CriticalOnly => self.options.critical_only = !self.options.critical_only,
            Action::LateBars => self.options.late_bars = !self.options.late_bars,
            Action::BaselineBars => self.options.baseline_bars = !self.options.baseline_bars,
            Action::Stripes => self.options.striped = !self.options.striped,
            Action::Compact => self.options.compact = !self.options.compact,
            Action::Baselines => self.side = Some(Side::Baselines),
            Action::Costs => self.side = Some(Side::Costs),
            Action::Budget => self.side = Some(Side::Budget),
            Action::EarnedValue => self.side = Some(Side::EarnedValue),
            Action::Codes => self.side = Some(Side::Codes),
            Action::Organisation => self.side = Some(Side::Organisation),
            Action::Links => self.options.links = !self.options.links,
            // The table back from under the text, or hidden and shown.
            Action::Table => self.options.table_hidden = !std::mem::take(&mut self.code) && !self.options.table_hidden,
            Action::Code => self.code = !self.code,
            Action::Options(params) => self.run("project.options", params),
            Action::TimeScale(step) => self.time_scale(step),
            Action::View(view) => self.open_view(view),
            Action::Theme(preference) => ctx.set_theme(preference),
            Action::ToggleToolbar => self.toolbar_hidden = !self.toolbar_hidden,
            Action::Search => self.side = Some(Side::Filters),
            Action::Palette => self.palette = Some(Palette::default()),
            Action::Outline => self.outline = !self.outline,
            Action::Calculation => self.calculation_folded = !self.calculation_folded,
            Action::Calendars => self.side = Some(Side::Calendars),
            Action::Levelling => self.side = Some(Side::Levelling),
            Action::Pert => self.side = Some(Side::Pert),
            Action::ToggleAutoSave => self.toggle_autosave(),
            Action::Link | Action::Unlink => {
                let ids = self.chosen_ids();
                if ids.len() >= 2 {
                    let command = if matches!(action, Action::Link) { "relationship.add" } else { "relationship.delete" };
                    self.run(command, json!({ "activities": ids }));
                }
            }
            Action::Indent => self.indent(),
            Action::Outdent => {
                let p = &self.session.project;
                if let Some(a) = self.selected.and_then(|i| p.activities.get(i)) {
                    // Beside its summary: under that summary's own, or at the top.
                    let up = a.parent.as_deref().and_then(|s| p.activities.iter().find(|x| x.id == s)).and_then(|s| s.parent.clone());
                    let params = json!({"id": a.id, "parent": up.unwrap_or_default()});
                    self.run("activity.edit", params);
                }
            }
            Action::Today => self.options.goto = self.options.today,
            Action::Locate => {
                if let Some(i) = self.selected {
                    self.options.goto = self.session.schedule.as_ref().ok().and_then(|s| s.activities.get(i)).map(|s| s.early_start);
                    self.options.goto_row = Some(i);
                }
            }
            Action::Level => {
                self.run("resource.level", json!({}));
                self.level_status();
            }
            Action::Present => self.present(ctx, true),
            Action::Font(choice) => {
                if let Some(save) = &self.services.save_font {
                    save(&choice);
                }
                self.font = choice;
            }
            Action::Comment => {
                if self.selected.is_some() {
                    self.side = Some(Side::Details);
                    self.details_tab = DetailsTab::Comments;
                }
            }
            Action::Language(lang) => {
                i18n::set(lang);
                self.calculation = None;
                self.code_editor.stale = true;
            }
        }
    }

    /// The Gantt chart's time scale: wider (`1`), narrower (`-1`), or fitted to the project (`0`).
    pub fn time_scale(&mut self, step: i8) {
        self.options.scale = match (step, self.options.scale) {
            (0, _) => None,
            // From the fitted scale, the first step makes a day 6 points wide.
            (_, None) => Some(if step > 0 { 6.0 } else { 2.0 }),
            (s, Some(scale)) => Some((scale * if s > 0 { 1.5 } else { 1.0 / 1.5 }).clamp(activities::MIN_SCALE, activities::MAX_SCALE)),
        };
    }

    /// A new activity after the selected one (or at the end), selected and its name being
    /// edited.
    pub fn add_activity(&mut self) {
        let after = self.selected.and_then(|i| self.session.project.activities.get(i)).map(|a| a.id.clone());
        let count = self.session.project.activities.len();
        self.run("activity.add", json!({ "after": after }));
        if self.session.project.activities.len() > count {
            let index = after.and_then(|a| self.session.project.activities.iter().position(|x| x.id == a)).map_or(count, |k| k + 1);
            self.selected = Some(index);
            let name = self.session.project.activities.get(index).map(|a| a.name.clone()).unwrap_or_default();
            self.editing = Some(Editing { index, column: Column::Name, text: name });
        }
    }

    /// Deletes the chosen activities (the selected one, or all of those chosen together), as one
    /// change.
    pub fn delete_activity(&mut self) {
        let mut chosen: std::collections::BTreeSet<usize> = self.marked.clone();
        chosen.extend(self.selected);
        let ids: Vec<String> = chosen.iter().filter_map(|i| self.session.project.activities.get(*i)).map(|a| a.id.clone()).collect();
        if !ids.is_empty() {
            self.run("activity.delete", json!({ "ids": ids }));
            self.selected = None;
            self.marked.clear();
        }
    }

    /// The IDs of the activities chosen (the marked ones, and the selected), in the table's order.
    fn chosen_ids(&self) -> Vec<String> {
        let chosen = |i: usize| self.marked.contains(&i) || self.selected == Some(i);
        activities::rows(&self.session)
            .into_iter()
            .filter(|(i, _)| chosen(*i))
            .filter_map(|(i, _)| self.session.project.activities.get(i).map(|a| a.id.clone()))
            .collect()
    }

    /// The selected activity under the one above it at its level in the WBS (which becomes a
    /// summary, if it wasn't).
    fn indent(&mut self) {
        let Some(i) = self.selected else { return };
        let rows = activities::rows(&self.session);
        let Some(at) = rows.iter().position(|(r, _)| *r == i) else { return };
        let depth = rows.get(at).map_or(0, |(_, d)| *d);
        let above =
            rows.get(..at).and_then(|before| before.iter().rev().take_while(|(_, d)| *d >= depth).find(|(_, d)| *d == depth)).map(|(r, _)| *r);
        let p = &self.session.project;
        let (Some(a), Some(parent)) = (p.activities.get(i), above.and_then(|k| p.activities.get(k))) else {
            let id = p.activities.get(i).map_or_else(String::new, |a| a.id.clone());
            self.status = Some(Status::Error(tr!("err-nothing-above", id = id.as_str())));
            return;
        };
        let params = json!({"id": a.id, "parent": parent.id});
        self.run("activity.edit", params);
    }

    /// The minutes of a working day on the calendar of the activity at `index`.
    pub fn day_minutes_of(&self, index: usize) -> i64 {
        let p = &self.session.project;
        p.activities
            .get(index)
            .and_then(|a| a.calendar.as_deref())
            .and_then(|n| p.calendars.iter().find(|c| c.name == n))
            .map_or(p.calendar.day_minutes(), |c| c.day_minutes())
    }

    /// An edit made in a table cell.
    fn commit(&mut self, index: usize, column: Column, text: String) {
        let Some(a) = self.session.project.activities.get(index) else { return };
        let id = a.id.clone();
        let params = match column {
            Column::Id if text.trim() != id => json!({"id": id, "new_id": text.trim()}),
            Column::Name if a.name != text => json!({"id": id, "name": text}),
            // Days, with a decimal point or comma for part of a day.
            Column::Duration => match text.trim().replace(',', ".").parse::<f64>() {
                Ok(d) if d.is_finite() && d >= 0.0 && d.fract() == 0.0 => {
                    if a.duration == d as i64 && a.duration_minutes.is_none() {
                        return;
                    }
                    json!({"id": id, "duration": d as i64})
                }
                Ok(d) if d.is_finite() && d >= 0.0 => {
                    let day = self.day_minutes_of(index);
                    json!({"id": id, "duration_minutes": (d * day as f64).round() as i64})
                }
                _ => {
                    self.status = Some(Status::Error(tr!("err-not-a-duration", text = text.as_str())));
                    return;
                }
            },
            // A day picked or typed: the start moves the activity (it starts on or after it),
            // the finish stretches it, as dragging its bar does.
            Column::Start | Column::Finish => {
                let Some(d) = read_date(&text) else {
                    self.status = Some(Status::Error(tr!("err-not-a-date", text = text.as_str())));
                    return;
                };
                let Some(s) = self.session.schedule.as_ref().ok().and_then(|s| s.activities.get(index)) else { return };
                let stretches = column == Column::Finish && a.kind == ActivityKind::Task && a.working_days() > 0;
                let edit = if stretches {
                    activities::BarEdit { index, mode: activities::BarMode::Finish, start: s.early_start, finish: d.max(s.early_start) }
                } else {
                    activities::BarEdit { index, mode: activities::BarMode::Move, start: d, finish: d }
                };
                let now = if column == Column::Start { s.early_start } else { s.early_finish };
                if d != now {
                    self.edit_bar(edit);
                }
                return;
            }
            _ => return,
        };
        self.run("activity.edit", params);
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        // Undo, redo and the keys that act on the selection only when no text box has the
        // keyboard: there they edit the text.
        if ctx.memory(|m| m.focused().is_none()) {
            let shortcut = |modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(modifiers, key)));
            if shortcut(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || shortcut(egui::Modifiers::COMMAND, egui::Key::Y) {
                self.run("edit.redo", json!(null));
            } else if shortcut(egui::Modifiers::COMMAND, egui::Key::Z) {
                self.run("edit.undo", json!(null));
            }
            if shortcut(egui::Modifiers::NONE, egui::Key::Insert) {
                self.add_activity();
            }
            if shortcut(egui::Modifiers::NONE, egui::Key::Delete) {
                self.delete_activity();
            }
            // Every activity chosen; Esc leaves the selected one alone.
            if shortcut(egui::Modifiers::COMMAND, egui::Key::A) {
                self.marked = (0..self.session.project.activities.len()).collect();
                self.selected = self.selected.or(self.marked.iter().next().copied());
            }
            // Read, not taken: the backstage and the quick window close on Esc too.
            if self.quick_note.is_none() && self.backstage.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.marked = self.selected.into_iter().collect();
            }
        }
        let shortcut = |modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(modifiers, key)));
        if shortcut(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S) {
            self.save_as();
        } else if shortcut(egui::Modifiers::COMMAND, egui::Key::S) {
            self.save();
        }
        if shortcut(egui::Modifiers::COMMAND, egui::Key::O) {
            self.pick_and_open();
        }
        if shortcut(egui::Modifiers::COMMAND, egui::Key::N) {
            self.new_project();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&chrome::PRESENT)) {
            self.present(ctx, !self.presenting);
        }
        if self.presenting && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.present(ctx, false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&chrome::COMMENT)) && self.selected.is_some() {
            self.side = Some(Side::Details);
            self.details_tab = DetailsTab::Comments;
        }
        if !self.presenting && self.backstage.is_none() {
            if ctx.input_mut(|i| i.consume_shortcut(&chrome::PALETTE)) {
                self.palette = if self.palette.is_some() { None } else { Some(Palette::default()) };
            }
            if ctx.input_mut(|i| i.consume_shortcut(&chrome::OUTLINE)) {
                self.outline = !self.outline;
            }
            if ctx.input_mut(|i| i.consume_shortcut(&chrome::CODE)) {
                self.code = !self.code;
            }
            if ctx.input_mut(|i| i.consume_shortcut(&chrome::CALCULATION)) {
                self.calculation_folded = !self.calculation_folded;
            }
        }
        if ctx.input_mut(|i| i.consume_shortcut(&chrome::TOGGLE_TOOLBAR)) {
            self.toolbar_hidden = !self.toolbar_hidden;
        }
        if shortcut(egui::Modifiers::NONE, egui::Key::F9) {
            self.run("project.schedule", json!(null));
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // A file picked in a browser, arrived.
        if let Some((name, text)) = self.services.take_opened.as_ref().and_then(|take| take()) {
            self.run("project.open-text", json!({"name": name, "text": text}));
        }
        if !self.themed {
            theme::apply(ui.ctx());
            self.themed = true;
        }
        if self.font_set.as_ref() != Some(&self.font) {
            // The default is the system's interface face, where the system has one to give.
            let (family, bold, italic) = match &self.font.family {
                Some(f) => (f.as_str(), self.font.bold, self.font.italic),
                None => ("", false, false),
            };
            let bytes = self.services.load_font.as_ref().and_then(|load| load(family, bold, italic));
            // The bold face for emphasis, unless it is the face already in use.
            let strong = self.services.load_font.as_ref().and_then(|load| load(family, true, italic)).filter(|b| Some(b) != bytes.as_ref());
            fonts::install(ui.ctx(), &self.font, bytes, strong);
            self.font_set = Some(self.font.clone());
        }
        if self.font_families.is_none() {
            self.font_families = Some(self.services.fonts.as_ref().map(|list| list()).unwrap_or_default());
        }
        self.handle_input(ui.ctx());
        self.options.today = self.services.today.as_ref().and_then(|today| today());
        // The project's name: Perth.jl names its files by id, so the name says more than the file.
        let name = if self.session.project.name.is_empty() {
            self.session.path.as_deref().and_then(Path::file_name).map_or_else(|| tr!("untitled"), |n| n.to_string_lossy().into_owned())
        } else {
            self.session.project.name.clone()
        };
        let document = format!("{}{name}", if self.session.modified { "• " } else { "" });
        let title = format!("{document} — MK Perth");
        if title != self.title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        let t = Tokens::get(ui.ctx());
        let whole = ui.ctx().content_rect();
        ui.painter().rect_filled(whole, 0.0, t.window);
        // Everything runs to the window's edges: docks, bars and panes are flush,
        // parted by hairlines.
        let mut root = ui.new_child(egui::UiBuilder::new().max_rect(whole).layout(egui::Layout::top_down(egui::Align::Min)));
        root.set_clip_rect(whole.intersect(ui.clip_rect()));
        let ui = &mut root;
        if self.presenting {
            self.presentation(ui);
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let path = self.path();
        let state = chrome::State {
            name: &name,
            modified: self.session.modified,
            has_file: self.session.path.is_some(),
            autosave: self.autosave,
            backstage: self.backstage.is_some(),
            font: &self.font,
            font_families: self.font_families.as_deref().unwrap_or_default(),
            critical_only: self.options.critical_only,
            late_bars: self.options.late_bars,
            baseline_bars: self.options.baseline_bars,
            striped: self.options.striped,
            compact: self.options.compact,
            links: self.options.links,
            table_hidden: self.options.table_hidden,
            code: self.code,
            float_kind: self.session.project.float_kind,
            data_date: self.session.project.data_date,
            progress_mode: self.session.project.progress_mode,
            critical_by: self.session.project.critical_by,
            fitted: self.options.scale.is_none(),
            view: self.view,
            undo: self.session.undo_label(),
            redo: self.session.redo_label(),
            selected: self.selected.is_some(),
            chosen: self.chosen_ids().len(),
            nested: self.selected.and_then(|i| self.session.project.activities.get(i)).is_some_and(|a| a.parent.is_some()),
            today: self.options.today.is_some(),
            toolbar_hidden: self.toolbar_hidden,
            path: &path,
        };
        let mut actions = Vec::new();
        actions.extend(chrome::header(ui, &state));
        // The File backstage covers everything under the header.
        if let Some(page) = self.backstage {
            for action in actions {
                self.act(ui.ctx(), action);
            }
            let schedule = self.session.schedule.as_ref().ok();
            let finish = schedule.map(|s| show_date(s.finish));
            let selected = self.selected.and_then(|i| self.session.project.activities.get(i)).map(|a| a.id.clone());
            let p = &self.session.project;
            let view = backstage::View {
                page,
                recent: &self.recent,
                name: &name,
                file_path: self.session.path.as_deref(),
                modified: self.session.modified,
                autosave: self.autosave,
                activities: p.activities.len(),
                relationships: p.relationships.len(),
                resources: p.resources.len(),
                calendars: 1 + p.calendars.len(),
                finish,
                selected: selected.as_deref(),
            };
            if let Some(action) = backstage::show(ui, &view) {
                self.backstage_act(ui.ctx(), action);
            }
            if self.autosave && self.session.modified && self.session.path.is_some() {
                self.run("project.save", json!(null));
            }
            return;
        }
        let commands = if self.palette.is_some() { chrome::commands(ui.ctx(), &state) } else { Vec::new() };

        // Each dock in a place of its own, clipped to it: what one holds never pushes the next
        // (a wide calendar row once pushed its neighbour out of the window).
        let body = (ui.available_height() - STATUS_HEIGHT).max(100.0);
        let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), body), egui::Sense::hover());
        let place = |ui: &mut egui::Ui, rect: egui::Rect| {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            child.set_width(rect.width());
            child.set_height(rect.height());
            child
        };
        let right = if self.side.is_some() { self.side_width.min(area.width() * 0.6).round() } else { 0.0 };
        // The outline steps aside in a window too narrow for it.
        let outline = self.outline && area.width() - right - self.outline_width >= MIN_CENTRE;
        let left = if outline { self.outline_width.round() } else { 0.0 };
        let centre = egui::Rect::from_min_max(egui::pos2(area.left() + left, area.top()), egui::pos2(area.right() - right, area.bottom()));

        let tabs = egui::Rect::from_min_size(centre.min, egui::vec2(centre.width(), theme::BAR));
        let tools_height = if self.toolbar_hidden { 0.0 } else { theme::BAR };
        let tools = egui::Rect::from_min_size(tabs.left_bottom(), egui::vec2(centre.width(), tools_height));
        actions.extend(chrome::toolbar(&mut place(ui, tools), &state));
        for action in actions {
            self.act(ui.ctx(), action);
        }
        self.view_tabs(&mut place(ui, tabs));
        let rest = egui::Rect::from_min_max(tools.left_bottom(), centre.max);
        let mut view = place(ui, rest);
        match self.view {
            View::Activities => self.left_pane(&mut view, rest.height()),
            View::Network => self.network_view(&mut view, rest.height()),
            View::Resources => self.resources_view(&mut view, rest.height()),
        }
        if outline {
            let rect = egui::Rect::from_min_max(area.min, egui::pos2(centre.left(), area.bottom()));
            let mut dock = place(ui, rect);
            dock.painter().rect_filled(rect, 0.0, t.paper);
            if let Some(i) = outline::show(&mut dock, &self.session, self.selected, &mut self.outline_folded) {
                self.selected = Some(i);
                self.marked = std::iter::once(i).collect();
                self.calculation = None;
                self.act(ui.ctx(), chrome::Action::Locate);
            }
            let edge = egui::Rect::from_min_max(egui::pos2(rect.right() - 1.0, rect.top()), rect.max);
            let (by, reset) = theme::dock_edge(ui, "outline", edge, true);
            self.outline_width = if reset { OUTLINE_WIDTH } else { (self.outline_width + by).clamp(OUTLINE_RANGE.0, OUTLINE_RANGE.1) };
        }
        if let Some(side) = self.side {
            let rect = egui::Rect::from_min_max(egui::pos2(centre.right(), area.top()), area.max);
            theme::sheet(&t).show(&mut place(ui, rect), |ui| {
                ui.set_min_size(ui.available_size());
                match side {
                    Side::Details => self.details(ui),
                    Side::Filters => self.filters(ui),
                    Side::Notes => self.notes_pane(ui),
                    Side::Calendars => self.calendars_pane(ui),
                    Side::Levelling => self.levelling_pane(ui),
                    Side::Pert => self.pert_pane(ui),
                    Side::Baselines => self.baselines_pane(ui),
                    Side::Costs => self.costs_pane(ui),
                    Side::Budget => self.budget_pane(ui),
                    Side::EarnedValue => self.earned_pane(ui),
                    Side::Codes => self.codes_pane(ui),
                    Side::Organisation => self.organisation_pane(ui),
                }
            });
            let edge = egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + 1.0, rect.bottom()));
            let (by, reset) = theme::dock_edge(ui, "side", edge, true);
            self.side_width = if reset { SIDE_WIDTH } else { (self.side_width - by).clamp(SIDE_RANGE.0, SIDE_RANGE.1) };
        }
        self.status_line(ui);
        if let Some(mut palette) = self.palette.take() {
            match palette::show(ui.ctx(), &mut palette, &commands) {
                palette::Outcome::Open => self.palette = Some(palette),
                palette::Outcome::Close => {}
                palette::Outcome::Run(action) => self.act(ui.ctx(), action),
            }
        }
        self.quick_note_window(ui.ctx());
        let zoom = self.zoom as f32 / 100.0;
        if (ui.ctx().zoom_factor() - zoom).abs() > 0.001 {
            ui.ctx().set_zoom_factor(zoom);
        }
        if self.autosave && self.session.modified && self.session.path.is_some() {
            self.run("project.save", json!(null));
        }
    }

    /// The way down to the selected activity: the summaries above it, itself. The project is
    /// already named in the title bar.
    fn path(&self) -> Vec<String> {
        let acts = &self.session.project.activities;
        let mut steps = Vec::new();
        let mut at = self.selected.and_then(|i| acts.get(i));
        // Counted, so a loop of parents in a broken file ends.
        while let Some(a) = at.filter(|_| steps.len() < 64) {
            steps.push(a.name.clone());
            at = a.parent.as_deref().and_then(|p| acts.iter().find(|x| x.id == p));
        }
        steps.reverse();
        steps
    }

    /// Starts presenting (full screen, the chrome away) or ends it.
    pub fn present(&mut self, ctx: &egui::Context, on: bool) {
        self.presenting = on;
        self.quick_note = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    /// Presenting: the project's name over the activities and the chart on the whole window, a
    /// quiet way out in the corner.
    fn presentation(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        let mut leave = false;
        ui.horizontal(|ui| {
            ui.set_height(40.0);
            ui.add_space(12.0);
            icons::show(ui, Icon::Mark, 22.0);
            ui.add_space(6.0);
            let name = if self.session.project.name.is_empty() { tr!("untitled") } else { self.session.project.name.clone() };
            ui.label(egui::RichText::new(name).size(19.0).color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                leave = theme::ghost(ui, &tr!("present-leave"), "Esc", true);
            });
        });
        let grid = egui::Frame::new().fill(t.grid_bg).stroke(egui::Stroke::new(1.0, t.border)).inner_margin(egui::Margin::same(1));
        let mut events = activities::Events::default();
        grid.show(ui, |ui| {
            let size = ui.available_size();
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                if self.session.schedule.is_ok() {
                    events = activities::show(ui, &self.session, &mut self.options, self.selected, &self.marked, &mut self.editing, true);
                }
            });
        });
        // Choosing still works, to point at an activity; nothing opens over the picture.
        if let Some(i) = events.clicked {
            self.selected = Some(i);
            self.marked = std::iter::once(i).collect();
        }
        if leave {
            self.present(ui.ctx(), false);
        }
    }

    /// Opens `view` as a tab, or brings its tab forward.
    pub fn open_view(&mut self, view: View) {
        if !self.open_views.contains(&view) {
            self.open_views.push(view);
        }
        self.view = view;
    }

    /// The open views as tabs over the centre: the active one on the sheet's colour and open to
    /// it below, the others on the docks'; every one but the activities closes.
    fn view_tabs(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        let mut choose = None;
        let mut close = None;
        let strip = ui.max_rect();
        ui.painter().rect_filled(strip, 0.0, t.paper);
        ui.painter().hline(strip.x_range(), strip.bottom() - 0.5, egui::Stroke::new(1.0, t.border));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for view in self.open_views.clone() {
                let (icon, name) = match view {
                    View::Activities => (Icon::Gantt, tr!("activities-view")),
                    View::Resources => (Icon::People, tr!("resources-view")),
                    View::Network => (Icon::Network, tr!("network-view")),
                };
                let on = self.view == view;
                let ink = if on { t.text } else { t.text_dim };
                let galley = ui.painter().layout_no_wrap(name.clone(), egui::FontId::proportional(12.5), ink);
                let closable = view != View::Activities;
                let width = (34.0 + galley.size().x + if closable { 30.0 } else { 14.0 }).round();
                let (rect, response) = ui.allocate_exact_size(egui::vec2(width, strip.height()), egui::Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &name));
                if on {
                    ui.painter().rect_filled(rect, 0.0, t.grid_bg);
                    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)), 0.0, t.accent);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect.shrink2(egui::vec2(0.0, 1.0)), 0.0, t.hover.gamma_multiply(0.7));
                }
                ui.painter().vline(rect.right() - 0.5, rect.y_range(), egui::Stroke::new(1.0, t.border));
                let mark = egui::Rect::from_center_size(egui::pos2(rect.left() + 19.0, rect.center().y), egui::vec2(13.0, 13.0));
                icons::paint_mono(ui.painter(), mark, icon, if on { t.accent } else { t.text_dim });
                let label_ink = if on || response.hovered() { t.text } else { t.text_dim };
                ui.painter().galley(egui::pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0), galley, label_ink);
                if response.clicked() {
                    choose = Some(view);
                }
                // The cross waits for the pointer on the other tabs.
                if closable && (on || response.contains_pointer()) {
                    let x = egui::Rect::from_center_size(egui::pos2(rect.right() - 16.0, rect.center().y), egui::vec2(18.0, 18.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(x));
                    if icon_button(&mut child, Icon::Close, &tr!("view-close", name = name.as_str())) {
                        close = Some(view);
                    }
                }
            }
        });
        if let Some(view) = choose {
            self.view = view;
        }
        if let Some(view) = close {
            self.open_views.retain(|v| *v != view);
            if self.view == view {
                self.view = self.open_views.last().copied().unwrap_or_default();
            }
        }
    }

    /// The network view in the space the activities take in theirs; its selection is theirs.
    fn network_view(&mut self, ui: &mut egui::Ui, height: f32) {
        let t = Tokens::get(ui.ctx());
        let frame = egui::Frame::new().fill(t.grid_bg).inner_margin(egui::Margin::same(1));
        let mut events = network::NetworkEvents::default();
        frame.show(ui, |ui| {
            let size = egui::vec2(ui.available_width(), height - 2.0);
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                events = network::show(ui, &self.session, &mut self.network, self.selected);
            });
        });
        if let Some(i) = events.clicked {
            self.selected = Some(i);
            self.marked = std::iter::once(i).collect();
            self.calculation = None;
        }
        if let Some(i) = events.open {
            self.selected = Some(i);
            self.side = Some(Side::Details);
            self.details_tab = DetailsTab::General;
        }
        // A relationship drawn: tied as a command, undoable; a loop or a tie already there is
        // refused in the status bar.
        if events.print {
            self.export_network();
        }
        if let Some((a, b, kind)) = events.tie {
            let ids = |i: usize| self.session.project.activities.get(i).map(|x| x.id.clone());
            if let (Some(a), Some(b)) = (ids(a), ids(b)) {
                self.run("relationship.add", serde_json::json!({"predecessor": a, "successor": b, "kind": kind}));
            }
        }
    }

    /// The project's text in `rect`. What it changed keeps the activities chosen, wherever the
    /// text has put them.
    fn code_pane(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let id_of = |s: &Session, i: usize| s.project.activities.get(i).map(|a| a.id.clone());
        let selected = self.selected.and_then(|i| id_of(&self.session, i));
        let marked: std::collections::HashSet<String> = self.marked.iter().filter_map(|i| id_of(&self.session, *i)).collect();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        let events = code::show(&mut child, &mut self.session, &mut self.code_editor, self.selected, activities::HEADER);
        if let Some(i) = events.clicked {
            self.selected = Some(i);
            self.marked = std::iter::once(i).collect();
            self.calculation = None;
            self.options.goto_row = Some(i);
        }
        if events.changed {
            let chosen = events.clicked.is_none();
            let all = self.session.project.activities.iter().enumerate();
            if chosen {
                self.selected = all.clone().find(|(_, a)| Some(&a.id) == selected.as_ref()).map(|(i, _)| i);
                self.marked = all.filter(|(_, a)| marked.contains(&a.id)).map(|(i, _)| i).collect();
            }
            self.calculation = None;
            self.status = Some(match &self.session.schedule {
                Ok(_) => Status::Info(tr!("status-changed")),
                Err(_) => Status::Warning(tr!("status-not-scheduled")),
            });
        }
        if events.undo {
            self.run("edit.undo", json!(null));
        } else if events.redo {
            self.run("edit.redo", json!(null));
        }
    }

    /// The Activities view over the selected activity's calculation.
    fn left_pane(&mut self, ui: &mut egui::Ui, height: f32) {
        let t = Tokens::get(ui.ctx());
        let calculation_height = if self.calculation_folded { CALCULATION_FOLDED } else { self.calculation_height.min(height * 0.7) };
        let table_height = (height - calculation_height).max(140.0).round();
        let grid = egui::Frame::new().fill(t.grid_bg).inner_margin(egui::Margin::same(1));
        let mut events = activities::Events::default();
        grid.show(ui, |ui| {
            let size = egui::vec2(ui.available_width(), table_height - 2.0);
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                let whole = ui.available_rect_before_wrap();
                let mut place = ui.new_child(egui::UiBuilder::new().max_rect(whole).layout(egui::Layout::top_down(egui::Align::Min)));
                if self.code {
                    let widest = (whole.width() - activities::MIN_CHART).max(MIN_CODE);
                    let width = self.code_width.clamp(MIN_CODE, widest).round();
                    let (left, right) = whole.split_left_right_at_x(whole.left() + width);
                    self.code_pane(ui, left);
                    place = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
                }
                match &self.session.schedule {
                    Ok(_) => {
                        // Beside the text, the chart alone.
                        let hidden = self.options.table_hidden;
                        self.options.table_hidden |= self.code;
                        events =
                            activities::show(&mut place, &self.session, &mut self.options, self.selected, &self.marked, &mut self.editing, false);
                        self.options.table_hidden = hidden;
                    }
                    Err(e) => {
                        place.add_space(20.0);
                        place.colored_label(t.danger, format!("  {e}"));
                    }
                }
                // After the chart, which would paint over it.
                if self.code {
                    let widest = (whole.width() - activities::MIN_CHART).max(MIN_CODE);
                    let width = self.code_width.clamp(MIN_CODE, widest).round();
                    let line = egui::Rect::from_min_size(whole.min + egui::vec2(width, 0.0), egui::vec2(1.0, whole.height()));
                    let (by, reset) = theme::dock_edge(ui, "code", line, true);
                    self.code_width = if reset { CODE_WIDTH } else { (width + by).clamp(MIN_CODE, widest) };
                }
            });
        });
        if let Some(width) = events.table_width
            && let Some(save) = &self.services.save_table_width
        {
            save(width);
        }
        if events.clicked.is_some() && events.clicked != self.selected {
            self.selected = events.clicked;
            self.calculation = None;
        }
        // A plain click chooses the one row; Ctrl adds or takes one; a drag or Shift chooses many.
        if let Some(i) = events.clicked
            && events.marked.is_none()
        {
            self.marked = std::iter::once(i).collect();
        }
        if let Some(i) = events.toggled {
            // The selected one counts among those chosen; the row clicked joins them or leaves.
            self.marked.extend(self.selected);
            if !self.marked.remove(&i) {
                self.marked.insert(i);
            }
            self.selected = if self.marked.contains(&i) { Some(i) } else { self.marked.iter().next().copied() };
            self.calculation = None;
        }
        if let Some(rows) = events.marked {
            self.marked = rows.into_iter().collect();
            if events.clicked.is_none() {
                self.selected = self.marked.iter().next().copied();
            }
            self.calculation = None;
        }
        if let Some(i) = events.open {
            self.selected = Some(i);
            self.marked = std::iter::once(i).collect();
            self.side = Some(Side::Details);
            self.details_tab = DetailsTab::General;
        }
        if let Some((day, at)) = events.add_band {
            self.quick_note = Some(QuickNote { month: false, from: day, to: day, name: String::new(), at });
        }
        if let Some((month, at)) = events.add_month {
            self.quick_note = Some(QuickNote { month: true, from: month, to: month, name: String::new(), at });
        }
        if let Some(edit) = events.bar {
            self.edit_bar(edit);
        }
        if let Some((i, action)) = events.menu {
            self.selected = Some(i);
            match action {
                activities::RowAction::AddAfter => self.add_activity(),
                activities::RowAction::Delete => self.delete_activity(),
                activities::RowAction::Comment => {
                    self.side = Some(Side::Details);
                    self.details_tab = DetailsTab::Comments;
                }
                activities::RowAction::Details => {
                    self.side = Some(Side::Details);
                    self.details_tab = DetailsTab::General;
                }
            }
        }
        if let Some((index, column, text)) = events.commit {
            self.commit(index, column, text);
        }
        let top = ui.cursor().top();
        let mut schedule = false;
        let mut export = false;
        theme::sheet(&t).show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), ui.available_height()));
            let mut fold = false;
            let folded = self.calculation_folded;
            schedule = theme::pane_header(ui, &tr!("pane-calculation"), &tr!("pane-calculation-tip"), |ui| {
                let (icon, name) = if folded { (Icon::ChevronUp, tr!("calc-unfold")) } else { (Icon::ChevronDown, tr!("calc-fold")) };
                fold = icon_button(ui, icon, &name);
                ui.add_space(6.0);
                let run = theme::ghost(ui, &tr!("schedule"), &tr!("schedule-tip"), true);
                if self.selected.is_some() {
                    export = theme::ghost(ui, &tr!("export-tex"), &tr!("export-tex-tip"), true);
                }
                run
            });
            if fold {
                self.calculation_folded = !folded;
            }
            if folded {
                self.options.focus = None;
                return;
            }
            let Some(i) = self.selected else {
                ui.label(egui::RichText::new(tr!("pane-calculation-empty")).color(t.text_dim));
                self.options.focus = None;
                return;
            };
            if self.calculation.as_ref().is_none_or(|(k, _)| *k != i) {
                let id = self.session.project.activities.get(i).map(|a| a.id.clone()).unwrap_or_default();
                let calculation = match self.session.explain(&id) {
                    Ok(e) => Calculation::of(&self.session, &e),
                    Err(e) => Calculation { lines: vec![(e.to_string(), CalcKind::Result)], dates: Vec::new() },
                };
                self.calculation = Some((i, calculation));
            }
            // The bound under the pointer: its relationship and the activity at its other end
            // light up on the chart.
            let mut pointed = None;
            if let Some((_, calculation)) = &self.calculation {
                egui::ScrollArea::vertical().id_salt("calculation").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for (k, (line, kind)) in calculation.lines.iter().enumerate() {
                        match *kind {
                            CalcKind::Heading => {
                                if k > 0 {
                                    ui.add_space(6.0);
                                }
                                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
                                fonts::strong(ui.painter(), rect.left_center(), egui::Align2::LEFT_CENTER, line, 12.5, t.text);
                            }
                            CalcKind::Result => {
                                ui.label(calc_job(ui.ctx(), line, &calculation.dates, t.text, t.text));
                            }
                            CalcKind::Bound { driving, other } => {
                                let size = egui::vec2(ui.available_width(), 18.0);
                                let row = ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.set_min_size(size);
                                    ui.add_space(10.0);
                                    let (mark, _) = ui.allocate_exact_size(egui::vec2(12.0, 16.0), egui::Sense::hover());
                                    let c = mark.center();
                                    if driving {
                                        // The bound that set the date: an arrowhead in the accent.
                                        ui.painter().add(egui::Shape::convex_polygon(
                                            vec![egui::pos2(c.x - 3.0, c.y - 4.0), egui::pos2(c.x + 3.5, c.y), egui::pos2(c.x - 3.0, c.y + 4.0)],
                                            t.accent,
                                            egui::Stroke::NONE,
                                        ));
                                    } else {
                                        ui.painter().circle_filled(c, 2.0, t.text_dim.gamma_multiply(0.7));
                                    }
                                    let (color, strong) = if driving { (t.text, t.text) } else { (t.text_dim, t.text_dim) };
                                    ui.label(calc_job(ui.ctx(), line, &calculation.dates, color, strong));
                                    if driving {
                                        ui.add_space(6.0);
                                        let tag = tr!("calc-driving");
                                        let galley = ui.painter().layout_no_wrap(tag.clone(), egui::FontId::proportional(10.5), t.accent);
                                        let (pill, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(10.0, 3.0), egui::Sense::hover());
                                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &tag));
                                        ui.painter().rect_filled(pill, theme::RADIUS, t.accent_soft);
                                        ui.painter().galley(pill.center() - galley.size() / 2.0, galley, t.accent);
                                    }
                                });
                                if row.response.contains_pointer() {
                                    if other.is_some() {
                                        ui.painter().rect_filled(
                                            row.response.rect.expand2(egui::vec2(4.0, 1.0)),
                                            theme::RADIUS,
                                            t.hover.gamma_multiply(0.6),
                                        );
                                    }
                                    pointed = other;
                                }
                            }
                        }
                    }
                });
            }
            let focus = pointed.map(|o| (i, o));
            if focus != self.options.focus {
                self.options.focus = focus;
                ui.ctx().request_repaint();
            }
        });
        // The edge over the calculation, drawn over its sheet: dragged, it takes more room or less.
        let line = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left(), top), egui::vec2(ui.max_rect().width(), 1.0));
        if self.calculation_folded {
            ui.painter().hline(line.x_range(), line.center().y, egui::Stroke::new(1.0, t.border));
        } else {
            let (by, reset) = theme::dock_edge(ui, "calculation", line, false);
            let most = (height - 140.0).max(120.0);
            self.calculation_height = if reset { CALCULATION_HEIGHT } else { (self.calculation_height - by).clamp(100.0, most) };
        }
        if schedule {
            self.run("project.schedule", json!(null));
        }
        if export {
            self.export_latex();
        }
    }

    /// The selected activity's calculation as a LaTeX document, where the person picks.
    pub fn export_latex(&mut self) {
        let Some(id) = self.selected.and_then(|i| self.session.project.activities.get(i)).map(|a| a.id.clone()) else { return };
        let suggested = format!("{}.tex", id.replace(['/', '\\'], "-"));
        if let (None, Some(download)) = (&self.services.pick_save, &self.services.download) {
            match self.session.latex(&id, &show_date) {
                Ok(tex) => download(&suggested, tex.as_bytes()),
                Err(e) => self.status = Some(Status::Error(e.to_string())),
            }
            return;
        }
        if let Some(path) = self.services.pick_save.as_ref().and_then(|pick| pick(&suggested)) {
            self.status = Some(match self.session.export_latex(&id, &path, &show_date) {
                Ok(()) => Status::Info(tr!("status-exported", name = path.display().to_string().as_str())),
                Err(e) => Status::Error(e.to_string()),
            });
        }
    }

    /// The network as an SVG drawing to print, where the person picks (in a browser, downloaded).
    pub fn export_network(&mut self) {
        let base = self.session.path.as_deref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned());
        let suggested = format!("{}-network.svg", base.unwrap_or_else(|| tr!("network-view")));
        if let (None, Some(download)) = (&self.services.pick_save, &self.services.download) {
            match self.session.network_svg(&show_date) {
                Ok(svg) => download(&suggested, svg.as_bytes()),
                Err(e) => self.status = Some(Status::Error(e.to_string())),
            }
            return;
        }
        if let Some(path) = self.services.pick_save.as_ref().and_then(|pick| pick(&suggested)) {
            self.status = Some(match self.session.export_network(&path, &show_date) {
                Ok(()) => Status::Info(tr!("status-exported", name = path.display().to_string().as_str())),
                Err(e) => Status::Error(e.to_string()),
            });
        }
    }

    /// The selected activity's facts, relationships and dates.
    fn details(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        if theme::pane_header(ui, &tr!("pane-details"), "", |ui| icon_button(ui, Icon::ChevronRight, &tr!("pane-close"))) {
            self.side = None;
        }
        let project = &self.session.project;
        let Some((i, a)) = self.selected.and_then(|i| project.activities.get(i).map(|a| (i, a))) else {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(tr!("pane-details-empty")).size(14.0).color(t.text_dim));
                ui.label(egui::RichText::new(tr!("pane-details-empty-tip")).size(12.0).color(t.text_dim));
            });
            return;
        };
        let scheduled = self.session.schedule.as_ref().ok().and_then(|s| s.activities.get(i));
        let summary = project.activities.iter().any(|c| c.parent.as_deref() == Some(a.id.as_str()));
        let kind = if summary {
            tr!("kind-summary")
        } else {
            match a.kind {
                ActivityKind::Task => tr!("kind-task"),
                ActivityKind::StartMilestone => tr!("kind-start-milestone"),
                ActivityKind::FinishMilestone => tr!("kind-finish-milestone"),
            }
        };
        let fact = |ui: &mut egui::Ui, name: String, value: String| {
            theme::row(ui, &name, |ui, _| ui.add(egui::Label::new(egui::RichText::new(value).size(12.5).color(t.text)).truncate()));
        };
        let mut pending: Option<(&str, serde_json::Value)> = None;
        let day = self.day_minutes_of(i);
        let author = self.services.user.as_ref().map(|f| f()).unwrap_or_default();
        let at = self.services.now.as_ref().map(|f| f()).unwrap_or_default();
        ui.label(egui::RichText::new(&a.name).size(14.0).color(t.text).strong());
        ui.add_space(4.0);
        // General, Status, Relationships, Notes and Comments, one at a time.
        let mut tab = self.details_tab;
        // Wrapped: the tabs are wider than the pane in some languages.
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(7.0, 3.0);
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 3.0);
            ui.spacing_mut().interact_size.y = 22.0;
            for (k, name) in [
                (DetailsTab::General, tr!("details-general")),
                (DetailsTab::Status, tr!("details-status")),
                (DetailsTab::Relationships, tr!("details-relationships")),
                (DetailsTab::Notes, tr!("details-notes")),
                (DetailsTab::Resources, tr!("details-resources")),
                (DetailsTab::Costs, tr!("details-costs")),
                (DetailsTab::Comments, tr!("details-comments")),
            ] {
                let on = tab == k;
                let ink = if on { t.accent } else { t.text_dim };
                ui.selectable_value(&mut tab, k, egui::RichText::new(name).size(12.0).color(ink));
            }
        });
        ui.add_space(6.0);
        let sep_y = ui.cursor().top();
        ui.painter().hline((ui.max_rect().left() - 14.0)..=(ui.max_rect().right() + 14.0), sep_y, egui::Stroke::new(1.0, t.border));
        ui.add_space(8.0);
        // Notes typed and not yet saved when another tab took over.
        if tab != DetailsTab::Notes {
            let key = egui::Id::unique(("notes", i)).with("text");
            if let Some((was, text)) = ui.data_mut(|d| d.remove_temp::<(String, String)>(key))
                && was == a.notes
                && text != a.notes
            {
                pending = Some(("activity.edit", json!({"id": a.id, "notes": text})));
            }
        }
        egui::ScrollArea::vertical().id_salt("details").auto_shrink(false).show(ui, |ui| {
            match tab {
                DetailsTab::General => {
                    fact(ui, tr!("detail-id"), a.id.clone());
                    fact(ui, tr!("detail-kind"), kind);
                    if !summary && !a.kind.is_milestone() {
                        fact(ui, tr!("detail-duration"), tr!("detail-days", n = days_text(a.working_minutes(day), day).as_str()));
                        // What follows when its duration, its units or their units an hour change.
                        theme::row(ui, &tr!("detail-duration-type"), |ui, label| {
                            let name = |d: mkperth_engine::core::DurationType| tr!(&format!("duration-type-{}", d.code()));
                            let mut chosen = a.duration_type;
                            let combo = egui::ComboBox::from_id_salt("duration-type")
                                .selected_text(name(chosen))
                                .width(theme::fill(ui))
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for d in mkperth_engine::core::DurationType::ALL {
                                        ui.selectable_value(&mut chosen, d, name(d)).on_hover_text(tr!(&format!("duration-type-{}-tip", d.code())));
                                    }
                                });
                            combo.response.labelled_by(label);
                            if chosen != a.duration_type {
                                pending = Some(("activity.edit", json!({"id": a.id, "duration_type": chosen.code()})));
                            }
                        });
                        // Its resources each on their own calendar, finishing with the last.
                        ui.horizontal(|ui| {
                            theme::under_fields(ui);
                            let mut on = a.resource_dependent;
                            if ui.checkbox(&mut on, tr!("detail-resource-dependent")).on_hover_text(tr!("detail-resource-dependent-tip")).clicked() {
                                pending = Some(("activity.edit", json!({"id": a.id, "resource_dependent": on})));
                            }
                        });
                        // Which of two activities keeps a resource both want when levelling.
                        theme::row(ui, &tr!("detail-levelling-priority"), |ui, label| {
                            let name = |l: mkperth_engine::core::LevellingPriority| tr!(&format!("levelling-priority-{}", l.code()));
                            let mut chosen = a.levelling_priority;
                            let combo = egui::ComboBox::from_id_salt("levelling-priority")
                                .selected_text(name(chosen))
                                .width(theme::fill(ui))
                                .truncate()
                                .show_ui(ui, |ui| {
                                    for l in mkperth_engine::core::LevellingPriority::ALL {
                                        ui.selectable_value(&mut chosen, l, name(l));
                                    }
                                });
                            combo.response.labelled_by(label).on_hover_text(tr!("detail-levelling-priority-tip"));
                            if chosen != a.levelling_priority {
                                pending = Some(("activity.edit", json!({"id": a.id, "levelling_priority": chosen.code()})));
                            }
                        });
                        // PERT's three estimates, for the analysis only.
                        if let Some(v) = pert_ui::pert_fields(ui, a) {
                            pending = Some(("activity.edit", json!({"id": a.id, "pert": v})));
                        }
                    }
                    // The calendar it works on: the project's, or another.
                    theme::row(ui, &tr!("detail-calendar"), |ui, label| {
                        let current = a.calendar.clone().filter(|c| *c != project.calendar.name);
                        let shown = |n: Option<&String>| n.cloned().unwrap_or_else(|| tr!("calendar-project", name = project.calendar.name.as_str()));
                        let mut chosen = current.clone();
                        let combo = egui::ComboBox::from_id_salt("activity-calendar")
                            .selected_text(shown(current.as_ref()))
                            .width(theme::fill(ui))
                            .truncate()
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut chosen, None, shown(None));
                                for c in &project.calendars {
                                    ui.selectable_value(&mut chosen, Some(c.name.clone()), c.name.as_str());
                                }
                            });
                        combo.response.labelled_by(label).on_hover_text(tr!("detail-calendar-tip"));
                        if chosen != current {
                            pending = Some(("activity.edit", json!({"id": a.id, "calendar": chosen.unwrap_or_default()})));
                        }
                    });
                    if let Some(parent) = a.parent.as_deref() {
                        fact(ui, tr!("detail-wbs"), parent.to_string());
                    }
                    for (name, c) in [(tr!("detail-constraint"), a.constraint), (tr!("detail-secondary-constraint"), a.secondary_constraint)] {
                        if let Some(c) = c {
                            fact(ui, name, constraint_name(c, &show_date));
                        }
                    }
                    // Its codes' and fields' values.
                    if let Some(v) = codes_ui::classify_fields(ui, &project.classification, &project.organisation.obs, a, &project.currency) {
                        pending = Some(("activity.classify", v));
                    }
                }
                DetailsTab::Status => {
                    // Progress: where it stands, its actual dates and the work left.
                    if !summary {
                        if let Some(s) = scheduled {
                            let status = match s.status {
                                mkperth_engine::sched::Status::NotStarted => tr!("status-not-started"),
                                mkperth_engine::sched::Status::InProgress => tr!("status-in-progress"),
                                mkperth_engine::sched::Status::Completed => tr!("status-completed"),
                            };
                            fact(ui, tr!("detail-status"), status);
                        }
                        // How much is done, as judged: earned value's physical percent complete.
                        if let Some(v) = earned_ui::percent_field(ui, &a.id, a.percent_complete)
                            && let Some(m) = v.as_object()
                        {
                            let mut params = m.clone();
                            params.insert("id".into(), json!(a.id));
                            pending = Some(("activity.edit", serde_json::Value::Object(params)));
                        }
                        let mut fields = vec![
                            (tr!("detail-actual-start"), "actual_start", a.actual_start),
                            (tr!("detail-actual-finish"), "actual_finish", a.actual_finish),
                        ];
                        if !a.kind.is_milestone() && a.actual_finish.is_none() {
                            fields.push((tr!("detail-expected-finish"), "expected_finish", a.expected_finish));
                        }
                        for (name, key, value) in fields {
                            theme::row(ui, &name, |ui, label| {
                                if let Some(d) = date_field(ui, ui.scope_id().with((key, i)), label, value, 100.0) {
                                    pending = Some(("activity.edit", json!({"id": a.id, key: d.map(|d| d.to_string())})));
                                }
                            });
                        }
                        if a.actual_start.is_some() && a.actual_finish.is_none() {
                            let left = scheduled.map_or(0, |s| s.remaining_minutes);
                            theme::row(ui, &tr!("detail-remaining"), |ui, _| {
                                let mut days = left as f64 / day.max(1) as f64;
                                let response = ui.add(
                                    egui::DragValue::new(&mut days)
                                        .range(0.0..=99_999.0)
                                        .speed(0.1)
                                        .max_decimals(2)
                                        .custom_formatter(|n, _| {
                                            mkperth_engine::i18n::decimal(format!("{n:.2}").trim_end_matches('0').trim_end_matches('.'))
                                        })
                                        .custom_parser(|text| text.trim().replace(',', ".").parse().ok()),
                                );
                                if response.changed() && !response.dragged() || response.drag_stopped() {
                                    let minutes = (days * day as f64).round() as i64;
                                    if minutes != left {
                                        pending = Some(("activity.edit", json!({"id": a.id, "remaining_minutes": minutes})));
                                    }
                                }
                            });
                        }
                    }
                    if let Some(s) = scheduled {
                        ui.add_space(6.0);
                        fact(ui, tr!("col-early-start"), show_date(s.early_start));
                        fact(ui, tr!("col-early-finish"), show_date(s.early_finish));
                        fact(ui, tr!("col-late-start"), show_date(s.late_start));
                        fact(ui, tr!("col-late-finish"), show_date(s.late_finish));
                        fact(ui, tr!("col-total-float"), days_text(s.total_float_minutes, day));
                        fact(ui, tr!("col-free-float"), days_text(s.free_float_minutes, day));
                        if s.critical || s.longest_path {
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                                let badge = |ui: &mut egui::Ui, text: String, ink: egui::Color32, bg: egui::Color32| {
                                    let galley = ui.painter().layout_no_wrap(text.clone(), egui::FontId::proportional(11.5), ink);
                                    let (pill, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(12.0, 6.0), egui::Sense::hover());
                                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
                                    ui.painter().rect_filled(pill, theme::RADIUS, bg);
                                    ui.painter().galley(pill.center() - galley.size() / 2.0, galley, ink);
                                };
                                if s.critical {
                                    badge(ui, tr!("detail-critical"), t.red, t.red.gamma_multiply(if t.dark { 0.18 } else { 0.13 }));
                                }
                                if s.longest_path {
                                    badge(ui, tr!("detail-longest-path"), t.text, t.hover);
                                }
                            });
                        }
                    }
                }
                DetailsTab::Relationships => {
                    // The lag as it counts: working days, elapsed hours, or a share of the predecessor.
                    let lag = |r: &mkperth_engine::core::Relationship| match r.lag_kind {
                        mkperth_engine::core::LagKind::Percent(p) => format!(" {:+}%", p as f64 / 100.0),
                        mkperth_engine::core::LagKind::Elapsed => {
                            let m = r.lag_minutes.unwrap_or(r.lag * 1440);
                            format!(" {:+}h {}", m / 60, tr!("lag-elapsed"))
                        }
                        mkperth_engine::core::LagKind::Working if r.lag == 0 && r.lag_minutes.is_none() => String::new(),
                        mkperth_engine::core::LagKind::Working => match r.lag_minutes {
                            Some(m) => format!(" {:+}min", m),
                            None => format!(" {:+}", r.lag),
                        },
                    };
                    let mut remove = None;
                    for (title, predecessors) in [(tr!("detail-predecessors"), true), (tr!("detail-successors"), false)] {
                        theme::section(ui, &title);
                        let list: Vec<&mkperth_engine::core::Relationship> =
                            project.relationships.iter().filter(|r| if predecessors { r.successor == a.id } else { r.predecessor == a.id }).collect();
                        if list.is_empty() {
                            theme::hint(ui, &tr!("detail-none"));
                        }
                        for r in list {
                            let other = if predecessors { &r.predecessor } else { &r.successor };
                            if theme::list_item(ui, None, other, &format!("{}{}", r.kind.code(), lag(r)), &tr!("relationship-remove")) {
                                remove = Some((r.predecessor.clone(), r.successor.clone()));
                            }
                        }
                    }
                    // A new predecessor: its ID, the kind and the lag.
                    let add_label = theme::section(ui, &tr!("relationship-add-title"));
                    let mut add = false;
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.link.0).hint_text(tr!("relationship-id-hint")).desired_width(86.0))
                            .labelled_by(add_label);
                        egui::ComboBox::from_id_salt("link-kind")
                            .selected_text(self.link.1.code())
                            .width(48.0)
                            .show_ui(ui, |ui| {
                                for k in [
                                    RelationshipType::FinishToStart,
                                    RelationshipType::StartToStart,
                                    RelationshipType::FinishToFinish,
                                    RelationshipType::StartToFinish,
                                ] {
                                    ui.selectable_value(&mut self.link.1, k, k.code());
                                }
                            })
                            .response
                            .labelled_by(add_label);
                        ui.add(egui::DragValue::new(&mut self.link.2).range(-999..=999))
                            .labelled_by(add_label)
                            .on_hover_text(tr!("relationship-lag-tip"));
                        add = ui.button(tr!("relationship-add")).clicked();
                    });
                    if add && !self.link.0.trim().is_empty() {
                        let params = json!({"predecessor": self.link.0.trim(), "successor": a.id, "kind": self.link.1.code(), "lag": self.link.2});
                        pending = Some(("relationship.add", params));
                    }
                    if let Some((p, s)) = remove {
                        pending = Some(("relationship.delete", json!({"predecessor": p, "successor": s})));
                    }
                    // Ties to other projects' activities.
                    let pick = self.services.pick_open.as_deref();
                    if let Some(p) = external_ui::section(ui, &self.session, a, &mut self.external_form, pick) {
                        pending = Some(p);
                    }
                }
                DetailsTab::Costs => {
                    if let Ok(s) = &self.session.schedule
                        && let Some(p) = costs_ui::costs_tab(ui, &t, project, s, i, &mut self.expense_form)
                    {
                        pending = Some(p);
                    }
                }
                DetailsTab::Resources => {
                    let asked = resources_view::activity_assignments(ui, &t, project, &a.id, &mut self.resource_form);
                    if let Some(p) = asked.into_iter().next() {
                        pending = Some(p);
                    }
                }
                DetailsTab::Comments => {
                    if let Some(p) = comments_ui::comments_tab(ui, &t, project, &a.id, &mut self.comment_form, &author, &at) {
                        pending = Some(p);
                    }
                }
                DetailsTab::Notes => {
                    // Kept as typed, saved when the box is left or the tab changes.
                    let id = egui::Id::unique(("notes", i));
                    let key = id.with("text");
                    let mut text =
                        ui.data_mut(|d| d.get_temp::<(String, String)>(key)).filter(|(was, _)| *was == a.notes).map_or(a.notes.clone(), |(_, t)| t);
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .id(id)
                            .desired_width(f32::INFINITY)
                            .desired_rows(12)
                            .hint_text(tr!("details-notes-hint")),
                    );
                    if response.lost_focus() {
                        if text != a.notes {
                            pending = Some(("activity.edit", json!({"id": a.id, "notes": text})));
                        }
                        ui.data_mut(|d| d.remove::<(String, String)>(key));
                    } else {
                        ui.data_mut(|d| d.insert_temp(key, (a.notes.clone(), text)));
                    }
                }
            }
        });
        self.details_tab = tab;
        if let Some((command, params)) = pending {
            let added = command == "relationship.add";
            self.run(command, params);
            let done = matches!(self.status, Some(Status::Info(_)));
            if added && done {
                self.link = (String::new(), RelationshipType::FinishToStart, 0);
            }
            // A comment sent clears its box; a reply closes its own.
            match command {
                "comment.add" if done => self.comment_form.text.clear(),
                "comment.reply" if done => {
                    self.comment_form.reply_to = None;
                    self.comment_form.reply.clear();
                }
                _ => {}
            }
        }
    }

    /// The status bar's switches for the panes at the right: a click opens one, a click on the
    /// open one shuts it. A filter that is on shows as a dot by its icon. Laid out from the right.
    fn side_switches(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        let count = usize::from(self.options.critical_only) + usize::from(!self.options.search.trim().is_empty());
        for (side, icon, name, badge) in [
            (Side::Levelling, Icon::Level, tr!("pane-levelling"), 0),
            (Side::Calendars, Icon::Calendar, tr!("pane-calendars"), 0),
            (Side::Notes, Icon::Pin, tr!("pane-notes"), 0),
            (Side::Filters, Icon::Filter, tr!("filters"), count),
            (Side::Details, Icon::Info, tr!("pane-details"), 0),
        ] {
            let on = self.side == Some(side);
            let tip = if badge > 0 { format!("{name} ({badge})") } else { name.clone() };
            let response = chrome::tool_response(ui, icon, &name, &tip, true, on);
            if badge > 0 {
                ui.painter().circle_filled(response.rect.right_top() + egui::vec2(-4.0, 5.0), 2.5, t.accent);
            }
            if response.clicked() {
                self.side = if on { None } else { Some(side) };
            }
        }
    }

    /// The Filters pane: find by ID or name, critical only, late bars.
    fn filters(&mut self, ui: &mut egui::Ui) {
        if theme::pane_header(ui, &tr!("filters"), "", |ui| icon_button(ui, Icon::ChevronRight, &tr!("pane-close"))) {
            self.side = None;
        }
        let count = usize::from(self.options.critical_only) + usize::from(!self.options.search.trim().is_empty());
        let options = &mut self.options;
        egui::ScrollArea::vertical().id_salt("filters-pane").auto_shrink(false).show(ui, |ui| {
            theme::section(ui, &tr!("filter-search"));
            ui.add(egui::TextEdit::singleline(&mut options.search).hint_text(tr!("filter-search-hint")).desired_width(theme::fill(ui)));
            theme::section(ui, &tr!("group-show"));
            ui.checkbox(&mut options.critical_only, tr!("critical-only"));
            ui.checkbox(&mut options.late_bars, tr!("late-bars"));
            ui.checkbox(&mut options.links, tr!("links"));
            if count > 0 {
                ui.add_space(4.0);
                if ui.button(tr!("filters-clear")).clicked() {
                    options.critical_only = false;
                    options.search.clear();
                }
            }
            // Grouping and the code filter, by the project's codes and fields.
            let c = &self.session.project.classification;
            let customs: Vec<activities::Custom> = c
                .codes
                .iter()
                .map(|x| activities::Custom::Code(x.name.clone()))
                .chain(c.fields.iter().map(|f| activities::Custom::Field(f.name.clone())))
                .collect();
            if !customs.is_empty() {
                let group = theme::section(ui, &tr!("filter-group"));
                let shown = options.group_by.as_ref().map_or_else(|| tr!("filter-group-wbs"), |g| g.name().to_string());
                egui::ComboBox::from_id_salt("group-by")
                    .selected_text(shown)
                    .width(theme::fill(ui))
                    .truncate()
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut options.group_by, None, tr!("filter-group-wbs"));
                        for x in &customs {
                            ui.selectable_value(&mut options.group_by, Some(x.clone()), x.name());
                        }
                    })
                    .response
                    .labelled_by(group);
            }
            if !c.codes.is_empty() {
                theme::section(ui, &tr!("filter-code"));
                theme::row(ui, &tr!("filter-code-which"), |ui, label| {
                    let shown = options.code_filter.as_ref().map_or_else(|| tr!("filter-code-any"), |(code, value)| format!("{code}: {value}"));
                    egui::ComboBox::from_id_salt("code-filter")
                        .selected_text(shown)
                        .width(theme::fill(ui))
                        .truncate()
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut options.code_filter, None, tr!("filter-code-any"));
                            for code in &c.codes {
                                for v in &code.values {
                                    let text = if v.description.is_empty() {
                                        format!("{}: {}", code.name, v.code)
                                    } else {
                                        format!("{}: {} — {}", code.name, v.code, v.description)
                                    };
                                    ui.selectable_value(&mut options.code_filter, Some((code.name.clone(), v.code.clone())), text);
                                }
                            }
                        })
                        .response
                        .labelled_by(label);
                });
            }
            // The table's columns, two to a row: the ID and the name stay.
            theme::section(ui, &tr!("filter-columns"));
            let half = (ui.available_width() / 2.0).floor();
            egui::Grid::new("filter-columns").striped(false).num_columns(2).min_col_width(half - 8.0).spacing(egui::vec2(8.0, 4.0)).show(ui, |ui| {
                for (n, (k, (id, _))) in activities::COLUMNS.iter().enumerate().skip(2).enumerate() {
                    if let Some(hidden) = options.hidden.get_mut(k) {
                        let mut shown = !*hidden;
                        if ui.checkbox(&mut shown, tr!(id)).changed() {
                            *hidden = !shown;
                        }
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            // The project's codes and fields as columns too.
            if !customs.is_empty() {
                ui.add_space(4.0);
                egui::Grid::new("filter-custom-columns").striped(false).num_columns(2).min_col_width(half - 8.0).spacing(egui::vec2(8.0, 4.0)).show(
                    ui,
                    |ui| {
                        for (n, x) in customs.iter().enumerate() {
                            let mut shown = options.custom_columns.contains(x);
                            if ui.checkbox(&mut shown, x.name()).changed() {
                                if shown {
                                    options.custom_columns.push(x.clone());
                                } else {
                                    options.custom_columns.retain(|y| y != x);
                                }
                            }
                            if n % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    },
                );
            }
        });
    }

    /// The chart's notes: each kind listed with a button to delete it, and a form for a new one.
    fn notes_pane(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        if theme::pane_header(ui, &tr!("pane-notes"), &tr!("pane-notes-tip"), |ui| icon_button(ui, Icon::ChevronRight, &tr!("pane-close"))) {
            self.side = None;
        }
        let p = &self.session.project;
        let mut pending: Option<(&str, serde_json::Value)> = None;
        let hex = |h: &str, fallback: egui::Color32| activities::note_color(h, fallback);
        egui::ScrollArea::vertical().id_salt("notes-pane").auto_shrink(false).show(ui, |ui| {
            theme::section(ui, &tr!("notes-bands"));
            if p.bands.is_empty() {
                theme::hint(ui, &tr!("detail-none"));
            }
            for (k, b) in p.bands.iter().enumerate() {
                let when = format!("{} – {}", show_date(b.from), show_date(b.to));
                if theme::list_item(ui, Some(hex(&b.color, t.blue)), &b.name, &when, &tr!("notes-delete")) {
                    pending = Some(("band.delete", json!({"index": k})));
                }
            }
            theme::section(ui, &tr!("notes-markers"));
            if p.markers.is_empty() {
                theme::hint(ui, &tr!("detail-none"));
            }
            for (k, m) in p.markers.iter().enumerate() {
                if theme::list_item(ui, Some(hex(&m.color, t.orange)), &m.name, &show_date(m.date), &tr!("notes-delete")) {
                    pending = Some(("marker.delete", json!({"index": k})));
                }
            }
            theme::section(ui, &tr!("notes-months"));
            if p.month_marks.is_empty() {
                theme::hint(ui, &tr!("detail-none"));
            }
            for (k, m) in p.month_marks.iter().enumerate() {
                let (y, month, _) = m.month.ymd();
                let when = format!("{} {y}", tr!(&format!("month-{month}")));
                if theme::list_item(ui, Some(hex(&m.color, t.red)), &when, &m.name, &tr!("notes-delete")) {
                    pending = Some(("month-mark.delete", json!({"index": k})));
                }
            }
            // A new note: its kind, then a form whose fields line up after their labels.
            ui.add_space(8.0);
            ui.separator();
            theme::section(ui, &tr!("notes-new"));
            let f = &mut self.note_form;
            ui.horizontal(|ui| {
                for (k, name) in [(0u8, tr!("notes-band")), (1, tr!("notes-marker")), (2, tr!("notes-month"))] {
                    ui.selectable_value(&mut f.kind, k, name);
                }
            });
            ui.add_space(4.0);
            theme::row(ui, &tr!("notes-name"), |ui, label| {
                ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(theme::fill(ui))).labelled_by(label);
            });
            let first = match f.kind {
                0 => tr!("notes-from"),
                1 => tr!("notes-date"),
                _ => tr!("notes-month-of"),
            };
            theme::row(ui, &first, |ui, label| {
                if let Some(d) = date_field(ui, egui::Id::unique("note-from"), label, f.from, 110.0) {
                    f.from = d;
                }
            });
            if f.kind == 0 {
                theme::row(ui, &tr!("notes-to"), |ui, label| {
                    if let Some(d) = date_field(ui, egui::Id::unique("note-to"), label, f.to, 110.0) {
                        f.to = d;
                    }
                });
            }
            theme::row(ui, &tr!("notes-color"), |ui, _| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let fallback = [t.blue, t.orange, t.red].get(usize::from(f.kind)).copied().unwrap_or(t.blue);
                for code in std::iter::once("").chain(NOTE_COLORS) {
                    let color = hex(code, fallback);
                    let (r, response) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                    ui.painter().rect_filled(r.shrink(2.0), 0.0, color);
                    if f.color == code {
                        ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(1.5, t.text), egui::StrokeKind::Inside);
                    }
                    let tip = if code.is_empty() { tr!("notes-color-default") } else { code.to_string() };
                    if response.on_hover_text(tip).clicked() {
                        f.color = code.to_string();
                    }
                }
            });
            ui.add_space(6.0);
            // The button under the fields, where they start.
            ui.horizontal(|ui| {
                ui.add_space(theme::LABEL_WIDTH + ui.spacing().item_spacing.x);
                if ui.button(tr!("notes-add")).clicked() {
                    let day = |d: Option<Date>| d.map(|d| d.to_string());
                    pending = Some(match f.kind {
                        0 => ("band.add", json!({"name": f.name, "from": day(f.from), "to": day(f.to.or(f.from)), "color": f.color})),
                        1 => ("marker.add", json!({"name": f.name, "date": day(f.from), "color": f.color})),
                        _ => ("month-mark.add", json!({"month": day(f.from), "name": f.name, "color": f.color})),
                    });
                }
            });
        });
        if let Some((command, params)) = pending {
            let adding = command.ends_with(".add");
            self.run(command, params);
            if adding && matches!(self.status, Some(Status::Info(_))) {
                self.note_form = NoteForm { kind: self.note_form.kind, ..NoteForm::default() };
            }
        }
    }

    fn status_line(&mut self, ui: &mut egui::Ui) {
        let t = Tokens::get(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), STATUS_HEIGHT), egui::Sense::hover());
        ui.painter().hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, t.border));
        let mut row = ui
            .new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(8.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ready = tr!("status-ready");
        let (text, color) = match &self.status {
            Some(Status::Info(s)) => (s.as_str(), t.text_dim),
            Some(Status::Warning(s)) => (s.as_str(), t.warn),
            Some(Status::Error(s)) => (s.as_str(), t.danger),
            None => (ready.as_str(), t.text_dim),
        };
        let mut facts = Vec::new();
        match &self.session.schedule {
            Ok(s) => {
                facts.push(tr!("fact-activities", n = s.activities.len()));
                if self.marked.len() > 1 {
                    facts.push(tr!("fact-chosen", n = self.marked.len()));
                }
                facts.push(tr!("fact-finish", date = show_date(s.finish).as_str()));
                facts.push(tr!("fact-critical", n = s.activities.iter().filter(|a| a.critical).count()));
                if !s.ignored.is_empty() {
                    facts.push(tr!("status-ignored", n = s.ignored.len()));
                }
            }
            Err(_) => facts.push(tr!("status-not-scheduled")),
        }
        let text = text.to_string();
        let mut zoom = self.zoom;
        row.spacing_mut().item_spacing.x = 2.0;
        // The docks' switches and the views, on the left.
        if chrome::tool_response(&mut row, Icon::Outline, &tr!("pane-outline"), &tr!("pane-outline-tip"), true, self.outline).clicked() {
            self.outline = !self.outline;
        }
        let shown = !self.options.table_hidden && !self.code;
        let tip = if shown { tr!("activity-table-hide-tip") } else { tr!("activity-table-show-tip") };
        if chrome::tool_response(&mut row, Icon::Table, &tr!("activity-table"), &tip, true, shown).clicked() {
            self.options.table_hidden = shown;
            self.code = false;
        }
        if chrome::tool_response(&mut row, Icon::Code, &tr!("code-view"), &tr!("code-view-tip"), true, self.code).clicked() {
            self.code = !self.code;
        }
        let bar_sep = |ui: &mut egui::Ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(11.0, 12.0), egui::Sense::hover());
            ui.painter().vline(r.center().x.round() + 0.5, r.y_range(), egui::Stroke::new(1.0, t.border));
        };
        bar_sep(&mut row);
        for (icon, name, tip, view) in [
            (Icon::Gantt, tr!("activities-view"), tr!("activities-view-tip"), View::Activities),
            (Icon::People, tr!("resources-view"), tr!("resources-view-tip"), View::Resources),
            (Icon::Network, tr!("network-view"), tr!("network-view-tip"), View::Network),
        ] {
            if chrome::tool_response(&mut row, icon, &name, &tip, true, self.view == view).clicked() {
                self.open_view(view);
            }
        }
        bar_sep(&mut row);
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            self.side_switches(ui);
            bar_sep(ui);
            // The zoom's figure opens the usual ones; a double click puts it back to 100%.
            let percent = quiet_text(ui, &format!("{zoom}%"), t.text_dim);
            percent.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, tr!("zoom-named", n = zoom)));
            if percent.double_clicked() {
                zoom = 100;
            }
            let percent = percent.on_hover_text(tr!("zoom-reset"));
            egui::Popup::menu(&percent).show(|ui| {
                for z in chrome::ZOOMS {
                    if ui.radio(zoom == z, format!("{z}%")).clicked() {
                        zoom = z;
                    }
                }
            });
            let on = self.autosave;
            let autosave = quiet_text(ui, &tr!("autosave"), if on { t.accent } else { t.text_dim });
            autosave.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, tr!("autosave")));
            if autosave.on_hover_text(if on { tr!("autosave-on-tip") } else { tr!("autosave-off-tip") }).clicked() {
                self.toggle_autosave();
            }
            bar_sep(ui);
            ui.label(egui::RichText::new(facts.join("   ·   ")).color(t.text_dim).size(12.0));
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).color(color).size(12.0)).truncate());
            });
        });
        self.zoom = zoom;
    }
}

/// Words in the status bar that can be clicked: a tint under the pointer, nothing otherwise.
fn quiet_text(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(12.0), color);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(galley.size().x + 12.0, 20.0), egui::Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS, t.hover);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    response
}

/// What a line of the calculation is, for how the panel sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalcKind {
    /// A pass's title: forward, backward.
    Heading,
    /// A bound under its pass; `driving` when it is the one that set the date, `other` the
    /// activity at the relationship's other end.
    Bound { driving: bool, other: Option<usize> },
    /// A result: the date the pass reached, the calendar's placing, the floats.
    Result,
}

/// The selected activity's calculation as the panel shows it: its lines, and the dates in them
/// to set in bold.
#[derive(Debug, Clone, Default)]
struct Calculation {
    lines: Vec<(String, CalcKind)>,
    dates: Vec<String>,
}

impl Calculation {
    /// Reads the explanation's lines into passes, bounds and results.
    fn of(session: &Session, e: &mkperth_engine::sched::Explanation) -> Calculation {
        use mkperth_engine::sched::{Moment, Source};
        let (forward, backward) = (tr!("ex-forward"), tr!("ex-backward"));
        let index_of = |id: &str| session.project.activities.iter().position(|a| a.id == id);
        let mut pass: Option<(&[mkperth_engine::sched::Bound], Moment)> = None;
        let mut k = 0;
        let mut lines = Vec::new();
        for line in e.lines(&show_date) {
            let kind = if line == forward {
                pass = Some((&e.early, e.earliest));
                k = 0;
                CalcKind::Heading
            } else if line == backward {
                pass = Some((&e.late, e.latest));
                k = 0;
                CalcKind::Heading
            } else if let Some(bound) = line.strip_prefix("  ") {
                let b = pass.and_then(|(bounds, won)| bounds.get(k).map(|b| (b, won)));
                k += 1;
                let driving = b.is_some_and(|(b, won)| b.overrides || b.moment == won);
                let other = b.and_then(|(b, _)| match &b.source {
                    Source::Relationship { other, .. } => index_of(other),
                    _ => None,
                });
                lines.push((bound.to_string(), CalcKind::Bound { driving, other }));
                continue;
            } else {
                CalcKind::Result
            };
            lines.push((line, kind));
        }
        // Every date the calculation names, longest first so none is found inside another.
        let s = &e.scheduled;
        let mut dates: Vec<String> = [s.early_start, s.early_finish, s.late_start, s.late_finish]
            .into_iter()
            .chain(e.early.iter().chain(&e.late).flat_map(|b| std::iter::once(b.moment.date).chain(b.via.map(|v| v.date))))
            .chain([e.earliest.date, e.latest.date, e.early_start.date, e.early_finish.date, e.late_start.date, e.late_finish.date])
            .chain(e.expected)
            .map(show_date)
            .collect();
        dates.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        dates.dedup();
        Calculation { lines, dates }
    }
}

/// A line of the calculation laid out: in `color`, its dates in bold (or in the text's colour
/// without a bold face).
fn calc_job(ctx: &egui::Context, text: &str, dates: &[String], color: egui::Color32, strong: egui::Color32) -> egui::text::LayoutJob {
    let size = 12.5;
    let plain = egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() };
    let bold = egui::TextFormat { font_id: fonts::bold(ctx, size).unwrap_or(egui::FontId::proportional(size)), color: strong, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let mut rest = text;
    while !rest.is_empty() {
        // The next date in what is left, the longest where two start together.
        let next = dates
            .iter()
            .filter(|d| !d.is_empty())
            .filter_map(|d| rest.find(d.as_str()).map(|at| (at, d.len())))
            .min_by_key(|(at, len)| (*at, usize::MAX - len));
        match next {
            Some((at, len)) => {
                let (before, after) = rest.split_at(at);
                let (date, after) = after.split_at(len);
                job.append(before, 0.0, plain.clone());
                job.append(date, 0.0, bold.clone());
                rest = after;
            }
            None => {
                job.append(rest, 0.0, plain.clone());
                rest = "";
            }
        }
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// A small icon button, for the status bar and the panes' headers.
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: Icon, name: &str) -> bool {
    let t = Tokens::get(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if response.hovered() {
        ui.painter().rect_filled(rect, theme::RADIUS, t.hover);
    }
    let ink = if response.hovered() { t.text } else { t.text_dim };
    icons::paint_mono(ui.painter(), rect.shrink(4.0), icon, ink);
    response.on_hover_text(name).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_follow_the_wbs_depth_first() {
        let s = Session::default();
        let r = activities::rows(&s);
        assert_eq!(r.len(), s.project.activities.len());
        let id = |k: usize| s.project.activities[r[k].0].id.as_str();
        assert_eq!((id(0), r[0].1), ("W1", 0));
        assert_eq!((id(1), r[1].1), ("M0", 1), "children under their summary");
    }

    /// The sample classified: a Contractor code (ARC, and ARC.INT under it; CIV) and a Risk
    /// indicator. Grouped by the code, a band for each value in the code's order and one for
    /// none last; filtered by ARC, its own and ARC.INT's; sorted by Risk, red first and none
    /// last, among each summary's children; by the total float downwards.
    #[test]
    fn grouped_filtered_and_sorted_by_codes_and_fields() {
        use activities::{BAND, Custom, SortBy, layout};
        let mut s = Session::default();
        for (c, p) in [
            ("code.add", json!({"name": "Contractor"})),
            ("code-value.add", json!({"code": "Contractor", "value": "ARC"})),
            ("code-value.add", json!({"code": "Contractor", "value": "ARC.INT", "parent": "ARC"})),
            ("code-value.add", json!({"code": "Contractor", "value": "CIV"})),
            ("field.add", json!({"name": "Risk", "kind": "indicator"})),
            ("activity.classify", json!({"activities": ["A10", "A20"], "codes": {"Contractor": "ARC"}, "fields": {"Risk": "green"}})),
            ("activity.classify", json!({"id": "A30", "codes": {"Contractor": "ARC.INT"}, "fields": {"Risk": "red"}})),
            ("activity.classify", json!({"activities": ["B10", "B20"], "codes": {"Contractor": "CIV"}, "fields": {"Risk": "yellow"}})),
        ] {
            s.run(c, &p).unwrap();
        }
        let id = |i: usize| if i >= BAND { format!("#{}", i - BAND) } else { s.project.activities[i].id.clone() };
        let ids = |rows: Vec<(usize, usize)>| rows.into_iter().map(|(i, _)| id(i)).collect::<Vec<_>>();

        let grouped = Options { group_by: Some(Custom::Code("Contractor".into())), ..Options::default() };
        let (rows, titles) = layout(&s, &grouped);
        let leaves = s.project.activities.iter().filter(|a| !s.project.activities.iter().any(|b| b.parent.as_deref() == Some(a.id.as_str()))).count();
        assert_eq!(rows.len(), leaves + 4, "every activity with none under it, and four bands");
        assert_eq!(ids(rows.clone()).iter().take(8).cloned().collect::<Vec<_>>(), ["#0", "A10", "A20", "#1", "A30", "#2", "B10", "B20"]);
        assert_eq!(titles.len(), 4);
        assert_eq!(titles[0], "Contractor: ARC (2)");
        assert!(titles[3].ends_with("(10)"), "the ten left: {titles:?}");

        let filtered = Options { code_filter: Some(("Contractor".into(), "ARC".into())), ..Options::default() };
        assert_eq!(ids(layout(&s, &filtered).0), ["W1", "A10", "A20", "A30"], "ARC.INT is under ARC; the summary above them stays");

        let by_risk = Options { sort: Some((SortBy::Custom(Custom::Field("Risk".into())), false)), ..Options::default() };
        let rows = ids(layout(&s, &by_risk).0);
        let design: Vec<&str> = rows.iter().skip(1).take(5).map(String::as_str).collect();
        assert_eq!(design, ["A30", "A10", "A20", "M0", "A40"], "red, green, green, then none in the WBS's order");

        let by_float = Options { sort: Some((SortBy::Column(7), true)), ..Options::default() };
        let rows = ids(layout(&s, &by_float).0);
        let structure = rows.iter().position(|r| r == "W2").unwrap();
        assert_eq!(rows[structure + 1], "B10", "the most float first: B10's 19 days");
    }

    #[test]
    fn filters_keep_the_summaries_above_a_match() {
        let s = Session::default();
        let critical = activities::visible(&s, &Options { critical_only: true, ..Options::default() });
        assert!(critical.iter().all(|&(i, _)| {
            let summary = s.project.activities.iter().any(|c| c.parent.as_deref() == Some(s.project.activities[i].id.as_str()));
            summary || s.schedule.as_ref().unwrap().activities[i].critical
        }));
        let search = activities::visible(&s, &Options { search: "plaster".into(), ..Options::default() });
        let ids: Vec<&str> = search.iter().map(|&(i, _)| s.project.activities[i].id.as_str()).collect();
        assert_eq!(ids, ["W3", "C40"]);
    }

    #[test]
    fn time_scale_steps() {
        let mut app = PerthApp::default();
        assert_eq!(app.options.scale, None, "fitted at first");
        app.time_scale(1);
        assert_eq!(app.options.scale, Some(6.0));
        app.time_scale(1);
        assert_eq!(app.options.scale, Some(9.0));
        for _ in 0..30 {
            app.time_scale(1);
        }
        assert_eq!(app.options.scale, Some(activities::MAX_SCALE));
        for _ in 0..60 {
            app.time_scale(-1);
        }
        assert_eq!(app.options.scale, Some(activities::MIN_SCALE));
        app.time_scale(0);
        assert_eq!(app.options.scale, None);
    }

    #[test]
    fn dates_in_each_language() {
        let d = Date::from_ymd(2026, 11, 2).unwrap();
        assert_eq!(show_date(d), "02-Nov-26");
        i18n::set(Lang::PtBr);
        assert_eq!(show_date(d), "02/11/2026");
        i18n::set(Lang::En);
    }
}
