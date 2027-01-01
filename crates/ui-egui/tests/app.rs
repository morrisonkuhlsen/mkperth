//! The window driven headless through its accessibility tree: no window, no file dialog.

use std::cell::Cell;
use std::rc::Rc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use mkperth_ui_egui::{PerthApp, Services};

fn harness(app: PerthApp) -> Harness<'static, PerthApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1360.0, 820.0)).build_ui_state(|ui, app: &mut PerthApp| app.ui(ui), app);
    h.run_steps(3);
    h
}

#[test]
fn opens_on_the_sample_scheduled() {
    let mut h = harness(PerthApp::default());
    let s = h.state().session.schedule.as_ref().unwrap();
    assert!(s.activities.iter().any(|a| a.critical));
    assert!(h.query_all_by_label("Schedule").next().is_some() && h.query_by_label("File").is_some());
    // Details and Filters wait folded in the strip; a click opens one beside it, another closes it.
    assert!(h.state().side.is_none());
    h.get_by_label("Details").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Details));
    assert!(h.query_by_label("No activity selected").is_some(), "the Details pane waits for a selection");
    h.get_by_label("Filters").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Filters));
    // The pane's header says Filters too; the strip's button is drawn after it.
    h.query_all_by_label("Filters").last().unwrap().click();
    h.run_steps(2);
    assert!(h.state().side.is_none());
}

#[test]
fn f9_schedules_and_open_uses_the_dialog() {
    let dir = std::env::temp_dir().join(format!("mkperth-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.json");
    std::fs::write(&path, r#"{"name": "Tiny", "tasks": [{"id": "a", "name": "A", "start": "2026-09-01", "duration": 3}], "calendar": ""}"#).unwrap();
    let asked = Rc::new(Cell::new(0));
    let (count, picked) = (asked.clone(), path.clone());
    let services = Services {
        pick_open: Some(Box::new(move || {
            count.set(count.get() + 1);
            Some(picked.clone())
        })),
        ..Services::default()
    };
    let mut h = harness(PerthApp::new(services));
    h.key_press(egui::Key::F9);
    h.run_steps(2);
    assert_eq!(h.state().status, Some(mkperth_ui_egui::Status::Info("Scheduled".into())));
    // File opens the backstage; its Open a project card the dialog.
    h.get_by_label("File").click();
    h.run_steps(2);
    assert_eq!(h.state().backstage, Some(mkperth_ui_egui::backstage::Page::Home));
    h.get_by_label("Open a project").click();
    h.run_steps(3);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(asked.get(), 1);
    assert_eq!(h.state().session.project.name, "Tiny");
    assert_eq!(h.state().session.schedule.as_ref().map(|s| s.activities.len()), Ok(1));
}

#[test]
fn add_edit_in_place_undo_and_delete() {
    let mut h = harness(PerthApp::default());
    let count = h.state().session.project.activities.len();
    // A10 selected; a new activity goes after it, its name open for editing.
    h.state_mut().selected = Some(2);
    h.state_mut().add_activity();
    h.run_steps(3);
    assert_eq!(h.state().session.project.activities.len(), count + 1);
    let editing = h.state().editing.clone().expect("the new name is being edited");
    assert_eq!(editing.index, 3);
    // Typed and confirmed with Enter.
    if let Some(e) = h.state_mut().editing.as_mut() {
        e.text = "Soil tests".into();
    }
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.project.activities[3].name, "Soil tests");
    // Its ID follows the highest (A40): A50.
    assert_eq!(h.state().session.project.activities[3].id, "A50");
    assert_eq!(h.state().session.undo_label(), Some("edit activity A50"));
    // Ctrl+Z undoes the rename; the activity stays.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().session.project.activities[3].name, "New activity");
    // Delete removes the selected activity.
    h.state_mut().selected = Some(3);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(h.state().session.project.activities.len(), count);
    assert!(h.state().selected.is_none());
}

#[test]
fn progress_is_typed_in_details_and_the_toolbar() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    // The data date in the toolbar, typed as it's shown.
    h.get_by_role_and_label(Role::TextInput, "Data date").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Data date").type_text("10-Nov-26");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.project.data_date, mkperth_ui_egui::read_date("2026-11-10"));
    // A10's actual start in Details, on the Status tab: it's under way.
    h.state_mut().selected = Some(2);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.run_steps(2);
    h.get_by_label("Status").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Actual start").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Actual start").type_text("2026-11-03");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let s = h.state().session.schedule.as_ref().unwrap();
    assert_eq!(s.activities[2].status, mkperth_engine::sched::Status::InProgress);
}

#[test]
fn dates_are_read_as_each_language_writes_them() {
    use mkperth_ui_egui::read_date;
    let d = read_date("2026-11-10");
    assert!(d.is_some());
    assert_eq!(read_date("10/11/2026"), d);
    assert_eq!(read_date(" 10-Nov-26 "), d);
    assert_eq!(read_date("10/11/26"), d);
    assert_eq!(read_date("31/02/2026"), None);
    assert_eq!(read_date("tomorrow"), None);
    assert_eq!(read_date("10/99/2026"), None);
}

