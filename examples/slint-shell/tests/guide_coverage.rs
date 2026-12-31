//! "Tours are tests": the guide manifest checked against the running example.
//!
//! Nothing here lists anchors, positions, panels or actions. They come from
//! the launched application, so renaming a control in `ui/app.slint`, an action
//! or a panel fails the build, and every tour is carried out with real input.

mod support;

use jethac_forge_slint::guide::{
    CoverageEnv, CoverageError, MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH, Rect, StepKind, check_coverage,
};
use slint::platform::Key;
use slint_shell_example::{APP_EVENTS, PANELS, guide_manifest};
use support::{Running, launch, launch_ready};

fn live_env(running: &Running) -> CoverageEnv {
    let commands = running.app.windows.borrow()[0].commands.clone();
    CoverageEnv::from_live(&running.guide, &commands, APP_EVENTS)
}

#[test]
fn manifest_matches_the_running_application() {
    for (width, height) in [(1280.0, 800.0), (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT)] {
        std::thread::spawn(move || {
            let running = launch(width, height);
            let report = check_coverage(&guide_manifest(), &live_env(&running));
            let errors: Vec<String> = report.errors.iter().map(ToString::to_string).collect();
            assert!(
                errors.is_empty(),
                "at {width}x{height}:\n{}",
                errors.join("\n")
            );
        })
        .join()
        .unwrap();
    }
}

#[test]
fn every_panel_has_help_and_a_tour() {
    let manifest = guide_manifest();
    for (panel, _, _) in PANELS {
        let help = manifest
            .panel(panel)
            .unwrap_or_else(|| panic!("no help for panel '{panel}'"));
        assert!(!help.tour_ids.is_empty(), "panel '{panel}' has no tour");
    }
}

#[test]
fn unrecorded_events_and_renamed_controls_are_reported() {
    let running = launch(1280.0, 800.0);
    let mut env = live_env(&running);
    env.event_ids.clear();
    env.anchor_ids.remove("btn-export");
    let report = check_coverage(&guide_manifest(), &env);
    let has = |wanted: &dyn Fn(&CoverageError) -> bool| report.errors.iter().any(wanted);
    assert!(has(
        &|e| matches!(e, CoverageError::MissingEvent { event_id, .. } if event_id == "app.exported")
    ));
    assert!(has(
        &|e| matches!(e, CoverageError::MissingAnchor { anchor_id, .. } if anchor_id == "btn-export")
    ));
}

/// Does what an action step asks, with the pointer or the keyboard.
fn perform(running: &Running, waits_for: &str) {
    match waits_for {
        "view.theme" => running.click("Toggle theme"),
        "app.exported" => {
            running.click("Export…");
            running.click("Export");
        }
        "shell.palette_opened" => {
            running.keys(&[Key::Control], "k");
            running.escape();
        }
        "shell.help_opened" => running.keys(&[], "?"),
        "shell.layouts_opened" => running.click("Layouts"),
        other => panic!("teach this test to perform '{other}'"),
    }
}

#[test]
fn every_tour_completes_with_real_input_and_never_covers_its_subject() {
    let tours = guide_manifest().tours;
    std::thread::scope(|scope| {
        for tour in &tours {
            scope.spawn(move || {
                let running = launch_ready(MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT);
                running.guide_event("start-tour", &tour.id);
                for step in &tour.steps {
                    let at = format!("{}/{}", tour.id, step.id);
                    assert_eq!(running.step().as_deref(), Some(step.id.as_str()), "at {at}");
                    let view = running.guide.view().spotlight;
                    assert!(view.target_visible, "{at}: the target is not visible");
                    let target = Rect {
                        x: view.target_x,
                        y: view.target_y,
                        w: view.target_w,
                        h: view.target_h,
                    };
                    // The card as laid out, not as planned.
                    let card = running.card("main", &view.title);
                    assert!(
                        !card.intersects(&target),
                        "{at}: {card:?} covers {target:?}"
                    );
                    assert!(
                        card.x >= 0.0
                            && card.y >= 0.0
                            && card.right() <= MIN_SHELL_WIDTH
                            && card.bottom() <= MIN_SHELL_HEIGHT,
                        "{at}: {card:?} leaves the window"
                    );
                    match step.kind {
                        StepKind::Info if view.step_index + 1 == view.step_count => {
                            running.click("Done");
                        }
                        StepKind::Info => running.click("Next"),
                        StepKind::Check => running.click("Checked & continue"),
                        StepKind::Action => perform(
                            &running,
                            step.advance_on_action
                                .as_deref()
                                .or(step.advance_on_event.as_deref())
                                .expect("an action step waits for something"),
                        ),
                    }
                }
                assert_eq!(running.step(), None, "{} is still running", tour.id);
                assert!(
                    running.guide.is_tour_completed(&tour.id),
                    "{} did not complete",
                    tour.id
                );
            });
        }
    });
}
