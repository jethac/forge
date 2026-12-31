//! "Tours are tests": validates `examples/slint-shell/guide-manifest.json`
//! against every registered panel, action, layout, anchor, and fresh-launch
//! first-step visibility/naming rule, and executes every tour headlessly.

use std::collections::BTreeSet;

use jethac_forge_slint::guide::{
    AnchorRect, CoverageEnv, GuideManifest, MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH, TourSimEnv,
    check_coverage, run_tour_headless,
};

fn load_manifest() -> GuideManifest {
    let raw = include_str!("../guide-manifest.json");
    GuideManifest::from_json_str(raw).expect("examples/slint-shell/guide-manifest.json must be valid")
}

/// Anchors as laid out on a fresh launch at the smallest supported shell size (`840x540`).
fn fresh_launch_anchors() -> Vec<AnchorRect> {
    let entries = [
        ("command-palette", 590.0, 6.0, 170.0, 26.0, "Search commands"),
        ("help-trigger", 768.0, 6.0, 28.0, 26.0, "Help"),
        ("settings", 802.0, 6.0, 28.0, 26.0, "Workspace settings"),
        ("dock-layouts", 8.0, 42.0, 84.0, 24.0, "Layouts"),
        ("panel-library", 8.0, 72.0, 190.0, 300.0, "Library"),
        ("btn-primary", 18.0, 110.0, 80.0, 26.0, "Primary"),
        ("field-project-name", 18.0, 190.0, 170.0, 44.0, "Project name"),
        ("panel-view-3d", 204.0, 72.0, 250.0, 300.0, "3D view"),
        ("panel-view-2d", 460.0, 72.0, 190.0, 300.0, "2D plan"),
        ("panel-objects", 656.0, 72.0, 176.0, 140.0, "Objects"),
        ("panel-inspector", 656.0, 220.0, 176.0, 152.0, "Inspector"),
        ("field-seam-allowance", 666.0, 265.0, 156.0, 44.0, "Seam allowance"),
        ("panel-bottom", 8.0, 380.0, 824.0, 130.0, "Activity"),
        ("btn-export", 18.0, 416.0, 82.0, 28.0, "Export…"),
        ("btn-delete", 108.0, 416.0, 82.0, 28.0, "Delete…"),
        ("btn-palette", 320.0, 416.0, 130.0, 28.0, "Command palette"),
        ("btn-theme", 458.0, 416.0, 108.0, 28.0, "Toggle theme"),
    ];
    entries
        .into_iter()
        .map(|(id, x, y, width, height, label)| AnchorRect {
            anchor_id: id.into(),
            window_id: "main".into(),
            x,
            y,
            width,
            height,
            visible: true,
            named: true,
            label: label.into(),
        })
        .collect()
}

fn coverage_env() -> CoverageEnv {
    let fresh = fresh_launch_anchors();
    CoverageEnv {
        anchor_ids: fresh.iter().map(|a| a.anchor_id.clone()).collect(),
        action_ids: [
            "file.new",
            "file.open",
            "file.export",
            "file.print",
            "edit.undo",
            "view.theme",
            "workspace.settings",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        panel_ids: [
            "library",
            "view-3d",
            "view-2d",
            "objects",
            "inspector",
            "bottom",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        layout_ids: BTreeSet::from(["default".to_owned()]),
        fresh_launch_anchors: fresh,
    }
}

struct ExampleSim {
    anchors: Vec<AnchorRect>,
}

impl TourSimEnv for ExampleSim {
    fn ensure_anchor(&mut self, anchor_id: &str) -> Option<AnchorRect> {
        self.anchors
            .iter()
            .find(|a| a.anchor_id == anchor_id)
            .cloned()
    }

    fn perform_action(&mut self, _action_id: &str) -> Vec<String> {
        Vec::new()
    }

    fn window_size(&self) -> (f32, f32) {
        (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT)
    }
}

#[test]
fn manifest_passes_full_coverage_gate() {
    let manifest = load_manifest();
    let report = check_coverage(&manifest, &coverage_env());
    assert!(
        report.is_ok(),
        "guide coverage gate failed: {:?}",
        report.errors
    );
    for panel_id in [
        "library",
        "view-3d",
        "view-2d",
        "objects",
        "inspector",
        "bottom",
    ] {
        let help = manifest
            .panel(panel_id)
            .unwrap_or_else(|| panic!("missing contextual help for panel '{panel_id}'"));
        assert!(
            !help.tour_ids.is_empty(),
            "panel '{panel_id}' must reference at least one tour"
        );
    }
}

#[test]
fn every_tour_runs_headlessly_without_covering_subject() {
    let manifest = load_manifest();
    let anchors = fresh_launch_anchors();
    for tour in &manifest.tours {
        let mut sim = ExampleSim {
            anchors: anchors.clone(),
        };
        let report = run_tour_headless(&manifest, &tour.id, &mut sim)
            .unwrap_or_else(|err| panic!("tour '{}' failed to start: {err}", tour.id));
        assert!(
            report.is_ok(),
            "tour '{}' failed headless run: completed={}, failures={:?}",
            tour.id,
            report.completed,
            report.failures
        );
        for trace in &report.steps {
            if let Some(placement) = &trace.placement {
                assert!(
                    !placement.overlaps_target,
                    "tour '{}' step '{}' covered its target at {}x{}: {:?}",
                    tour.id, trace.step_id, MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT, placement
                );
            }
        }
    }
}