#[test]
fn the_calculation_saves_as_latex() {
    let dir = std::env::temp_dir().join(format!("mkperth-ui-tex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("calc.tex");
    let picked = target.clone();
    let services =
        Services { pick_save: Some(Box::new(move |suggested: &str| (suggested == "A10.tex").then(|| picked.clone()))), ..Services::default() };
    let mut h = harness(PerthApp::new(services));
    h.state_mut().selected = Some(2);
    h.run_steps(2);
    h.get_by_label("LaTeX").click();
    h.run_steps(2);
    let tex = std::fs::read_to_string(&target).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(tex.starts_with('%') && tex.contains("A10"), "{tex}");
    assert!(matches!(h.state().status, Some(mkperth_ui_egui::Status::Info(_))));
}

/// The network's print button saves it as SVG where the person picks; in a browser it is
/// downloaded.
#[test]
fn the_network_saves_to_print() {
    let dir = std::env::temp_dir().join(format!("mkperth-ui-svg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("network.svg");
    let picked = target.clone();
    let services = Services {
        pick_save: Some(Box::new(move |suggested: &str| (suggested == "Network-network.svg").then(|| picked.clone()))),
        ..Services::default()
    };
    let mut h = harness(PerthApp::new(services));
    h.get_by_label("Network").click();
    h.run_steps(3);
    h.get_by_label("Export the network to print (SVG)").click();
    h.run_steps(2);
    let svg = std::fs::read_to_string(&target).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(svg.contains("<svg") && svg.contains("M0"), "{svg}");
    assert!(matches!(h.state().status, Some(mkperth_ui_egui::Status::Info(_))));

    let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(String, usize)>::new()));
    let kept = got.clone();
    let services = Services {
        download: Some(Box::new(move |name: &str, bytes: &[u8]| kept.borrow_mut().push((name.to_string(), bytes.len())))),
        ..Services::default()
    };
    let mut h = harness(PerthApp::new(services));
    h.state_mut().export_network();
    assert!(got.borrow().first().is_some_and(|(name, n)| name == "Network-network.svg" && *n > 1000), "{:?}", got.borrow());
}

#[test]
fn notes_are_typed_on_their_tab() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.state_mut().selected = Some(2);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.run_steps(2);
    h.get_by_label("Notes").click();
    h.run_steps(2);
    assert_eq!(h.state().details_tab, mkperth_ui_egui::DetailsTab::Notes);
    h.get_by_role(Role::MultilineTextInput).click();
    h.run_steps(1);
    h.get_by_role(Role::MultilineTextInput).type_text("Call the surveyor");
    h.run_steps(1);
    // Leaving the box saves them.
    h.get_by_label("General").click();
    h.run_steps(3);
    assert_eq!(h.state().session.project.activities[2].notes, "Call the surveyor");
    assert_eq!(h.state().session.undo_label(), Some("edit activity A10"));
}

#[test]
fn columns_are_chosen_in_filters() {
    let mut h = harness(PerthApp::default());
    h.get_by_label("Filters").click();
    h.run_steps(2);
    // The table's titles are short names; screen readers say the whole name.
    use egui::accesskit::Role;
    assert!(h.query_by_role_and_label(Role::ColumnHeader, "Early start").is_some());
    assert!(h.query_by_role_and_label(Role::ColumnHeader, "Late start").is_none(), "the late dates wait to be asked for");
    // Late start shown, early finish hidden; the ID and the name can't be.
    h.get_by_role_and_label(Role::CheckBox, "Late start").click();
    h.get_by_role_and_label(Role::CheckBox, "Early finish").click();
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::ColumnHeader, "Late start").is_some());
    let shown: Vec<&str> = h.state().options.columns().iter().map(|(_, id, _)| *id).collect();
    assert_eq!(shown, ["col-id", "col-name", "col-duration", "col-early-start", "col-late-start", "col-total-float"]);
}

#[test]
fn today_comes_from_the_platform() {
    let day = mkperth_ui_egui::Date::from_ymd(2026, 11, 20);
    let mut h = harness(PerthApp::new(Services { today: Some(Box::new(move || day)), ..Services::default() }));
    h.run_steps(1);
    assert_eq!(h.state().options.today, day);
    let h = harness(PerthApp::default());
    assert_eq!(h.state().options.today, None, "no clock, no line");
}

#[test]
fn a_band_is_added_and_deleted_in_chart_notes() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    let before = h.state().session.project.bands.len();
    h.query_all_by_label("Chart notes").last().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Notes));
    h.get_by_role_and_label(Role::TextInput, "Name").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Name").type_text("Rainy season");
    h.run_steps(1);
    for (field, text) in [("From", "2026-12-01"), ("To", "2027-01-31")] {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, field).type_text(text);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    }
    h.get_by_label("Add").click();
    h.run_steps(3);
    let bands = &h.state().session.project.bands;
    assert_eq!(bands.len(), before + 1);
    assert!(bands.iter().any(|b| b.name == "Rainy season" && b.from.to_string() == "2026-12-01" && b.to.to_string() == "2027-01-31"));
    assert!(h.state().note_form.name.is_empty(), "the form is cleared for the next one");
    // Each listed note has its delete button; the first band goes.
    h.query_all_by_label("Delete this note").next().unwrap().click();
    h.run_steps(2);
    assert_eq!(h.state().session.project.bands.len(), before);
}

#[test]
fn the_toolbar_hides_and_comes_back() {
    let mut h = harness(PerthApp::default());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F1);
    h.run_steps(2);
    assert!(h.state().toolbar_hidden);
    assert!(h.query_by_label("Data date").is_none(), "the toolbar is gone");
    // Its arrow waits in the header to bring it back.
    h.get_by_label("Show the toolbar").click();
    h.run_steps(2);
    assert!(!h.state().toolbar_hidden);
    assert!(h.query_by_label("Data date").is_some());
}

#[test]
fn the_rail_hides_and_shows_the_table() {
    let mut h = harness(PerthApp::default());
    assert!(!h.state().options.table_hidden, "the table shows at first");
    h.get_by_label("Activity table").click();
    h.run_steps(2);
    assert!(h.state().options.table_hidden);
    h.get_by_label("Activity table").click();
    h.run_steps(2);
    assert!(!h.state().options.table_hidden);
}

/// File > New project: an empty project from the day the app is told is today.
#[test]
fn a_new_project_from_the_file_menu() {
    let services = Services { today: Some(Box::new(|| mkperth_ui_egui::Date::from_ymd(2026, 11, 6))), ..Services::default() };
    let mut h = harness(PerthApp::new(services));
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label("New project").click();
    h.run_steps(3);
    assert!(h.state().session.project.activities.is_empty());
    assert_eq!(h.state().session.project.start.to_string(), "2026-11-06");
    assert_eq!(h.state().status, Some(mkperth_ui_egui::Status::Info("New project".into())));
}

/// The Calendars pane: Saturday worked, the region's holidays off, each undoable.
#[test]
fn calendars_are_edited_in_their_pane() {
    let mut h = harness(PerthApp::default());
    h.get_by_label("Calendars").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Calendars));
    assert!(!h.state().session.project.calendar.week[5]);
    h.get_by_label("Sat").click();
    h.run_steps(2);
    assert!(h.state().session.project.calendar.week[5], "Saturday is worked");
    h.get_by_label("Brazil's national holidays").click();
    h.run_steps(2);
    assert_eq!(h.state().session.project.calendar.region, None);
    h.state_mut().run("edit.undo", serde_json::Value::Null);
    h.run_steps(2);
    assert!(h.state().session.project.calendar.region.is_some());
}

/// The Resources view from the rail: a resource added through its form, picked, assigned.
#[test]
fn resources_are_added_and_assigned_in_their_view() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Resources").click();
    h.run_steps(2);
    assert_eq!(h.state().view, mkperth_ui_egui::View::Resources);
    h.get_by_role_and_label(Role::TextInput, "New resource").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "New resource").type_text("Ana");
    h.run_steps(1);
    h.get_by_label("Add resource").click();
    h.run_steps(3);
    assert_eq!(h.state().session.project.resources.len(), 1);
    assert_eq!(h.state().session.project.resources[0].name, "Ana");
    h.get_by_label("R1").click();
    h.run_steps(2);
    assert_eq!(h.state().resource_selected, Some(0));
    h.state_mut().resource_form.activity = "A10".into();
    h.run_steps(2);
    h.get_by_label("Assign").click();
    h.run_steps(3);
    let a = &h.state().session.project.assignments;
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].activity.as_str(), a[0].planned), ("A10", 4000), "A10's 40 hours");
    // Her work by week shows under her assignments.
    h.run_steps(2);
    assert!(h.query_by_label("Work by week (hours)").is_some());
}

