//! The guide in the running example: what a person does in the application is
//! what moves the guide.

mod support;

use jethac_forge_slint::docking::panel_ids;
use jethac_forge_slint::guide::EmptyStateKind;
use slint::ComponentHandle;
use slint::platform::Key;
use slint_shell_example::{WindowEdits, guide_manifest};
use support::{launch, launch_ready};

#[test]
fn every_checklist_item_completes_from_real_use() {
    for item in guide_manifest().checklist {
        std::thread::spawn(move || {
            let running = launch_ready(1280.0, 800.0);
            assert!(!running.guide.is_checklist_completed(&item.id));
            match item.id.as_str() {
                "open-help" => running.keys(&[], "?"),
                "switch-theme" => running.keys(&[Key::Control, Key::Shift], "L"),
                "inspect-3d" => {
                    running.work_in("main", "panel-view-3d");
                    assert!(
                        !running.guide.is_checklist_completed(&item.id),
                        "resting the pointer over the view is not work"
                    );
                    running.press_in("main", "panel-view-3d");
                }
                "run-export" => {
                    running.click("Export…");
                    assert!(
                        !running.guide.is_checklist_completed(&item.id),
                        "opening the dialog is not an export"
                    );
                    running.click("Export");
                }
                other => panic!("teach this test to complete '{other}'"),
            }
            assert!(
                running.guide.is_checklist_completed(&item.id),
                "{} did not complete",
                item.id
            );
        })
        .join()
        .unwrap();
    }
}

#[test]
fn next_does_not_complete_a_milestone() {
    let running = launch_ready(1280.0, 800.0);
    running.guide_event("start-tour", "bottom-tour");
    running.click("Next");
    running.click("Done");
    assert_eq!(running.step(), None);
    assert!(!running.guide.is_tour_completed("bottom-tour"));
    assert!(!running.guide.is_checklist_completed("run-export"));
}

#[test]
fn skipping_ahead_with_the_pointer_or_keyboard_catches_up() {
    let running = launch_ready(1280.0, 800.0);
    // Step two's button is outside the highlighted target.
    running.guide_event("start-tour", "bottom-tour");
    running.click("Toggle theme");
    assert_eq!(running.step(), None);
    assert!(running.guide.is_tour_completed("bottom-tour"));

    running.guide_event("start-tour", "library-tour");
    assert_eq!(running.step().as_deref(), Some("lib-primary"));
    running.keys(&[Key::Control], "k");
    assert_eq!(running.step(), None);
    assert!(running.guide.is_tour_completed("library-tour"));
}

#[test]
fn the_palette_and_menus_count_as_doing_it() {
    let running = launch_ready(1280.0, 800.0);
    running.keys(&[Key::Control], "k");
    running.keys(&[], "toggle theme");
    running.keys(&[], &String::from(char::from(Key::Return)));
    assert!(running.app.dark.get(), "the palette ran the action");
    assert!(running.guide.is_checklist_completed("switch-theme"));
}

#[test]
fn help_describes_the_panel_in_use() {
    let running = launch_ready(1280.0, 800.0);
    for (anchor, title) in [
        ("panel-objects", "Objects"),
        ("panel-inspector", "Inspector"),
        ("panel-view-2d", "2D Plan"),
        ("panel-library", "Library"),
    ] {
        running.work_in("main", anchor);
        running.keys(&[], "?");
        let view = running.guide.view();
        assert!(view.help_open);
        assert_eq!(view.help_title, title);
        assert!(running.shows(&format!("Help: {title}")));
        running.keys(&[], "?");
        assert!(!running.guide.view().help_open);
    }
}

#[test]
fn a_role_selects_its_layout_and_show_everything_puts_it_back() {
    let running = launch(1280.0, 800.0);
    let dock = running.app.windows.borrow()[0].hosted.dock.clone();
    let before = dock.layout();
    running.click("Reviewer");
    let review = dock.layout();
    assert_ne!(review, before);
    assert!(
        dock.panel_window_rect("library").is_none(),
        "Library is a tab behind"
    );
    assert_eq!(panel_ids(&review).len(), 6, "every panel stays reachable");
    running.guide_event("show-everything", "true");
    assert_eq!(dock.layout(), before);
}

#[test]
fn a_tour_brings_a_hidden_panel_forward() {
    let running = launch(1280.0, 800.0);
    running.click("Reviewer");
    running.click("Skip");
    running.guide_event("start-tour", "inspector-tour");
    let view = running.guide.view().spotlight;
    assert_eq!(view.step_id, "insp-seam");
    assert!(view.target_visible, "the Inspector tab came to the front");
}

#[test]
fn a_step_whose_control_goes_away_is_skipped() {
    let running = launch_ready(1280.0, 800.0);
    running.guide_event("start-tour", "inspector-tour");
    assert_eq!(running.step().as_deref(), Some("insp-seam"));
    // View-only removes the field the step points at.
    running.app.edit_project(|project| project.read_only = true);
    running.settle();
    running.wait(std::time::Duration::from_millis(700));
    running.wait(std::time::Duration::from_millis(200));
    assert_eq!(running.step().as_deref(), Some("insp-check"));
}

