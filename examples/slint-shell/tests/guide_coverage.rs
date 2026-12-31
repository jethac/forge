//! "Tours are tests": the guide manifest checked against the running example.
//!
//! Nothing here lists anchors, positions, panels or actions. They come from
//! the launched application, so renaming a control in `ui/app.slint`, an action
//! or a panel fails the build, and every tour is carried out with real input.

mod support;

use jethac_forge_slint::guide::{
    CoverageEnv, CoverageError, CoverageRequirements, EmptyStateKind, MIN_SHELL_HEIGHT,
    MIN_SHELL_WIDTH, check_coverage, check_coverage_with,
};
use jethac_forge_slint::testing::run_tour;
use slint_shell_example::{APP_EVENTS, JOURNEYS, PANELS, fixtures, guide_manifest};
use support::{Running, launch};

fn live_env(running: &Running) -> CoverageEnv {
    let commands = running.app.windows.borrow()[0].commands.clone();
    CoverageEnv::from_live(&running.guide, &commands, APP_EVENTS)
}

/// What the example asks of its guide: a tour for every journey, a reason for
/// every way the Objects and Inspector panels can be empty, and start states
/// that exist.
fn requirements() -> CoverageRequirements {
    CoverageRequirements::new()
        .journeys(JOURNEYS)
        .surface(
            "objects",
            [
                EmptyStateKind::NotConfigured,
                EmptyStateKind::NoDataYet,
                EmptyStateKind::FilteredEmpty,
            ],
        )
        .surface("inspector", [EmptyStateKind::PermissionLimited])
        .fixture_states(fixtures::registry().names())
}

#[test]
fn manifest_matches_the_running_application() {
    for (width, height) in [(1280.0, 800.0), (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT)] {
        std::thread::spawn(move || {
            let running = launch(width, height);
            let report =
                check_coverage_with(&guide_manifest(), &live_env(&running), &requirements());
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

/// Unattended, from the manifest alone: `start_state` is a fixture state and
/// `input` is what a person would do. The runner checks that every step's
/// target shows and that the laid-out card neither covers it nor leaves the
/// smallest window.
#[test]
fn every_tour_completes_with_real_input_and_never_covers_its_subject() {
    let manifest = guide_manifest();
    std::thread::scope(|scope| {
        for tour in &manifest.tours {
            let manifest = &manifest;
            scope.spawn(move || {
                let report = run_tour(
                    &fixtures::registry(),
                    manifest,
                    &tour.id,
                    (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT),
                    |env| fixtures::open(env, None, false),
                );
                assert!(report.is_ok(), "{report}");
                let steps: Vec<&str> = tour.steps.iter().map(|step| step.id.as_str()).collect();
                assert_eq!(report.steps, steps, "{} skipped a step", tour.id);
            });
        }
    });
}