/// The header's AutoSave switch: on for a project with a file, off again.
#[test]
fn the_header_switches_autosave() {
    let dir = std::env::temp_dir().join("mkperth-header-autosave");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("p.json");
    let mut app = PerthApp::default();
    app.session.path = Some(path);
    let mut h = harness(app);
    h.get_by_label("AutoSave").click();
    h.run_steps(2);
    assert!(h.state().autosave);
    h.get_by_label("AutoSave").click();
    h.run_steps(2);
    assert!(!h.state().autosave);
}

/// The backstage: its pages from the column, Esc back to the project; Back too.
#[test]
fn the_backstage_opens_its_pages_and_closes() {
    use mkperth_ui_egui::backstage::Page;
    let mut h = harness(PerthApp::default());
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label("Info").click();
    h.run_steps(2);
    assert_eq!(h.state().backstage, Some(Page::Info));
    // The status bar's switch is under the backstage; Info has its own.
    assert_eq!(h.query_all_by_label("AutoSave").count(), 1, "AutoSave lives on Info too");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().backstage, None);
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label("Back to the project").click();
    h.run_steps(2);
    assert_eq!(h.state().backstage, None);
}

/// Ctrl+Alt+M on an activity: its Comments tab; a comment signed by the app's user at its time,
/// then resolved.
#[test]
fn comments_are_written_and_resolved_in_details() {
    use egui::accesskit::Role;
    let services =
        Services { user: Some(Box::new(|| "Ana".to_string())), now: Some(Box::new(|| "2026-10-23 09:00".to_string())), ..Services::default() };
    let mut h = harness(PerthApp::new(services));
    h.state_mut().selected = Some(2);
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::ALT, egui::Key::M);
    h.run_steps(2);
    assert_eq!(h.state().details_tab, mkperth_ui_egui::DetailsTab::Comments);
    h.get_by_role_and_label(Role::MultilineTextInput, "New comment").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::MultilineTextInput, "New comment").type_text("Booked?");
    h.run_steps(1);
    h.get_by_label("Comment").click();
    h.run_steps(3);
    let c = &h.state().session.project.comments;
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].activity.as_str(), c[0].author.as_str(), c[0].at.as_str(), c[0].text.as_str()), ("A10", "Ana", "2026-10-23 09:00", "Booked?"));
    assert!(h.state().comment_form.text.is_empty(), "the box is cleared");
    h.get_by_label("Resolve").click();
    h.run_steps(3);
    assert!(h.state().session.project.comments[0].resolved);
}

/// Details' Resources tab: a resource assigned to the selected activity, its work typed in place.
#[test]
fn an_activity_takes_resources_in_details() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.state_mut().run("resource.add", serde_json::json!({"name": "Ana"}));
    h.state_mut().selected = Some(2);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.state_mut().details_tab = mkperth_ui_egui::DetailsTab::Resources;
    h.state_mut().resource_form.resource = "R1".into();
    h.run_steps(2);
    h.get_by_label("Assign").click();
    h.run_steps(3);
    assert_eq!(h.state().session.project.assignments.len(), 1);
    assert_eq!(h.state().session.project.assignments[0].activity, "A10");
    // Hours done, typed where they show: the third field on her row (budgeted, units/h, actual, left).
    h.get_all_by_role_and_label(Role::TextInput, "Ana (h)").nth(2).unwrap().click();
    h.run_steps(1);
    h.get_all_by_role_and_label(Role::TextInput, "Ana (h)").nth(2).unwrap().type_text("6");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.project.assignments[0].actual, 600);
}

/// A view from the rail opens as a tab beside the activities; the table's switch stays on the
/// rail; closing the tab goes back to the activities.
#[test]
fn views_open_as_tabs() {
    use mkperth_ui_egui::View;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Resources").click();
    h.run_steps(2);
    assert_eq!((h.state().view, h.state().open_views.clone()), (View::Resources, vec![View::Activities, View::Resources]));
    assert!(h.query_by_label("Activity table").is_some(), "the table's switch stays");
    h.get_by_label("Close Resources").click();
    h.run_steps(2);
    assert_eq!((h.state().view, h.state().open_views.clone()), (View::Activities, vec![View::Activities]));
}

/// The pointer at `pos`, pressed (or let go) with `modifiers`.
fn button(h: &mut Harness<'static, PerthApp>, pos: egui::Pos2, pressed: bool, modifiers: egui::Modifiers) {
    // The keys held, as the window tells egui.
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers });
    h.run_steps(1);
}

fn click(h: &mut Harness<'static, PerthApp>, pos: egui::Pos2, modifiers: egui::Modifiers) {
    button(h, pos, true, modifiers);
    button(h, pos, false, modifiers);
}

/// Two clicks close together (with a harness of short steps, `quick`).
fn double_click(h: &mut Harness<'static, PerthApp>, pos: egui::Pos2) {
    click(h, pos, egui::Modifiers::NONE);
    click(h, pos, egui::Modifiers::NONE);
    h.run_steps(2);
}

/// A harness whose steps are a hundredth of a second, so two clicks make a double click.
fn quick(app: PerthApp) -> Harness<'static, PerthApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1360.0, 820.0)).with_step_dt(0.01).build_ui_state(|ui, app: &mut PerthApp| app.ui(ui), app);
    h.run_steps(3);
    h
}

// Where the sample's rows and ruler are in the 1360 × 820 window: W1, M0, A10, A20, A30 down
// the table; the ruler's months over its days; the chart past the table.
const TABLE_X: f32 = 300.0;
const ROW_A10: f32 = 213.0;
const ROW_A20: f32 = 241.0;
const ROW_A30: f32 = 269.0;