#[test]
fn a_tour_follows_its_panel_into_another_window() {
    let running = launch_ready(1280.0, 800.0);
    let other = running.host.detach("main", "inspector", None).unwrap();
    running
        .window(&other)
        .window()
        .set_size(slint::LogicalSize::new(840.0, 540.0));
    running.settle();
    assert!(
        running.find_in(&other, "Skip").is_none(),
        "the welcome dialog belongs to one window"
    );

    running.guide_event("start-tour", "inspector-tour");
    let view = running.guide.view().spotlight;
    assert_eq!(view.window_id, other);
    assert!(running.find_in("main", "Close tour").is_none());
    let card = running.rect_in(&other, &view.title);
    assert!(
        card.right() <= 840.0 && card.bottom() <= 540.0,
        "placed for its own window"
    );
    running.click_in(&other, "Next");
    running.click_in(&other, "Checked & continue");
    assert!(running.guide.is_tour_completed("inspector-tour"));

    // `?` there describes the panel there, and shows there only.
    running.keys_in(&other, &[], "?");
    assert_eq!(running.guide.view().help_title, "Inspector");
    assert!(running.find_in(&other, "Help: Inspector").is_some());
    assert!(running.find_in("main", "Help: Inspector").is_none());

    // Actions run there count too.
    running.keys_in(&other, &[Key::Control, Key::Shift], "L");
    assert!(running.guide.is_checklist_completed("switch-theme"));

    // Closed: the panel returns and the guide forgets the window.
    running.host.return_to_main(&other).unwrap();
    running.settle();
    assert_eq!(running.guide.window_ids(), ["main"]);
    running.guide_event("start-tour", "inspector-tour");
    let view = running.guide.view().spotlight;
    assert_eq!(
        (view.window_id.as_str(), view.target_visible),
        ("main", true)
    );
}

#[test]
fn a_tour_waits_behind_help_and_the_hub_and_follows_the_arrow_keys() {
    let running = launch_ready(1280.0, 800.0);
    running.guide_event("start-tour", "library-tour");
    let close = |running: &support::Running| running.find_in("main", "Close tour").is_some();
    assert!(close(&running));
    running.guide_event("open-help", "");
    assert!(!close(&running), "the card would cover the drawer");
    running.escape();
    assert!(
        !running.guide.view().help_open,
        "Escape closes what is on top"
    );
    assert_eq!(
        running.step().as_deref(),
        Some("lib-primary"),
        "and keeps the tour"
    );
    running.guide_event("open-hub", "");
    assert!(!close(&running));
    running.escape();
    assert!(close(&running));

    running.keys(&[], &slint::SharedString::from(Key::RightArrow));
    assert_eq!(running.step().as_deref(), Some("lib-name"));
    running.keys(&[], &slint::SharedString::from(Key::LeftArrow));
    assert_eq!(running.step().as_deref(), Some("lib-primary"));
    running.escape();
    assert_eq!(running.step(), None);
}

#[test]
fn shortcuts_still_work_after_a_guide_surface_that_had_the_keyboard_closes() {
    let running = launch_ready(1280.0, 800.0);
    running.keys(&[], "?");
    running.click("Open Guide Hub");
    assert!(
        !running.guide.view().help_open,
        "the hub replaces the drawer"
    );
    running.click("Tasks");
    running.click("Reviewer");
    running.escape();
    assert!(!running.guide.view().hub_open);
    running.keys(&[], "?");
    assert!(running.guide.view().help_open, "after the hub");
    running.click("COMMON TASKS");
    running.escape();
    assert!(!running.guide.view().help_open);
    running.keys(&[], "?");
    assert!(running.guide.view().help_open, "after the drawer");
    running.escape();

    running.guide_event("start-tour", "library-tour");
    running.click("Primary action");
    running.escape();
    assert_eq!(running.step(), None);
    running.keys(&[], "?");
    assert!(running.guide.view().help_open, "after a tour card");
}

#[test]
fn a_tab_dragged_with_the_pointer_lands_where_it_is_dropped() {
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    let running = launch_ready(1280.0, 800.0);
    let dock = running.app.windows.borrow()[0].hosted.dock.clone();
    let window = running.window("main");
    let button = PointerEventButton::Left;
    let drag = |label: &str, to: (f32, f32)| {
        let tab = running.rect_in("main", label);
        let from = (tab.x + tab.w / 2.0, tab.y + tab.h / 2.0);
        let at = |t: f32| {
            LogicalPosition::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
        };
        window
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position: at(0.0) });
        window.window().dispatch_event(WindowEvent::PointerPressed {
            position: at(0.0),
            button,
        });
        for step in 1..=8 {
            window.window().dispatch_event(WindowEvent::PointerMoved {
                position: at(step as f32 / 8.0),
            });
            running.settle();
        }
        window
            .window()
            .dispatch_event(WindowEvent::PointerReleased {
                position: at(1.0),
                button,
            });
        running.settle();
    };
    let before = dock.layout();
    drag("Objects", (620.0, 380.0));
    assert_ne!(dock.layout(), before, "dropped inside");
    drag("Inspector", (1400.0, 300.0));
    assert_eq!(
        running.host.window_ids().len(),
        2,
        "dropped outside: a window of its own"
    );
}