/// Dragging over rows of the table chooses them all; Ctrl and a click adds one; Delete takes
/// every one chosen, in one change.
#[test]
fn rows_are_chosen_by_dragging_and_ctrl_clicks() {
    let mut h = harness(PerthApp::default());
    let n = h.state().session.project.activities.len();
    button(&mut h, egui::pos2(TABLE_X, ROW_A10), true, egui::Modifiers::NONE);
    for y in [ROW_A10 + 20.0, ROW_A20, ROW_A30] {
        h.event(egui::Event::PointerMoved(egui::pos2(TABLE_X + 10.0, y)));
        h.run_steps(1);
    }
    button(&mut h, egui::pos2(TABLE_X + 10.0, ROW_A30), false, egui::Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().marked.iter().copied().collect::<Vec<_>>(), [2, 3, 4], "A10, A20 and A30");
    // A plain click chooses one; Ctrl and a click adds another.
    click(&mut h, egui::pos2(TABLE_X, ROW_A10), egui::Modifiers::NONE);
    h.run_steps(1);
    assert_eq!(h.state().marked.iter().copied().collect::<Vec<_>>(), [2]);
    click(&mut h, egui::pos2(TABLE_X, ROW_A30), egui::Modifiers::COMMAND);
    h.run_steps(1);
    assert_eq!(h.state().marked.iter().copied().collect::<Vec<_>>(), [2, 4]);
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert_eq!(h.state().session.project.activities.len(), n - 2);
    assert_eq!(h.state().session.undo_label(), Some("delete 2 activities"));
    // Ctrl+A chooses every one.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    assert_eq!(h.state().marked.len(), n - 2);
}

/// A double click on the chart away from a bar opens a small window for a band from that day;
/// on the ruler's months, one to mark the month; on a bar, its details.
#[test]
fn double_clicks_on_the_chart_add_notes_and_open_details() {
    let mut h = quick(PerthApp::default());
    double_click(&mut h, egui::pos2(1250.0, ROW_A10));
    let note = h.state().quick_note.clone().expect("a band's window");
    assert!(!note.month && note.from == note.to);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Name").type_text("Rain");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let bands = &h.state().session.project.bands;
    assert!(bands.iter().any(|b| b.name == "Rain" && b.from == note.from), "{bands:?}");
    assert!(h.state().quick_note.is_none());
    // January 2027 on the ruler's months (a fresh window: the name just typed keeps the focus).
    let mut h = quick(PerthApp::default());
    double_click(&mut h, egui::pos2(1060.0, 113.0));
    let note = h.state().quick_note.clone().expect("a month's window");
    assert_eq!((note.month, note.from.to_string()), (true, "2027-01-01".to_string()));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().quick_note.is_none(), "Esc drops it");
    // A20's bar.
    let mut h = quick(PerthApp::default());
    double_click(&mut h, egui::pos2(880.0, ROW_A20));
    assert_eq!((h.state().selected, h.state().side), (Some(3), Some(mkperth_ui_egui::Side::Details)));
}

/// F5 presents: the header and the panes away, the activities alone; Esc ends it.
#[test]
fn presenting_shows_the_schedule_alone() {
    let mut h = harness(PerthApp::default());
    h.key_press(egui::Key::F5);
    h.run_steps(2);
    assert!(h.state().presenting);
    assert!(h.query_by_label("File").is_none() && h.query_by_label("Details").is_none(), "the chrome is away");
    assert!(h.query_by_label("Leave the presentation").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().presenting && h.query_by_label("File").is_some());
}

/// View → Font: a family the system offers is asked for and kept; bold once a family is chosen;
/// a size; a face that doesn't read leaves egui's own in its place, and nothing breaks.
#[test]
fn the_font_is_chosen_in_the_view_menu() {
    use std::sync::{Arc, Mutex};
    let saved = Arc::new(Mutex::new(Vec::new()));
    let keep = saved.clone();
    let services = Services {
        fonts: Some(Box::new(|| vec!["Segoe UI".to_string()])),
        load_font: Some(Box::new(|_: &str, _: bool, _: bool| Some(b"not a font at all".to_vec()))),
        save_font: Some(Box::new(move |c: &mkperth_ui_egui::fonts::FontChoice| keep.lock().unwrap().push(c.to_line()))),
        ..Services::default()
    };
    let mut h = harness(PerthApp::new(services));
    let pick = |h: &mut Harness<'static, PerthApp>, name: &str| {
        for label in ["View", "Font", name] {
            h.get_by_label(label).click();
            h.run_steps(3);
        }
        // The menus away, for the next pick.
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    };
    pick(&mut h, "Segoe UI");
    assert_eq!(h.state().font.family.as_deref(), Some("Segoe UI"));
    assert_eq!(saved.lock().unwrap().last().map(String::as_str), Some("Segoe UI|10||"));
    pick(&mut h, "Bold");
    assert_eq!(saved.lock().unwrap().last().map(String::as_str), Some("Segoe UI|10|bold|"));
    pick(&mut h, "14");
    assert_eq!(saved.lock().unwrap().last().map(String::as_str), Some("Segoe UI|14|bold|"));
    assert!(h.query_by_label("File").is_some(), "still drawn");
}

/// A relationship drawn in the network: from M0's finish (the dot at its right) onto A20's left
/// half, FS; onto its right half, FF. Each is one undo. A drag from inside a box moves the view.
#[test]
fn ties_drawn_in_the_network() {
    let mut h = harness(PerthApp::default());
    h.get_by_label("Network").click();
    h.run_steps(3);
    let lay = mkperth_ui_egui::network::layout(&h.state().session);
    let at = |id: &str| {
        let i = h.state().session.project.activities.iter().position(|a| a.id == id).unwrap();
        let (c, r) = lay.place[i].unwrap();
        // The view's top left (221, 103) and its margin of 16; boxes 168 by 64 in cells of 224 by 82.
        egui::Rect::from_min_size(egui::pos2(221.0 + 16.0 + c as f32 * 224.0, 103.0 + 16.0 + r as f32 * 82.0), egui::vec2(168.0, 64.0))
    };
    let (m0, a20) = (at("M0"), at("A20"));
    let tied = |h: &Harness<'static, PerthApp>, kind| {
        h.state().session.project.relationships.iter().any(|r| r.predecessor == "M0" && r.successor == "A20" && r.kind == kind)
    };
    use mkperth_engine::core::RelationshipType;
    drag(&mut h, m0.right_center(), a20.left_center() + egui::vec2(20.0, 0.0));
    assert!(tied(&h, RelationshipType::FinishToStart), "{:?}", h.state().status);
    assert_eq!(h.state().session.undo_label(), Some("relate M0 → A20"));
    h.state_mut().run("edit.undo", serde_json::Value::Null);
    drag(&mut h, m0.right_center(), a20.right_center() - egui::vec2(20.0, 0.0));
    assert!(tied(&h, RelationshipType::FinishToFinish), "{:?}", h.state().status);
    // From a box's middle: the view moves, nothing is tied.
    let (before, offset) = (h.state().session.project.relationships.len(), h.state().network.offset);
    drag(&mut h, m0.center(), a20.center());
    assert_eq!(h.state().session.project.relationships.len(), before);
    assert_ne!(h.state().network.offset, offset);
}

/// Pressed at `from`, dragged in steps to `to`, let go.
fn drag(h: &mut Harness<'static, PerthApp>, from: egui::Pos2, to: egui::Pos2) {
    button(h, from, true, egui::Modifiers::NONE);
    for k in 1..=6 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
        h.run_steps(1);
    }
    button(h, to, false, egui::Modifiers::NONE);
    h.run_steps(2);
}

// B10, Earthworks, has 19 days of float: its bar is the blue one on its row, from 25 November.
const ROW_B10: f32 = 353.0;
const B10_MIDDLE: f32 = 911.0;
const B10_FINISH_EDGE: f32 = 922.0;

/// A bar dragged later starts on or after its new day, and the dates follow; its finish edge
/// dragged makes it longer. Each is one undo.
#[test]
fn bars_are_dragged_and_stretched() {
    use mkperth_engine::core::Constraint;
    let mut h = harness(PerthApp::default());
    let b10 = |h: &Harness<'static, PerthApp>| {
        let p = &h.state().session.project;
        let k = p.activities.iter().position(|a| a.id == "B10").unwrap();
        (p.activities[k].clone(), h.state().session.schedule.as_ref().unwrap().activities[k].clone())
    };
    let (before, s0) = b10(&h);
    drag(&mut h, egui::pos2(B10_MIDDLE, ROW_B10), egui::pos2(B10_MIDDLE + 45.0, ROW_B10));
    let (after, s1) = b10(&h);
    assert!(matches!(after.constraint, Some(Constraint::StartOnOrAfter(d)) if d > s0.early_start), "{:?}", after.constraint);
    assert!(s1.early_start > s0.early_start, "the dates follow the bar");
    assert_eq!(after.duration, before.duration, "moved, not stretched");
    assert_eq!(h.state().session.undo_label(), Some("edit activity B10"));
    // Its finish edge, dragged on.
    h.state_mut().run("edit.undo", serde_json::Value::Null);
    h.run_steps(2);
    drag(&mut h, egui::pos2(B10_FINISH_EDGE, ROW_B10), egui::pos2(B10_FINISH_EDGE + 22.0, ROW_B10));
    let (stretched, s2) = b10(&h);
    assert!(stretched.duration > before.duration, "{} working days", stretched.duration);
    assert_eq!(s2.early_start, s0.early_start, "the start stays");
    assert!(stretched.constraint == before.constraint, "no constraint for a finish dragged");
}

/// The Levelling pane: two activities on one person at once; Level holds the one with float to
/// wait, the status bar says so; Clear levelling takes it back.
#[test]
fn resources_are_levelled_in_their_pane() {
    let mut h = harness(PerthApp::default());
    for (id, params) in [
        ("project.new", serde_json::json!({"start": "2026-10-05"})),
        ("activity.add", serde_json::json!({"id": "A", "duration": 3})),
        ("activity.add", serde_json::json!({"id": "B", "duration": 2})),
        ("resource.add", serde_json::json!({"id": "ANA", "name": "Ana"})),
        ("assignment.add", serde_json::json!({"activity": "A", "resource": "ANA"})),
        ("assignment.add", serde_json::json!({"activity": "B", "resource": "ANA"})),
    ] {
        h.state_mut().run(id, params);
    }
    h.get_by_label("Levelling").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Levelling));
    h.get_by_label("Level").click();
    h.run_steps(2);
    let held = |h: &Harness<'static, PerthApp>| h.state().session.project.activities.iter().filter_map(|a| a.levelled.clone()).collect::<Vec<_>>();
    assert_eq!(held(&h).iter().map(|l| l.start.to_string()).collect::<Vec<_>>(), ["2026-10-08"]);
    assert!(matches!(&h.state().status, Some(mkperth_ui_egui::Status::Info(s)) if s.contains("1 activity waits")), "{:?}", h.state().status);
    h.get_by_label("Clear levelling").click();
    h.run_steps(2);
    assert!(held(&h).is_empty());
}

// A10's start and finish cells, from the table's left edge: ID, name and duration before them.
const A10_START: f32 = 600.0;
const A10_FINISH: f32 = 690.0;

/// A double click on a start or finish cell opens a month of days over it: a day picked for
/// the start moves A10 there (on or after), one for the finish stretches it; each one undo.
#[test]
fn dates_are_picked_in_the_table() {
    let mut h = quick(PerthApp::default());
    let a10 = |h: &Harness<'static, PerthApp>| {
        let s = h.state().session.schedule.as_ref().unwrap();
        let k = h.state().session.project.activities.iter().position(|a| a.id == "A10").unwrap();
        (s.activities[k].early_start.to_string(), s.activities[k].early_finish.to_string(), h.state().session.project.activities[k].duration)
    };
    assert_eq!(a10(&h).0, "2026-11-03");
    double_click(&mut h, egui::pos2(A10_START, ROW_A10));
    assert!(h.query_by_label("Type a date or pick a day").is_some(), "the month opens");
    h.get_by_label("10").click();
    h.run_steps(3);
    assert_eq!(a10(&h), ("2026-11-10".into(), "2026-11-16".into(), 5));
    assert!(h.query_by_label("Type a date or pick a day").is_none(), "and closes");
    // The finish on Thursday the 19th: the 10th to the 19th are 8 working days. (Half a second
    // first, or the clicks would count on from the last as a triple click.)
    h.run_steps(50);
    double_click(&mut h, egui::pos2(A10_FINISH, ROW_A10));
    h.get_by_label("19").click();
    h.run_steps(3);
    assert_eq!(a10(&h), ("2026-11-10".into(), "2026-11-19".into(), 8));
    h.state_mut().run("edit.undo", serde_json::Value::Null);
    h.run_steps(2);
    assert_eq!(a10(&h).2, 5);
}