#[test]
fn practice_blocks_jobs_everywhere_and_restores_everything() {
    let running = launch_ready(1280.0, 800.0);
    let window = running.window("main");
    let dock = running.app.windows.borrow()[0].hosted.dock.clone();
    let commands = running.app.windows.borrow()[0].commands.clone();
    let (edits, project, layout) = (
        WindowEdits::read(&window),
        running.app.project.borrow().clone(),
        dock.layout(),
    );

    // Started the way a person does: from the Inspector's own help.
    running.guide_event("set-active-panel", "inspector");
    running.keys(&[], "?");
    running.click("Guide");
    assert!(
        running.guide.is_practice_active(),
        "help starts the lesson in practice"
    );

    // The app's own button, the menu's catalogue and a blocked delete.
    running.click("Export…");
    assert!(
        !window.get_export_open(),
        "the button must not start the job"
    );
    assert!(
        running
            .guide
            .view()
            .practice_banner
            .contains("off during practice")
    );
    assert!(!commands.invoke("file.export"));
    running.click("Delete…");
    assert!(!window.get_delete_open());

    // Real edits, of every kind.
    running.click("Seam allowance");
    running.keys(&[Key::Control], "a");
    running.keys(&[], "25");
    assert_eq!(window.get_seam_allowance(), "25");
    running.click("Mirror");
    assert!(window.get_mirror());
    running.keys(&[Key::Control, Key::Shift], "L");
    assert!(running.app.dark.get());
    assert!(commands.invoke("file.new"));
    assert!(running.app.project.borrow().pieces.is_empty());
    running.host.detach("main", "objects", None).unwrap();
    running.settle();
    dock.activate("library").unwrap();

    running.click("Exit practice & restore");
    assert!(!running.guide.is_practice_active());
    assert_eq!(WindowEdits::read(&window), edits);
    assert_eq!(*running.app.project.borrow(), project);
    assert_eq!(dock.layout(), layout);
    assert!(!running.app.dark.get());
    assert_eq!(running.host.window_ids(), ["main"]);

    // And the job works again.
    running.click("Export…");
    assert!(window.get_export_open());
}

#[test]
fn each_empty_state_says_why_and_its_button_fixes_it() {
    let running = launch_ready(1280.0, 800.0);
    let window = running.window("main");
    let manifest = guide_manifest();
    let title = |panel, kind| {
        let state = manifest.empty_state(kind, Some(panel));
        state.title.resolve("en").to_owned()
    };
    let not_configured = title("objects", EmptyStateKind::NotConfigured);
    let no_data = title("objects", EmptyStateKind::NoDataYet);
    let filtered = title("objects", EmptyStateKind::FilteredEmpty);
    let limited = title("inspector", EmptyStateKind::PermissionLimited);
    for state in [&not_configured, &no_data, &filtered, &limited] {
        assert!(!running.shows(state), "{state} on a fresh launch");
    }
    let commands = running.app.windows.borrow()[0].commands.clone();

    commands.invoke("library.disconnect");
    running.settle();
    assert!(running.shows(&not_configured));
    running.click("Connect library");
    assert!(!running.shows(&not_configured));

    running.keys(&[Key::Control], "n");
    assert!(running.shows(&no_data));
    running.click("Add starter pieces");
    assert!(!running.shows(&no_data));
    assert_eq!(running.app.project.borrow().pieces.len(), 4);

    window.set_object_filter("zzz".into());
    running.settle();
    assert!(running.shows(&filtered));
    running.click("Clear filter");
    assert!(!running.shows(&filtered));
    assert_eq!(window.get_object_filter(), "");

    commands.invoke("access.view-only");
    running.settle();
    assert!(running.shows(&limited));
    running.click("Request edit access");
    assert!(!running.shows(&limited));
}

#[test]
fn the_layouts_beacon_goes_once_layouts_are_used() {
    let running = launch_ready(1280.0, 800.0);
    assert!(running.shows("Tip: Dock & save layouts"));
    running.click("Layouts");
    assert!(!running.shows("Tip: Dock & save layouts"));
}

#[test]
fn stored_progress_holds_no_content() {
    let running = launch_ready(1280.0, 800.0);
    running
        .window("main")
        .set_project_name("secret-client".into());
    running.guide.record_event("opened secret-client.svg");
    running.guide_event("search-changed", "secret-client");
    running.keys(&[Key::Control, Key::Shift], "L");
    let mut seen = 0;
    let mut dirs = vec![running.dir.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(!text.contains("secret-client"), "{}", path.display());
                seen += 1;
            }
        }
    }
    assert!(seen > 0, "progress was stored");
}