/// The toolbar's activity tools: two rows chosen are linked in their order and unlinked; B20
/// goes under B10 above it and back out; B10, first under W2, has nothing to go under. The zoom
/// is picked from its drop-down.
#[test]
fn the_toolbar_links_indents_and_zooms() {
    let mut h = harness(PerthApp::default());
    let tie = |h: &Harness<'static, PerthApp>| h.state().session.project.relationships.iter().any(|r| r.predecessor == "A30" && r.successor == "B10");
    click(&mut h, egui::pos2(TABLE_X, ROW_A30), egui::Modifiers::NONE);
    click(&mut h, egui::pos2(TABLE_X, ROW_B10), egui::Modifiers::COMMAND);
    // The tools for two rows come into the bar once they are chosen.
    h.run_steps(2);
    h.get_by_label("Link").click();
    h.run_steps(2);
    assert!(tie(&h), "A30 → B10");
    h.get_by_label("Unlink").click();
    h.run_steps(2);
    assert!(!tie(&h));
    let parent =
        |h: &Harness<'static, PerthApp>, id: &str| h.state().session.project.activities.iter().find(|a| a.id == id).and_then(|a| a.parent.clone());
    click(&mut h, egui::pos2(TABLE_X, ROW_B10 + 28.0), egui::Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Indent").click();
    h.run_steps(2);
    assert_eq!(parent(&h, "B20").as_deref(), Some("B10"));
    h.get_by_label("Outdent").click();
    h.run_steps(2);
    assert_eq!(parent(&h, "B20").as_deref(), Some("W2"));
    click(&mut h, egui::pos2(TABLE_X, ROW_B10), egui::Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Indent").click();
    h.run_steps(2);
    assert_eq!(parent(&h, "B10").as_deref(), Some("W2"));
    assert!(matches!(h.state().status, Some(mkperth_ui_egui::Status::Error(_))));
    h.get_by_label("Zoom: 100%").click();
    h.run_steps(2);
    h.get_by_label("125%").click();
    h.run_steps(2);
    assert_eq!(h.state().zoom, 125);
}

/// PERT: A10's three estimates typed in Details (the dates stay), then the PERT pane shows the
/// finish expected beside the planned one.
#[test]
fn pert_estimates_and_their_analysis() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    let before = h.state().session.schedule.clone();
    click(&mut h, egui::pos2(TABLE_X, ROW_A10), egui::Modifiers::NONE);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.run_steps(2);
    for (field, value) in [("O", "3"), ("M", "5"), ("P", "13")] {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, field).type_text(value);
        h.run_steps(1);
    }
    h.key_press(egui::Key::Tab);
    h.run_steps(3);
    let a10 = h.state().session.project.activities.iter().find(|a| a.id == "A10").and_then(|a| a.pert);
    assert_eq!(a10, Some(mkperth_engine::core::Pert { optimistic: 300, most_likely: 500, pessimistic: 1300 }));
    assert_eq!(h.state().session.schedule, before, "an analysis only: the dates stay");
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("PERT analysis…").click();
    h.run_steps(3);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Pert));
    assert!(h.query_by_label("Expected").is_some() && h.query_by_label("The expected path").is_some());
}

/// The Baselines pane: the schedule frozen as "Baseline 1" and put in use, then compared with
/// none.
#[test]
fn baselines_are_assigned_in_their_pane() {
    let mut h = harness(PerthApp::default());
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("Baselines…").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Baselines));
    h.get_by_label("Assign baseline").click();
    h.run_steps(2);
    let p = &h.state().session.project;
    assert_eq!((p.baselines.len(), p.baseline_in_use.as_deref()), (1, Some("Baseline 1")));
    h.get_by_label("No baseline").click();
    h.run_steps(2);
    assert_eq!(h.state().session.project.baseline_in_use, None);
}

/// Striped rows, from the toolbar and back: every other row tinted, the table still drawn.
#[test]
fn the_table_is_striped_on_asking() {
    let mut h = harness(PerthApp::default());
    assert!(!h.state().options.striped);
    h.get_by_label("View").click();
    h.run_steps(2);
    h.get_by_label("Striped rows").click();
    h.run_steps(2);
    assert!(h.state().options.striped);
    h.get_by_label("View").click();
    h.run_steps(2);
    h.get_by_label("Striped rows").click();
    h.run_steps(2);
    assert!(!h.state().options.striped && h.query_by_label("File").is_some());
}

/// Costs: the currency and a cost account in the Costs pane; an expense on A10 in Details'
/// Costs tab, its budget in the project's.
#[test]
fn costs_in_their_pane_and_details() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("Costs…").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Costs));
    h.get_by_role_and_label(Role::TextInput, "Currency").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Currency").type_text("R$");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().session.project.currency, "R$");
    for (field, text) in [("ID", "1"), ("Name", "Site")] {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, field).type_text(text);
        h.run_steps(1);
    }
    h.run_steps(1);
    h.get_by_label("Add account").click();
    h.run_steps(2);
    assert_eq!(h.state().session.project.cost_accounts.len(), 1);
    click(&mut h, egui::pos2(TABLE_X, ROW_A10), egui::Modifiers::NONE);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.state_mut().details_tab = mkperth_ui_egui::DetailsTab::Costs;
    h.run_steps(2);
    for (field, text) in [("Name", "Permit"), ("Budget", "450,50")] {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, field).type_text(text);
        h.run_steps(1);
    }
    h.run_steps(1);
    h.get_by_label("Add expense").click();
    h.run_steps(2);
    let p = &h.state().session.project;
    assert_eq!(p.expenses.len(), 1);
    assert_eq!((p.expenses[0].activity.as_str(), p.expenses[0].planned), ("A10", 45_050));
}

/// The Budget pane from the Project menu: the project's original budget typed, a cut logged.
#[test]
fn the_budget_in_its_pane() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("Budget…").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Budget));
    h.get_by_role_and_label(Role::TextInput, "Original").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Original").type_text("1000000");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().session.project.budget.of(None).map(|b| b.original), Some(100_000_000));
    for (field, text) in [("Date", "10/11/2026"), ("Amount", "-300"), ("Reason", "scope")] {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, field).type_text(text);
        h.run_steps(1);
    }
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    h.get_by_label("Log the change").click();
    h.run_steps(2);
    let log = &h.state().session.project.budget.log;
    assert_eq!(log.len(), 1, "{:?}", h.state().status);
    assert_eq!((log[0].amount, log[0].reason.as_str()), (-30_000, "scope"));
}

/// The Earned value pane from the Project menu: months made for the project; Details' percent
/// complete typed for an activity.
#[test]
fn earned_value_in_its_pane_and_details() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("Earned value…").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::EarnedValue));
    h.get_by_label("Make months").click();
    h.run_steps(2);
    let months = h.state().session.project.earned_value.periods.len();
    assert!(months >= 6, "November to April: {months}");
    click(&mut h, egui::pos2(TABLE_X, ROW_A10), egui::Modifiers::NONE);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.state_mut().details_tab = mkperth_ui_egui::DetailsTab::Status;
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Percent complete").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "Percent complete").type_text("62.5");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    let a = h.state().session.project.activities.iter().find(|a| a.id == "A10").unwrap().clone();
    assert_eq!(a.percent_complete, Some(6_250));
}

/// Codes and fields from the Project menu: a code added by name; a click on a column's title
/// sorts the rows by it, upwards, then downwards, then as they were.
#[test]
fn codes_added_and_a_column_sorts() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_label("Project").click();
    h.run_steps(2);
    h.get_by_label("Codes and fields…").click();
    h.run_steps(2);
    assert_eq!(h.state().side, Some(mkperth_ui_egui::Side::Codes));
    h.get_by_role_and_label(Role::TextInput, "New code").click();
    h.run_steps(1);
    h.get_by_role_and_label(Role::TextInput, "New code").type_text("Phase");
    h.run_steps(1);
    h.get_by_label("Add").click();
    h.run_steps(2);
    assert!(h.state().session.project.classification.code("Phase").is_some());
    // The title "Total float": after the ID (64), the name (220), the duration (60) and two dates
    // of 84 from x 221, in the header over the first row.
    let (x, header_y) = (221.0 + 64.0 + 220.0 + 60.0 + 2.0 * 84.0 + 30.0, ROW_A10 - 3.0 * 28.0 - 7.0);
    click(&mut h, egui::pos2(x, header_y), egui::Modifiers::NONE);
    assert_eq!(h.state().options.sort, Some((mkperth_ui_egui::activities::SortBy::Column(7), false)));
    click(&mut h, egui::pos2(x, header_y), egui::Modifiers::NONE);
    assert_eq!(h.state().options.sort, Some((mkperth_ui_egui::activities::SortBy::Column(7), true)));
    click(&mut h, egui::pos2(x, header_y), egui::Modifiers::NONE);
    assert_eq!(h.state().options.sort, None);
}

/// The network from the rail: its boxes are the activities, a click on one selects it as the
/// table would; fitted, the whole network is in view.
#[test]
fn the_network_view() {
    let mut h = harness(PerthApp::default());
    h.get_by_label("Network").click();
    h.run_steps(3);
    assert_eq!(h.state().view, mkperth_ui_egui::View::Network);
    // M0's box is the first, at the view's top left.
    click(&mut h, egui::pos2(221.0 + 16.0 + 60.0, 103.0 + 16.0 + 30.0), egui::Modifiers::NONE);
    let m0 = h.state().session.project.activities.iter().position(|a| a.id == "M0");
    assert_eq!(h.state().selected, m0);
    h.get_by_label("The whole network in view").click();
    h.run_steps(2);
    assert!(h.state().network.zoom < 1.0);
}

/// The line between the table and the chart, found by the cursor it shows: dragged left, the
/// table narrows and the chart widens; a double click gives the table its columns' own width.
#[test]
fn the_table_is_resized_at_its_edge_with_the_chart() {
    let mut h = quick(PerthApp::default());
    let y = 400.0;
    let edge = (600..1200)
        .map(|x| x as f32)
        .find(|&x| {
            h.event(egui::Event::PointerMoved(egui::pos2(x, y)));
            h.run_steps(1);
            h.output().platform_output.cursor_icon == egui::CursorIcon::ResizeHorizontal
        })
        .expect("the edge shows a resize cursor");
    assert_eq!(h.state().options.table_width, None);
    drag(&mut h, egui::pos2(edge + 1.0, y), egui::pos2(edge - 150.0, y));
    let narrower = h.state().options.table_width.expect("a width dragged");
    assert!(narrower < edge - 100.0, "{narrower} from an edge at {edge}");
    // No row was chosen and no bar moved by the drag.
    assert_eq!(h.state().session.undo_label(), None);
    // Its new place, and a double click there.
    let moved = (300..900)
        .map(|x| x as f32)
        .find(|&x| {
            h.event(egui::Event::PointerMoved(egui::pos2(x, y)));
            h.run_steps(1);
            h.output().platform_output.cursor_icon == egui::CursorIcon::ResizeHorizontal
        })
        .expect("the edge followed");
    assert!(moved < edge - 100.0);
    double_click(&mut h, egui::pos2(moved, y));
    assert_eq!(h.state().options.table_width, None);
}

/// The table's edge by the keyboard: it has a name, takes the focus, and the arrows move it 8
/// points at a time; each width settled is kept for the next run, the default as none. Presenting,
/// the edge is not there to drag.
#[test]
fn the_table_edge_moves_with_the_arrows_is_kept_and_stays_put_presenting() {
    let kept: Rc<std::cell::RefCell<Vec<Option<f32>>>> = Rc::default();
    let log = kept.clone();
    let services = Services { save_table_width: Some(Box::new(move |w| log.borrow_mut().push(w))), ..Services::default() };
    let mut h = quick(PerthApp::new(services));
    h.get_by_label("Edge between the table and the chart").focus();
    h.run_steps(2);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    let first = h.state().options.table_width.expect("the arrow moved the edge");
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    let second = h.state().options.table_width.unwrap();
    assert_eq!(first - second, 8.0);
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(h.state().options.table_width, Some(first));
    assert_eq!(*kept.borrow(), vec![Some(first), Some(second), Some(first)]);
    // A double click there: the columns' own width, kept as none.
    let edge = h.get_by_label("Edge between the table and the chart").rect().center();
    double_click(&mut h, edge);
    assert_eq!(h.state().options.table_width, None);
    assert_eq!(kept.borrow().last(), Some(&None));
    // Presenting: no edge, and the width stays.
    h.state_mut().options.table_width = Some(first);
    h.state_mut().presenting = true;
    h.run_steps(2);
    assert!(h.query_by_label("Edge between the table and the chart").is_none());
}

/// The calculation: the bound that set the date is marked; the pointer on a relationship's bound
/// lights it and the activity at its other end on the chart; folded, only its header is left.
#[test]
fn the_calculation_points_at_the_chart_and_folds() {
    let mut h = harness(PerthApp::default());
    let index = |h: &Harness<'static, PerthApp>, id: &str| h.state().session.project.activities.iter().position(|a| a.id == id).unwrap();
    let (b20, a40) = (index(&h, "B20"), index(&h, "A40"));
    h.state_mut().selected = Some(b20);
    h.run_steps(2);
    assert_eq!(h.query_all_by_label("sets the date").count(), 2, "the bound that set each pass's date is marked");
    let line = h.get_by_label_contains("Finish-to-start with A40").rect().center();
    h.event(egui::Event::PointerMoved(line));
    h.run_steps(2);
    assert_eq!(h.state().options.focus, Some((b20, a40)));
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    h.run_steps(2);
    assert_eq!(h.state().options.focus, None);
    h.get_by_label("Fold the calculation").click();
    h.run_steps(2);
    assert!(h.state().calculation_folded);
    assert!(h.query_by_label_contains("Finish-to-start with A40").is_none());
    h.get_by_label("Unfold the calculation").click();
    h.run_steps(2);
    assert!(!h.state().calculation_folded);
}

/// View → Compact rows: shorter rows, and back.
#[test]
fn compact_rows_from_the_view_menu() {
    let mut h = harness(PerthApp::default());
    assert_eq!(h.state().options.row_height(), 28.0);
    h.get_by_label("View").click();
    h.run_steps(2);
    h.get_by_label("Compact rows").click();
    h.run_steps(2);
    assert!(h.state().options.compact);
    assert_eq!(h.state().options.row_height(), 24.0);
}

/// The Outline: a click selects the activity, its summary's chevron folds what is under it, and
/// its switch in the status bar (and Ctrl+B) shuts the dock.
#[test]
fn the_outline_selects_folds_and_shuts() {
    use egui::accesskit::Role;
    let mut h = harness(PerthApp::default());
    h.get_by_role_and_label(Role::TreeItem, "B20: Foundations").click();
    h.run_steps(2);
    let b20 = h.state().session.project.activities.iter().position(|a| a.id == "B20");
    assert_eq!(h.state().selected, b20);
    let w2 = h.get_by_role_and_label(Role::TreeItem, "W2: Structure").rect();
    click(&mut h, w2.left_center() + egui::vec2(16.0, 0.0), egui::Modifiers::NONE);
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::TreeItem, "B20: Foundations").is_none(), "folded away");
    assert!(h.query_by_role_and_label(Role::TreeItem, "C10: Masonry").is_some(), "the next summary's stay");
    assert_eq!(h.state().selected, b20, "folding selects nothing");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::B);
    h.run_steps(2);
    assert!(!h.state().outline && h.query_by_role_and_label(Role::TreeItem, "W2: Structure").is_none());
}

/// The command palette: opened by its keys, a command found by parts of its name and run with
/// Enter; Esc puts it away; opened by its button, it stays.
#[test]
fn the_palette_finds_and_runs_commands() {
    let mut h = harness(PerthApp::default());
    let keys = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
    h.key_press_modifiers(keys, egui::Key::P);
    h.run_steps(2);
    h.get_by_label("Run a command…").type_text("rows compact");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert!(h.state().options.compact && h.state().palette.is_none());
    h.get_by_label("Command palette").click();
    h.run_steps(3);
    assert!(h.state().palette.is_some(), "the click that opens it doesn't shut it");
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(2);
    assert_eq!(h.state().palette.as_ref().map(|p| p.chosen), Some(1));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().palette.is_none());
}

/// The window with the project's text open and the keyboard in it, the cursor at its end.
fn coding() -> Harness<'static, PerthApp> {
    let mut h = harness(PerthApp::default());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::E);
    h.run_steps(3);
    h.get_by_role_and_label(egui::Role::MultilineTextInput, "Code").focus();
    h.run_steps(2);
    h
}

fn type_code(h: &mut Harness<'static, PerthApp>, text: &str) {
    h.get_by_role(egui::Role::MultilineTextInput).type_text(text);
    h.run_steps(3);
}

/// The text beside the chart: a line typed is an activity at once, one undo takes it back in
/// both, and the table returns in its place.
#[test]
fn the_code_writes_the_schedule() {
    let mut h = coding();
    let count = h.state().session.project.activities.len();
    assert!(h.query_by_label_contains("problem").is_none());
    type_code(&mut h, "- Z1 Keys | 2d | after M9\n");
    let p = &h.state().session.project;
    let z = p.activities.iter().find(|a| a.id == "Z1").unwrap();
    assert_eq!((p.activities.len(), z.duration, z.name.as_str()), (count + 1, 2, "Keys"));
    assert!(h.state().session.schedule.is_ok());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().session.project.activities.len(), count);
    assert!(!h.state().code_editor.text.contains("Z1"));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
    h.run_steps(3);
    assert!(h.state().code_editor.text.contains("- Z1 Keys | 2d | after M9"));
    h.get_by_label("Activity table").click();
    h.run_steps(3);
    assert!(!h.state().code && !h.state().options.table_hidden);
}

/// What doesn't read is told and leaves the project as it was; saving or moving a bar keeps the
/// line half typed; undo drops it before anything that landed.
#[test]
fn code_with_a_problem_changes_nothing() {
    let mut h = coding();
    let before = h.state().session.project.clone();
    type_code(&mut h, "- Z1 Keys | after Q7 SS");
    assert_eq!(h.state().session.project, before);
    assert!(h.query_by_label("1 problem").is_some());
    assert!(h.state().code_editor.problems[0].message.contains("Q7"));
    h.state_mut().run("activity.edit", serde_json::json!({"id": "A10", "duration": 9}));
    h.run_steps(3);
    let text = &h.state().code_editor.text;
    assert!(text.contains("- A10 Survey of the site | 9d |") && text.ends_with("- Z1 Keys | after Q7 SS"), "{text}");
    assert!(h.query_by_label("1 problem").is_some());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert!(h.query_by_label_contains("problem").is_none());
    assert_eq!(h.state().session.project.activities[2].duration, 9, "what landed stays");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().session.project, before);
}

/// The IDs offered after `after`: the arrows choose, Enter writes; Esc puts them away and the
/// keyboard stays.
#[test]
fn the_code_offers_ids() {
    let mut h = coding();
    type_code(&mut h, "- Z1 Keys | 2d | after c");
    assert!(h.query_by_label("C10 Masonry").is_some());
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().code_editor.text.ends_with("| after C20"), "{}", h.state().code_editor.text);
    assert!(h.state().session.project.relationships.iter().any(|r| r.predecessor == "C20" && r.successor == "Z1"));
    type_code(&mut h, ", ");
    assert!(h.query_by_label("M0 Project start").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.query_by_label("M0 Project start").is_none());
    type_code(&mut h, "plumb");
    h.get_by_label("C30 Plumbing rough-in").click();
    h.run_steps(4);
    assert!(h.state().code_editor.text.ends_with("| after C20, C30"), "{}", h.state().code_editor.text);
    // Signs no interface font may have are only drawn, never a crash in the window.
    type_code(&mut h, " \n");
    assert!(h.query_by_label_contains("problem").is_none());
}

/// The cursor on a line chooses its activity, and the activity stays chosen when a line above
/// it is added; the day a bar is held at is in the text.
#[test]
fn the_code_and_the_selection_keep_together() {
    let mut h = coding();
    let id = |h: &Harness<'static, PerthApp>| h.state().selected.map(|i| h.state().session.project.activities[i].id.clone());
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(2);
    assert_eq!(id(&h).as_deref(), Some("M9"));
    h.key_press(egui::Key::Home);
    h.run_steps(1);
    type_code(&mut h, "- Z1 Keys | 2d\n");
    assert_eq!(id(&h).as_deref(), Some("M9"));
    h.state_mut().run("activity.edit", serde_json::json!({"id": "B10", "constraint": {"type": "start-on-or-after", "date": "2026-12-07"}}));
    h.run_steps(3);
    assert!(h.state().code_editor.text.contains("- B10 Earthworks | 6d | from 2026-12-07 | after A10 FS+10"));
}

/// Details' Relationships tab exposes accessible labels on its predecessor form (regression for
/// the unlabelled relationship-kind combo box).
#[test]
fn details_relationships_tab_is_accessible() {
    let mut h = harness(PerthApp::default());
    h.state_mut().selected = Some(8);
    h.state_mut().side = Some(mkperth_ui_egui::Side::Details);
    h.state_mut().details_tab = mkperth_ui_egui::DetailsTab::Relationships;
    h.run_steps(3);
    assert!(h.query_by_label("Add").is_some());
}
