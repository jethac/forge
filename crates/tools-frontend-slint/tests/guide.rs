//! Comprehensive integration tests for the pure-Rust Guide Kit engine.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use jethac_forge_slint::commands::ActionGate;
use jethac_forge_slint::guide::{
    ActionProblem, AnchorRect, AnchorRegistry, BeaconSpec, CardSide, ChecklistItemSpec,
    ChecklistKind, CoverageEnv, CoverageError, CoverageRequirements, DEFAULT_CARD_HEIGHT,
    DEFAULT_CARD_WIDTH, DEFAULT_GAP, DEFAULT_MARGIN, EmptyStateKind, EmptyStateSpec, EmptyStates,
    GUIDE_PREF_KEYS, GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION, GUIDE_SCHEMA_VERSION,
    GuideController, GuideManifest, GuideSink, GuideView, LiveTourReport, LocalizedText,
    MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH, NoopGuideSink, PanelHelpSpec, PanelTaskSpec, PracticeHook,
    Rect, RoleSpec, ShortcutSpec, StepKind, TopicSpec, TourDriver, TourFailure, TourInputSpec,
    TourRunReport, TourSimEnv, TourSpec, TourStepSpec, WelcomeSpec, center_card, check_coverage,
    check_coverage_with, load_guide_progress, place_card, place_card_default, reset_guide,
    run_tour_headless, run_tour_live, save_guide_progress, search_manifest,
};
use jethac_forge_slint::preferences::{MemoryPreferenceStore, PreferenceStore, PreferenceValues};
use jethac_forge_slint::{Action, Commands};

fn anchor(
    window_id: &str,
    anchor_id: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
) -> AnchorRect {
    AnchorRect {
        anchor_id: anchor_id.to_owned(),
        window_id: window_id.to_owned(),
        x,
        y,
        width: w,
        height: h,
        visible: true,
        named: !label.is_empty(),
        label: label.to_owned(),
    }
}

fn sample_empty_states() -> EmptyStates {
    EmptyStates {
        not_configured: EmptyStateSpec {
            title: LocalizedText::from_en("Connect an output folder"),
            description: LocalizedText::from_en("Choose where exported files are saved."),
            primary_label: Some(LocalizedText::from_en("Choose folder")),
            primary_action_id: Some("settings.choose_output".to_owned()),
            secondary_label: None,
            secondary_action_id: None,
            guide_topic_id: Some("topic-empty-export".to_owned()),
        },
        no_data_yet: EmptyStateSpec {
            title: LocalizedText::from_en("Nothing in this project yet"),
            description: LocalizedText::from_en("Add your first piece to get started."),
            primary_label: Some(LocalizedText::from_en("Add piece")),
            primary_action_id: Some("piece.add".to_owned()),
            secondary_label: None,
            secondary_action_id: None,
            guide_topic_id: None,
        },
        filtered_empty: EmptyStateSpec {
            title: LocalizedText::from_en("No matching items"),
            description: LocalizedText::from_en("Try clearing the active filter."),
            primary_label: Some(LocalizedText::from_en("Clear filter")),
            primary_action_id: Some("filter.clear".to_owned()),
            secondary_label: None,
            secondary_action_id: None,
            guide_topic_id: None,
        },
        permission_limited: EmptyStateSpec {
            title: LocalizedText::from_en("Read-only workspace"),
            description: LocalizedText::from_en("You do not have permission to edit here."),
            primary_label: Some(LocalizedText::from_en("Request access")),
            primary_action_id: Some("workspace.request_access".to_owned()),
            secondary_label: None,
            secondary_action_id: None,
            guide_topic_id: Some("topic-lost-panel".to_owned()),
        },
    }
}

fn sample_manifest() -> GuideManifest {
    GuideManifest {
        schema_version: GUIDE_SCHEMA_VERSION,
        app_id: "forge-demo".to_owned(),
        app_name: LocalizedText::from_en("Forge Demo").with("fr", "Forge Démo"),
        default_locale: "en".to_owned(),
        welcome: WelcomeSpec {
            title: LocalizedText::from_en("Welcome to Forge"),
            body: LocalizedText::from_en("Pick a focus to tailor your layout and tasks."),
            default_role_id: Some("designer".to_owned()),
        },
        roles: vec![
            RoleSpec {
                id: "designer".to_owned(),
                label: LocalizedText::from_en("Designer"),
                description: LocalizedText::from_en("Draft and preview pieces."),
                layout_id: "layout-design".to_owned(),
                primary_panels: vec!["panel-canvas".to_owned(), "panel-inspector".to_owned()],
                welcome_tour_id: Some("tour-first-piece".to_owned()),
            },
            RoleSpec {
                id: "reviewer".to_owned(),
                label: LocalizedText::from_en("Reviewer"),
                description: LocalizedText::from_en("Inspect exports and check errors."),
                layout_id: "layout-review".to_owned(),
                primary_panels: vec!["panel-inspector".to_owned()],
                welcome_tour_id: None,
            },
        ],
        global_shortcuts: vec![ShortcutSpec {
            keys: "?".to_owned(),
            description: LocalizedText::from_en("Toggle contextual help"),
        }],
        panels: vec![
            PanelHelpSpec {
                id: "panel-canvas".to_owned(),
                title: LocalizedText::from_en("Canvas").with("fr", "Canevas"),
                purpose: LocalizedText::from_en("Arrange and inspect your work."),
                common_tasks: vec![PanelTaskSpec {
                    label: LocalizedText::from_en("Add a new piece"),
                    action_id: Some("piece.add".to_owned()),
                    tour_id: Some("tour-first-piece".to_owned()),
                    anchor_id: Some("btn-add".to_owned()),
                    terms: vec!["create shape".to_owned(), "new part".to_owned()],
                }],
                shortcuts: vec![ShortcutSpec {
                    keys: "Ctrl+N".to_owned(),
                    description: LocalizedText::from_en("Add piece"),
                }],
                tour_ids: vec!["tour-first-piece".to_owned()],
                empty_states: [(
                    EmptyStateKind::NoDataYet,
                    EmptyStateSpec {
                        title: LocalizedText::from_en("Canvas is empty"),
                        description: LocalizedText::from_en("Drop a template or click Add."),
                        primary_label: Some(LocalizedText::from_en("Add piece")),
                        primary_action_id: Some("piece.add".to_owned()),
                        secondary_label: None,
                        secondary_action_id: None,
                        guide_topic_id: None,
                    },
                )]
                .into_iter()
                .collect(),
            },
            PanelHelpSpec {
                id: "panel-inspector".to_owned(),
                title: LocalizedText::from_en("Inspector"),
                purpose: LocalizedText::from_en("Adjust dimensions and export settings."),
                common_tasks: vec![],
                shortcuts: vec![],
                tour_ids: vec![],
                empty_states: Default::default(),
            },
        ],
        checklist: vec![
            ChecklistItemSpec {
                id: "chk-add".to_owned(),
                role_ids: vec!["designer".to_owned()],
                kind: ChecklistKind::Try,
                title: LocalizedText::from_en("Add your first piece"),
                summary: LocalizedText::from_en("Use the Add button to place a starter piece."),
                action_id: Some("piece.add".to_owned()),
                tour_id: Some("tour-first-piece".to_owned()),
                panel_id: Some("panel-canvas".to_owned()),
                complete_on_action: None,
                complete_on_event: Some("event.piece_added".to_owned()),
                complete_on_panel: None,
            },
            ChecklistItemSpec {
                id: "chk-visit-inspector".to_owned(),
                role_ids: vec!["designer".to_owned(), "reviewer".to_owned()],
                kind: ChecklistKind::Learn,
                title: LocalizedText::from_en("Open the Inspector"),
                summary: LocalizedText::from_en("View properties for the selected piece."),
                action_id: None,
                tour_id: None,
                panel_id: Some("panel-inspector".to_owned()),
                complete_on_action: None,
                complete_on_event: None,
                complete_on_panel: Some("panel-inspector".to_owned()),
            },
            ChecklistItemSpec {
                id: "chk-manual".to_owned(),
                role_ids: vec![],
                kind: ChecklistKind::Check,
                title: LocalizedText::from_en("Read safety notes"),
                summary: LocalizedText::from_en("Confirm you reviewed export checks."),
                action_id: None,
                tour_id: None,
                panel_id: None,
                complete_on_action: None,
                complete_on_event: None,
                complete_on_panel: None,
            },
        ],
        tours: vec![TourSpec {
            id: "tour-first-piece".to_owned(),
            role_ids: vec!["designer".to_owned()],
            title: LocalizedText::from_en("First piece walkthrough"),
            description: LocalizedText::from_en("Add, check, and export a starter piece."),
            practice_allowed: true,
            journey_id: None,
            start_state: None,
            steps: vec![
                TourStepSpec {
                    id: "step-intro".to_owned(),
                    kind: StepKind::Info,
                    anchor_id: Some("btn-add".to_owned()),
                    panel_id: Some("panel-canvas".to_owned()),
                    title: LocalizedText::from_en("Start here"),
                    body: LocalizedText::from_en("This button creates your first piece."),
                    terms: vec!["begin".to_owned(), "start".to_owned()],
                    action_prompt: None,
                    check_prompt: None,
                    advance_on_action: None,
                    advance_on_event: None,
                    skip_if_unmounted: true,
                    expected_event: None,
                    input: vec![],
                },
                TourStepSpec {
                    id: "step-add".to_owned(),
                    kind: StepKind::Action,
                    anchor_id: Some("btn-add".to_owned()),
                    panel_id: Some("panel-canvas".to_owned()),
                    title: LocalizedText::from_en("Add a piece"),
                    body: LocalizedText::from_en("Click Add to insert a starter shape."),
                    terms: vec!["insert".to_owned(), "new piece".to_owned()],
                    action_prompt: Some(LocalizedText::from_en("Click Add")),
                    check_prompt: None,
                    advance_on_action: Some("piece.add".to_owned()),
                    advance_on_event: Some("event.piece_added".to_owned()),
                    skip_if_unmounted: true,
                    expected_event: Some("event.piece_added".to_owned()),
                    input: vec![],
                },
                TourStepSpec {
                    id: "step-optional".to_owned(),
                    kind: StepKind::Info,
                    anchor_id: Some("opt-hidden-widget".to_owned()),
                    panel_id: Some("panel-inspector".to_owned()),
                    title: LocalizedText::from_en("Optional widget"),
                    body: LocalizedText::from_en("Only shown when advanced tools are open."),
                    terms: vec![],
                    action_prompt: None,
                    check_prompt: None,
                    advance_on_action: None,
                    advance_on_event: None,
                    skip_if_unmounted: true,
                    expected_event: None,
                    input: vec![],
                },
                TourStepSpec {
                    id: "step-check".to_owned(),
                    kind: StepKind::Check,
                    anchor_id: Some("btn-export".to_owned()),
                    panel_id: Some("panel-inspector".to_owned()),
                    title: LocalizedText::from_en("Check before exporting"),
                    body: LocalizedText::from_en("Verify dimensions are non-zero."),
                    terms: vec!["verify".to_owned(), "zero size".to_owned()],
                    action_prompt: None,
                    check_prompt: Some(LocalizedText::from_en(
                        "Confirm there are no open contour warnings before exporting.",
                    )),
                    advance_on_action: None,
                    advance_on_event: None,
                    skip_if_unmounted: true,
                    expected_event: None,
                    input: vec![],
                },
                TourStepSpec {
                    id: "step-export".to_owned(),
                    kind: StepKind::Action,
                    anchor_id: Some("btn-export".to_owned()),
                    panel_id: Some("panel-inspector".to_owned()),
                    title: LocalizedText::from_en("Export the piece"),
                    body: LocalizedText::from_en("Run export to produce the output file."),
                    terms: vec!["save output".to_owned(), "download".to_owned()],
                    action_prompt: Some(LocalizedText::from_en("Click Export")),
                    check_prompt: None,
                    advance_on_action: Some("piece.export".to_owned()),
                    advance_on_event: Some("event.exported".to_owned()),
                    skip_if_unmounted: true,
                    expected_event: Some("event.exported".to_owned()),
                    input: vec![],
                },
            ],
        }],
        topics: vec![
            TopicSpec {
                id: "topic-empty-export".to_owned(),
                question: LocalizedText::from_en("Why is the export empty?"),
                answer: LocalizedText::from_en("Add at least one closed piece before exporting."),
                terms: vec![
                    "blank output".to_owned(),
                    "missing file".to_owned(),
                    "export is empty".to_owned(),
                ],
                tour_id: Some("tour-first-piece".to_owned()),
                anchor_id: Some("btn-export".to_owned()),
                action_id: Some("piece.export".to_owned()),
                panel_ids: vec!["panel-inspector".to_owned()],
                role_ids: vec!["reviewer".to_owned()],
            },
            TopicSpec {
                id: "topic-lost-panel".to_owned(),
                question: LocalizedText::from_en("Where did this panel go?"),
                answer: LocalizedText::from_en("Reset the layout from the Layouts menu."),
                terms: vec![
                    "lost sidebar".to_owned(),
                    "panel disappeared".to_owned(),
                    "restore layout".to_owned(),
                ],
                tour_id: None,
                anchor_id: Some("dock-layouts".to_owned()),
                action_id: None,
                panel_ids: vec!["panel-canvas".to_owned()],
                role_ids: vec![],
            },
        ],
        beacons: vec![BeaconSpec {
            id: "beacon-layouts".to_owned(),
            anchor_id: "dock-layouts".to_owned(),
            panel_id: Some("panel-canvas".to_owned()),
            title: LocalizedText::from_en("Arrange panels"),
            body: LocalizedText::from_en("Drag tabs or switch saved layouts here."),
            action_label: Some(LocalizedText::from_en("Try tour")),
            action_id: None,
            tour_id: Some("tour-first-piece".to_owned()),
            show_when_event_missing: Some("event.layout_changed".to_owned()),
            show_on_first_run: true,
            role_ids: vec![],
        }],
        empty_states: sample_empty_states(),
    }
}

fn sample_env() -> CoverageEnv {
    CoverageEnv {
        anchor_ids: ["btn-add", "btn-export", "dock-layouts", "opt-hidden-widget"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        action_ids: [
            "piece.add",
            "piece.export",
            "settings.choose_output",
            "filter.clear",
            "workspace.request_access",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        event_ids: [
            "event.piece_added",
            "event.exported",
            "event.layout_changed",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        panel_ids: ["panel-canvas", "panel-inspector"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        layout_ids: ["layout-design", "layout-review"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        fresh_launch_anchors: vec![
            anchor("main", "btn-add", 40.0, 60.0, 96.0, 32.0, "Add piece"),
            anchor("main", "btn-export", 150.0, 60.0, 96.0, 32.0, "Export"),
            anchor("main", "dock-layouts", 720.0, 12.0, 92.0, 28.0, "Layouts"),
        ],
    }
}

struct RecordingSink {
    views: Rc<RefCell<Vec<GuideView>>>,
}

impl GuideSink for RecordingSink {
    fn publish(&self, view: &GuideView) {
        self.views.borrow_mut().push(view.clone());
    }
}

struct MockPracticeHook {
    allow_enter: Cell<bool>,
    entered: RefCell<Vec<String>>,
    exited: RefCell<Vec<String>>,
    blocked: BTreeSet<String>,
}

impl MockPracticeHook {
    fn new(blocked: &[&str]) -> Rc<Self> {
        Rc::new(Self {
            allow_enter: Cell::new(true),
            entered: RefCell::new(Vec::new()),
            exited: RefCell::new(Vec::new()),
            blocked: blocked.iter().map(|s| (*s).to_owned()).collect(),
        })
    }
}

impl PracticeHook for MockPracticeHook {
    fn enter_sandbox(&self, tour_id: &str) -> Result<(), String> {
        if !self.allow_enter.get() {
            return Err("sandbox busy".to_owned());
        }
        self.entered.borrow_mut().push(tour_id.to_owned());
        Ok(())
    }

    fn exit_sandbox_discard(&self, tour_id: &str) {
        self.exited.borrow_mut().push(tour_id.to_owned());
    }

    fn is_action_blocked(&self, action_id: &str) -> bool {
        self.blocked.contains(action_id)
    }
}

struct SimpleSim {
    win_size: (f32, f32),
    unmounted: BTreeSet<String>,
    missing_events: BTreeSet<String>,
    check_ok: bool,
}

impl TourSimEnv for SimpleSim {
    fn ensure_anchor(&mut self, anchor_id: &str) -> Option<AnchorRect> {
        if self.unmounted.contains(anchor_id) {
            return None;
        }
        let rect = match anchor_id {
            "btn-add" => anchor("main", "btn-add", 40.0, 60.0, 96.0, 32.0, "Add piece"),
            "btn-export" => anchor("main", "btn-export", 680.0, 440.0, 110.0, 36.0, "Export"),
            "opt-hidden-widget" => anchor(
                "main",
                "opt-hidden-widget",
                400.0,
                260.0,
                120.0,
                40.0,
                "Options",
            ),
            other => anchor("main", other, 100.0, 100.0, 80.0, 30.0, other),
        };
        Some(rect)
    }

    fn perform_action(&mut self, action_id: &str) -> Vec<String> {
        let ev = match action_id {
            "piece.add" => Some("event.piece_added"),
            "piece.export" => Some("event.exported"),
            _ => None,
        };
        ev.filter(|e| !self.missing_events.contains(*e))
            .map(|e| vec![e.to_owned()])
            .unwrap_or_default()
    }

    fn window_size(&self) -> (f32, f32) {
        self.win_size
    }

    fn check_confirm(&mut self, _step_id: &str) -> bool {
        self.check_ok
    }
}

#[test]
fn schema_file_is_valid_draft_2020_12_json() {
    let raw = include_str!("../../../schemas/guide/guide-manifest.schema.json");
    let schema: serde_json::Value =
        serde_json::from_str(raw).expect("schema JSON must parse cleanly");
    assert_eq!(
        schema.get("$schema").and_then(|v| v.as_str()),
        Some("https://json-schema.org/draft/2020-12/schema")
    );
    let required = schema
        .get("required")
        .and_then(|v| v.as_array())
        .expect("schema must have required fields");
    let names: BTreeSet<&str> = required.iter().filter_map(|v| v.as_str()).collect();
    for expected in [
        "schema_version",
        "app_id",
        "app_name",
        "default_locale",
        "welcome",
        "roles",
        "global_shortcuts",
        "panels",
        "checklist",
        "tours",
        "topics",
        "beacons",
        "empty_states",
    ] {
        assert!(
            names.contains(expected),
            "schema missing required '{expected}'"
        );
    }
    let defs = schema.get("$defs").and_then(|v| v.as_object()).unwrap();
    for def in [
        "localizedText",
        "roleSpec",
        "panelHelpSpec",
        "checklistItemSpec",
        "tourSpec",
        "tourStepSpec",
        "tourInputSpec",
        "topicSpec",
        "beaconSpec",
        "emptyStates",
    ] {
        assert!(defs.contains_key(def), "schema missing $defs.{def}");
    }
}

#[test]
fn manifest_json_roundtrip_and_strict_validation() {
    let manifest = sample_manifest();
    let json = serde_json::to_string_pretty(&manifest).unwrap();
    let loaded = GuideManifest::from_json_str(&json).expect("valid manifest must load");
    assert_eq!(loaded, manifest);

    // Wrong schema_version.
    let mut bad = manifest.clone();
    bad.schema_version = 99;
    assert!(bad.validate().is_err());

    // Duplicate role IDs + dangling welcome role.
    let mut bad = manifest.clone();
    bad.roles.push(bad.roles[0].clone());
    bad.welcome.default_role_id = Some("nope".to_owned());
    let errs = bad.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.message.contains("duplicate id")));
    assert!(errs.iter().any(|e| e.path == "welcome.default_role_id"));

    // Action step missing advance_on_action & advance_on_event, check step missing check_prompt.
    let mut bad = manifest.clone();
    bad.tours[0].steps[1].advance_on_action = None;
    bad.tours[0].steps[1].advance_on_event = None;
    bad.tours[0].steps[3].check_prompt = None;
    let errs = bad.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.message.contains("advance_on_action")));
    assert!(errs.iter().any(|e| e.message.contains("check_prompt")));

    // Empty state action_id without label + dangling topic ref.
    let mut bad = manifest.clone();
    bad.empty_states.no_data_yet.primary_label = None;
    bad.empty_states.no_data_yet.guide_topic_id = Some("missing-topic".to_owned());
    let errs = bad.validate().unwrap_err();
    assert!(errs.iter().any(|e| e.message.contains("primary_label")));
    assert!(errs.iter().any(|e| e.message.contains("missing-topic")));

    // Reject unknown fields via JSON loader.
    let mut value = serde_json::to_value(&manifest).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .insert("unexpected".into(), 1.into());
    assert!(GuideManifest::from_json_str(&value.to_string()).is_err());
}

#[test]
fn localization_resolution_fallback_chain() {
    let text = LocalizedText::new()
        .with("en", "Canvas")
        .with("fr", "Canevas")
        .with("de-AT", "Leinwand");
    assert_eq!(text.resolve("de-AT"), "Leinwand");
    assert_eq!(text.resolve("fr-CA"), "Canevas");
    assert_eq!(text.resolve("es"), "Canvas");

    let no_en = LocalizedText::new().with("ja", "キャンバス");
    assert_eq!(no_en.resolve("es"), "キャンバス");
    assert_eq!(LocalizedText::new().resolve("en"), "");
}

#[test]
fn anchor_registry_supports_multiple_windows() {
    let mut reg = AnchorRegistry::new();
    reg.register(anchor("main", "btn-add", 10.0, 20.0, 80.0, 30.0, "Add"));
    reg.register(anchor("main", "hidden", 10.0, 20.0, 80.0, 30.0, "Hidden"));
    let mut hidden = anchor("main", "hidden", 10.0, 20.0, 80.0, 30.0, "Hidden");
    hidden.visible = false;
    reg.register(hidden);
    reg.register(anchor(
        "aux",
        "btn-export",
        50.0,
        60.0,
        90.0,
        32.0,
        "Export",
    ));
    reg.register(anchor("aux", "unnamed", 10.0, 10.0, 40.0, 40.0, ""));

    assert_eq!(reg.len(), 4);
    assert_eq!(reg.get("aux", "btn-export").unwrap().x, 50.0);
    assert_eq!(reg.find_any("btn-export").unwrap().window_id, "aux");
    assert_eq!(
        reg.find_preferred("btn-export", "main").unwrap().window_id,
        "aux"
    );

    let visible_named: BTreeSet<&str> = reg
        .visible_named_anchors()
        .into_iter()
        .map(|a| a.anchor_id.as_str())
        .collect();
    assert_eq!(visible_named, BTreeSet::from(["btn-add", "btn-export"]));

    reg.unmount("main", "btn-add");
    assert!(reg.get("main", "btn-add").is_none());

    reg.clear_window("aux");
    assert!(reg.all_in_window("aux").is_empty());
    assert_eq!(reg.len(), 1);
}

#[test]
fn placement_never_covers_subject_at_supported_sizes() {
    let windows = [
        (1280.0, 800.0),
        (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT),
        (800.0, 600.0),
    ];
    let targets = [
        Rect {
            x: 20.0,
            y: 20.0,
            w: 120.0,
            h: 36.0,
        },
        Rect {
            x: 680.0,
            y: 20.0,
            w: 100.0,
            h: 36.0,
        },
        Rect {
            x: 20.0,
            y: 480.0,
            w: 160.0,
            h: 40.0,
        },
        Rect {
            x: 660.0,
            y: 470.0,
            w: 120.0,
            h: 40.0,
        },
        Rect {
            x: 220.0,
            y: 120.0,
            w: 380.0,
            h: 280.0,
        },
        Rect {
            x: 180.0,
            y: 40.0,
            w: 480.0,
            h: 450.0,
        }, // large center target at 840x540
    ];

    for (win_w, win_h) in windows {
        for target in targets {
            let placed = place_card(
                win_w,
                win_h,
                target,
                (DEFAULT_CARD_WIDTH, DEFAULT_CARD_HEIGHT),
                DEFAULT_MARGIN,
                DEFAULT_GAP,
            );
            assert!(
                !placed.overlaps_target,
                "card covered target {target:?} in {win_w}x{win_h}: {placed:?}"
            );
            assert!(
                !placed.rect().intersects(&target),
                "rect intersection detected for {target:?} in {win_w}x{win_h}"
            );
            assert!(placed.x >= 0.0 && placed.y >= 0.0);
            assert!(placed.x + placed.w <= win_w + 0.01);
            assert!(placed.y + placed.h <= win_h + 0.01);
        }
    }

    // Center fallback when target consumes entire window reports overlaps_target = true.
    let full = Rect {
        x: 0.0,
        y: 0.0,
        w: 840.0,
        h: 540.0,
    };
    let fallback = place_card_default(840.0, 540.0, full);
    assert!(fallback.overlaps_target);
    assert_eq!(fallback.side, CardSide::Center);

    let centered = center_card(840.0, 540.0, (340.0, 220.0), 16.0);
    assert_eq!(centered.side, CardSide::Center);
    assert!(!centered.overlaps_target);
    assert_eq!(centered.x, 250.0);
    assert_eq!(centered.y, 160.0);
}

#[test]
fn offline_search_ranks_terms_matches_high_and_is_deterministic() {
    let manifest = sample_manifest();
    let res = search_manifest(&manifest, "BLANK OUTPUT", "en", None);
    assert_eq!(
        res.topic_ids.first().map(String::as_str),
        Some("topic-empty-export")
    );
    assert_eq!(res.hits[0].id, "topic-empty-export");

    let lost = search_manifest(&manifest, "lost sidebar", "en", None);
    assert_eq!(
        lost.topic_ids.first().map(String::as_str),
        Some("topic-lost-panel")
    );

    // Multi-word task search matches panel task terms.
    let task_res = search_manifest(&manifest, "create shape", "en", Some("designer"));
    assert!(!task_res.panel_task_hits.is_empty());
    assert_eq!(
        task_res.panel_task_hits[0].anchor_id.as_deref(),
        Some("btn-add")
    );

    // Role boost does not hide global topics.
    let global = search_manifest(&manifest, "panel", "en", Some("reviewer"));
    assert!(global.topic_ids.contains(&"topic-lost-panel".to_owned()));

    // Empty query returns empty results.
    assert!(
        search_manifest(&manifest, "   ", "en", None)
            .hits
            .is_empty()
    );
}

#[test]
fn persistence_is_private_and_reset_preserves_unrelated_prefs() {
    let store = Arc::new(MemoryPreferenceStore::new());

    // Write unrelated namespace and unrelated key inside guide namespace.
    let theme_prefs = PreferenceValues::from([("dark".to_owned(), true.into())]);
    store.write("forge.theme", 1, &theme_prefs).unwrap();
    let mixed = PreferenceValues::from([("custom_app_flag".to_owned(), "keep-me".into())]);
    store
        .write(GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION, &mixed)
        .unwrap();

    let ctrl = GuideController::with_store(
        sample_manifest(),
        store.clone(),
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    ctrl.handle_event("select-role", "designer");
    ctrl.handle_event("dismiss-beacon", "beacon-layouts");
    ctrl.handle_event("search-changed", "secret-project-filename.dwg");
    ctrl.record_event("event.piece_added");

    // Inspect stored values directly: ONLY allowlisted keys + pre-existing unrelated key.
    let stored = store
        .read(GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION)
        .unwrap();
    let allowed: BTreeSet<&str> = GUIDE_PREF_KEYS.into_iter().collect();
    for key in stored.keys() {
        assert!(
            allowed.contains(key.as_str()) || key == "custom_app_flag",
            "unexpected persisted key: {key}"
        );
    }
    let dumped = serde_json::to_string(&stored).unwrap();
    assert!(
        !dumped.contains("secret-project-filename.dwg"),
        "privacy invariant violated: search query leaked into persistence!"
    );

    // Reloading into a new controller restores progress without search query.
    let reloaded = load_guide_progress(store.as_ref()).unwrap();
    assert!(reloaded.first_run_seen);
    assert_eq!(reloaded.active_role_id.as_deref(), Some("designer"));
    assert!(reloaded.dismissed_beacons.contains("beacon-layouts"));
    assert!(reloaded.completed_checklist.contains("chk-add"));

    // Reset removes ONLY guide keys; theme & unrelated key survive.
    reset_guide(store.as_ref()).unwrap();
    let after_reset = store
        .read(GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION)
        .unwrap();
    assert_eq!(after_reset.len(), 1);
    assert!(after_reset.contains_key("custom_app_flag"));
    assert_eq!(store.read("forge.theme", 1).unwrap(), theme_prefs);

    // save_guide_progress round-trips cleanly.
    save_guide_progress(store.as_ref(), &reloaded).unwrap();
    assert_eq!(load_guide_progress(store.as_ref()).unwrap(), reloaded);
}

#[test]
fn controller_tours_follow_along_check_unmounted_and_events() {
    let views = Rc::new(RefCell::new(Vec::new()));
    let store = Arc::new(MemoryPreferenceStore::new());
    let ctrl = GuideController::with_store(
        sample_manifest(),
        store,
        RecordingSink {
            views: views.clone(),
        },
    );
    ctrl.set_window_size("main", MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT);
    ctrl.report_anchor(anchor(
        "main",
        "btn-add",
        40.0,
        60.0,
        96.0,
        32.0,
        "Add piece",
    ));
    ctrl.report_anchor(anchor(
        "main",
        "btn-export",
        680.0,
        440.0,
        110.0,
        36.0,
        "Export",
    ));
    ctrl.report_anchor(anchor(
        "main",
        "dock-layouts",
        720.0,
        12.0,
        92.0,
        28.0,
        "Layouts",
    ));

    // Role layout callback fires on select-role.
    let role_cb = Rc::new(RefCell::new(None));
    let role_cb_ref = role_cb.clone();
    ctrl.set_role_layout_callback(move |role, layout| {
        *role_cb_ref.borrow_mut() = Some((role.to_owned(), layout.to_owned()));
    });
    assert!(ctrl.handle_event("select-role", "designer"));
    assert_eq!(
        *role_cb.borrow(),
        Some(("designer".to_owned(), "layout-design".to_owned()))
    );

    // Active panel help populates and completes panel checklist item.
    ctrl.handle_event("set-active-panel", "panel-inspector");
    assert_eq!(ctrl.view().help_title, "Inspector");
    assert!(ctrl.is_checklist_completed("chk-visit-inspector"));

    // Event-gated checklist item cannot be spoofed manually.
    assert!(!ctrl.handle_event("complete-checklist", "chk-add"));
    assert!(!ctrl.is_checklist_completed("chk-add"));
    // Manual non-event-gated item works.
    assert!(ctrl.handle_event("complete-checklist", "chk-manual"));
    assert!(ctrl.is_checklist_completed("chk-manual"));

    // Start tour -> starts at step-intro.
    assert!(ctrl.handle_event("start-tour", "tour-first-piece"));
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-intro".to_owned())
    );
    // Next moves to step-add.
    ctrl.handle_event("tour-next", "");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-add".to_owned())
    );
    // Action advances step-add AND skips unmounted step-optional straight to step-check!
    ctrl.record_action("piece.add");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-check".to_owned())
    );
    // Going back also skips unmounted step-optional -> returns to step-add.
    ctrl.handle_event("tour-back", "");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-add".to_owned())
    );
    // Jump forward to step-check again.
    ctrl.handle_event("tour-next", "");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-check".to_owned())
    );
    // Check step blocks tour-next until tour-check-confirm.
    ctrl.handle_event("tour-next", "");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-check".to_owned())
    );
    assert!(!ctrl.view().spotlight.can_next);
    ctrl.handle_event("tour-check-confirm", "");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-export".to_owned())
    );
    ctrl.record_event("event.exported");
    assert!(ctrl.active_tour_step().is_none());
    assert!(ctrl.is_tour_completed("tour-first-piece"));

    // Follow-along catch-up: restart tour at step-intro, perform step-export event directly!
    ctrl.handle_event("start-tour", "tour-first-piece");
    assert_eq!(
        ctrl.active_tour_step().map(|(_, s, _)| s),
        Some("step-intro".to_owned())
    );
    ctrl.record_event("event.exported");
    assert!(
        ctrl.active_tour_step().is_none(),
        "follow-along should catch up to end of tour"
    );

    // Event-gated checklist completes ONLY when real event arrives.
    assert!(!ctrl.is_checklist_completed("chk-add"));
    ctrl.record_event("event.piece_added");
    assert!(ctrl.is_checklist_completed("chk-add"));

    // Unknown event returns false.
    assert!(!ctrl.handle_event("no-such-event", ""));
}

#[test]
fn practice_mode_blocks_destructive_actions_and_discards_on_exit() {
    let ctrl = GuideController::new(
        sample_manifest(),
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    let hook = MockPracticeHook::new(&["piece.export"]);
    ctrl.set_practice_hook(hook.clone());
    ctrl.report_anchor(anchor(
        "main",
        "btn-add",
        40.0,
        60.0,
        96.0,
        32.0,
        "Add piece",
    ));

    let ran = Rc::new(RefCell::new(Vec::new()));
    let ran_ref = ran.clone();
    ctrl.set_action_callback(move |id| ran_ref.borrow_mut().push(id.to_owned()));

    // Enter fails if hook rejects.
    hook.allow_enter.set(false);
    assert!(!ctrl.handle_event("start-practice", "tour-first-piece"));
    assert!(!ctrl.is_practice_active());

    // Enter succeeds.
    hook.allow_enter.set(true);
    assert!(ctrl.handle_event("start-practice", "tour-first-piece"));
    assert!(ctrl.is_practice_active());
    assert!(!ctrl.view().practice_banner.is_empty());
    assert_eq!(*hook.entered.borrow(), vec!["tour-first-piece"]);

    // Destructive action blocked, safe action allowed.
    assert!(ctrl.is_action_blocked("piece.export"));
    assert!(!ctrl.run_action("piece.export"));
    assert!(!ctrl.is_action_blocked("piece.add"));
    assert!(ctrl.run_action("piece.add"));
    assert_eq!(*ran.borrow(), vec!["piece.add"]);

    // Exit discards and restores.
    assert!(ctrl.handle_event("exit-practice", ""));
    assert!(!ctrl.is_practice_active());
    assert!(ctrl.view().practice_banner.is_empty());
    assert!(ctrl.active_tour_step().is_none());
    assert_eq!(*hook.exited.borrow(), vec!["tour-first-piece"]);

    // Unblocked once outside practice.
    assert!(ctrl.run_action("piece.export"));
}

#[test]
fn beacons_dismiss_permanently_and_show_me_targets_other_windows() {
    let store = Arc::new(MemoryPreferenceStore::new());
    let ctrl = GuideController::with_store(
        sample_manifest(),
        store.clone(),
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    ctrl.set_window_size("secondary", 900.0, 600.0);
    ctrl.report_anchor(anchor(
        "main",
        "dock-layouts",
        720.0,
        12.0,
        92.0,
        28.0,
        "Layouts",
    ));
    ctrl.report_anchor(anchor(
        "secondary",
        "btn-export",
        50.0,
        60.0,
        100.0,
        32.0,
        "Export",
    ));

    // Beacon visible initially.
    assert_eq!(ctrl.view().beacons.len(), 1);
    assert_eq!(ctrl.view().beacons[0].id, "beacon-layouts");

    // "Show me" targets secondary window anchor.
    assert!(ctrl.handle_event("show-me", "btn-export"));
    let spot = ctrl.view().spotlight;
    assert!(spot.active);
    assert_eq!(spot.window_id, "secondary");
    assert!(spot.target_visible);
    assert!(
        !Rect {
            x: spot.card_x,
            y: spot.card_y,
            w: spot.card_w,
            h: spot.card_h
        }
        .intersects(&Rect {
            x: spot.target_x,
            y: spot.target_y,
            w: spot.target_w,
            h: spot.target_h
        })
    );

    // Dismissing beacon persists permanently.
    assert!(ctrl.handle_event("dismiss-beacon", "beacon-layouts"));
    assert!(ctrl.view().beacons.is_empty());

    let reloaded = GuideController::with_store(
        sample_manifest(),
        store,
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    reloaded.report_anchor(anchor(
        "main",
        "dock-layouts",
        720.0,
        12.0,
        92.0,
        28.0,
        "Layouts",
    ));
    assert!(reloaded.view().beacons.is_empty());

    // Event-driven beacon suppression (when not dismissed).
    let fresh = GuideController::new(
        sample_manifest(),
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    fresh.report_anchor(anchor(
        "main",
        "dock-layouts",
        720.0,
        12.0,
        92.0,
        28.0,
        "Layouts",
    ));
    assert_eq!(fresh.view().beacons.len(), 1);
    fresh.record_event("event.layout_changed");
    assert!(fresh.view().beacons.is_empty());
}

#[test]
fn coverage_check_enforces_refs_and_fresh_launch_first_step() {
    let manifest = sample_manifest();
    let env = sample_env();
    let ok = check_coverage(&manifest, &env);
    assert!(ok.is_ok(), "unexpected coverage errors: {:?}", ok.errors);

    // Missing anchor, action, panel, layout.
    let mut broken_env = env.clone();
    broken_env.anchor_ids.remove("btn-export");
    broken_env.action_ids.remove("piece.add");
    broken_env.panel_ids.remove("panel-inspector");
    broken_env.layout_ids.remove("layout-review");
    let report = check_coverage(&manifest, &broken_env);
    assert!(report.errors.iter().any(
        |e| matches!(e, CoverageError::MissingAnchor { anchor_id, .. } if anchor_id == "btn-export")
    ));
    assert!(report.errors.iter().any(
        |e| matches!(e, CoverageError::MissingAction { action_id, .. } if action_id == "piece.add")
    ));
    assert!(report.errors.iter().any(|e| matches!(e, CoverageError::MissingPanel { panel_id, .. } if panel_id == "panel-inspector")));
    assert!(report.errors.iter().any(|e| matches!(e, CoverageError::MissingLayout { layout_id, .. } if layout_id == "layout-review")));

    // First step not mounted on fresh launch.
    let mut unmounted_env = env.clone();
    unmounted_env
        .fresh_launch_anchors
        .retain(|a| a.anchor_id != "btn-add");
    let r = check_coverage(&manifest, &unmounted_env);
    assert!(
        r.errors
            .iter()
            .any(|e| matches!(e, CoverageError::FirstStepNotVisibleOnFreshLaunch { .. }))
    );

    // First step hidden on fresh launch.
    let mut hidden_env = env.clone();
    hidden_env.fresh_launch_anchors[0].visible = false;
    let r = check_coverage(&manifest, &hidden_env);
    assert!(
        r.errors
            .iter()
            .any(|e| matches!(e, CoverageError::FirstStepNotVisibleOnFreshLaunch { .. }))
    );

    // First step unnamed on fresh launch.
    let mut unnamed_env = env.clone();
    unnamed_env.fresh_launch_anchors[0].named = false;
    let r = check_coverage(&manifest, &unnamed_env);
    assert!(
        r.errors
            .iter()
            .any(|e| matches!(e, CoverageError::FirstStepNotVisibleOnFreshLaunch { .. }))
    );

    // First step with no anchor_id at all.
    let mut no_anchor_manifest = manifest.clone();
    no_anchor_manifest.tours[0].steps[0].anchor_id = None;
    let r = check_coverage(&no_anchor_manifest, &env);
    assert!(r.errors.iter().any(|e| matches!(
        e,
        CoverageError::FirstStepNotVisibleOnFreshLaunch {
            anchor_id: None,
            ..
        }
    )));
}

#[test]
fn headless_tour_runner_validates_steps_events_placement_and_unmounted_skips() {
    let manifest = sample_manifest();

    // Clean run at smallest shell window (840x540) with optional step unmounted.
    let mut sim = SimpleSim {
        win_size: (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT),
        unmounted: ["opt-hidden-widget"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        missing_events: BTreeSet::new(),
        check_ok: true,
    };
    let report: TourRunReport = run_tour_headless(&manifest, "tour-first-piece", &mut sim).unwrap();
    assert!(report.is_ok(), "failures: {:?}", report.failures);
    assert!(report.completed);
    assert!(
        report
            .steps
            .iter()
            .any(|s| s.step_id == "step-optional" && s.skipped)
    );
    for step in &report.steps {
        if let Some(p) = step.placement {
            assert!(!p.overlaps_target);
        }
    }

    // Missing expected_event reported as failure.
    let mut bad_event_sim = SimpleSim {
        win_size: (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT),
        unmounted: ["opt-hidden-widget"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        missing_events: ["event.exported"].into_iter().map(str::to_owned).collect(),
        check_ok: true,
    };
    let report = run_tour_headless(&manifest, "tour-first-piece", &mut bad_event_sim).unwrap();
    assert!(!report.is_ok());
    assert!(report.failures.iter().any(|f| f.contains("event.exported")));

    // Check failure reported cleanly.
    let mut bad_check_sim = SimpleSim {
        win_size: (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT),
        unmounted: ["opt-hidden-widget"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        missing_events: BTreeSet::new(),
        check_ok: false,
    };
    let report = run_tour_headless(&manifest, "tour-first-piece", &mut bad_check_sim).unwrap();
    assert!(!report.is_ok());
    assert!(
        report
            .failures
            .iter()
            .any(|f| f.contains("check confirmation"))
    );
}

#[test]
fn empty_states_support_all_four_kinds_and_panel_overrides() {
    let ctrl = GuideController::new(
        sample_manifest(),
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    for kind in EmptyStateKind::ALL {
        let view = ctrl.empty_state_view(kind, None);
        assert_eq!(view.kind, kind);
        assert!(!view.title.is_empty());
        assert!(!view.description.is_empty());
    }
    let overridden = ctrl.empty_state_view(EmptyStateKind::NoDataYet, Some("panel-canvas"));
    assert_eq!(overridden.title, "Canvas is empty");
}

#[test]
fn sync_send_not_required_but_reset_reopens_defaults() {
    let store = Arc::new(MemoryPreferenceStore::new());
    let ctrl = GuideController::with_store(
        sample_manifest(),
        store,
        RecordingSink {
            views: Rc::new(RefCell::new(Vec::new())),
        },
    );
    assert!(ctrl.view().first_run_open);
    ctrl.handle_event("dismiss-first-run", "");
    assert!(!ctrl.view().first_run_open);
    ctrl.handle_event("search-changed", "query");
    assert_eq!(ctrl.view().search_query, "query");
    ctrl.handle_event("reset-guide", "");
    assert!(ctrl.view().first_run_open);
    assert!(ctrl.view().search_query.is_empty());
    assert!(ctrl.view().active_role_id.is_empty());
}

/// The sample manifest with everything a tour can say about running unattended.
fn unattended_manifest() -> GuideManifest {
    let mut manifest = sample_manifest();
    let tour = &mut manifest.tours[0];
    tour.practice_allowed = false;
    tour.journey_id = Some("first-piece".to_owned());
    tour.start_state = Some("canvas/empty".to_owned());
    tour.steps[1].input = vec![
        TourInputSpec::type_text("Name", "Sleeve"),
        TourInputSpec::select("Fabric", "Cotton"),
        TourInputSpec::click("Add"),
        TourInputSpec::press("Ctrl Enter"),
    ];
    manifest
}

#[test]
fn unattended_fields_are_optional_and_validated() {
    // A manifest without them loads, and is written back without them, so that
    // readers which don't know the fields still accept it.
    let old = serde_json::to_string(&sample_manifest()).unwrap();
    for field in ["journey_id", "start_state", "input"] {
        assert!(!old.contains(&format!("\"{field}\"")), "{field}");
    }
    let loaded = GuideManifest::from_json_str(&old).unwrap();
    assert_eq!(loaded, sample_manifest());
    assert_eq!(loaded.tours[0].journey_id, None);
    assert!(loaded.tours[0].steps[1].input.is_empty());

    let manifest = unattended_manifest();
    let json = serde_json::to_string(&manifest).unwrap();
    assert!(json.contains(r#"{"kind":"press","value":"Ctrl Enter"}"#));
    assert_eq!(GuideManifest::from_json_str(&json).unwrap(), manifest);

    let rejected = |change: fn(&mut TourSpec), path: &str| {
        let mut bad = unattended_manifest();
        change(&mut bad.tours[0]);
        let errors = bad.validate().unwrap_err();
        assert!(
            errors.iter().any(|error| error.path == path),
            "{path}: {errors:?}"
        );
    };
    rejected(
        |tour| tour.journey_id = Some(" ".into()),
        "tours[0].journey_id",
    );
    rejected(
        |tour| tour.start_state = Some(String::new()),
        "tours[0].start_state",
    );
    rejected(
        |tour| tour.steps[0].input = vec![TourInputSpec::click("Add")],
        "tours[0].steps[0].input",
    );
    rejected(
        |tour| tour.steps[1].input[0].target = None,
        "tours[0].steps[1].input[0].target",
    );
    rejected(
        |tour| tour.steps[1].input[1].value = None,
        "tours[0].steps[1].input[1].value",
    );
    rejected(
        |tour| tour.steps[1].input[2].value = Some("x".into()),
        "tours[0].steps[1].input[2].value",
    );
    rejected(
        |tour| tour.steps[1].input[3].value = Some("Ctrl Banana".into()),
        "tours[0].steps[1].input[3].value",
    );
    let typo = json.replace("\"start_state\"", "\"start_sate\"");
    assert!(GuideManifest::from_json_str(&typo).is_err());
}

#[test]
fn schema_and_structs_name_the_same_unattended_fields() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../../../schemas/guide/guide-manifest.schema.json"
    ))
    .unwrap();
    assert_eq!(schema["properties"]["schema_version"]["const"], 1);
    let manifest = serde_json::to_value(unattended_manifest()).unwrap();
    let tour = &manifest["tours"][0];
    for (def, value) in [("tourSpec", tour), ("tourStepSpec", &tour["steps"][1])] {
        let def = &schema["$defs"][def];
        for field in value.as_object().unwrap().keys() {
            assert!(def["properties"].get(field).is_some(), "schema: {field}");
        }
        for field in ["journey_id", "start_state", "input"] {
            let required = def["required"].as_array().unwrap();
            assert!(!required.iter().any(|name| name == field), "{field}");
        }
    }
    // One alternative per kind, with the fields the structs write.
    let kinds = schema["$defs"]["tourInputSpec"]["oneOf"]
        .as_array()
        .unwrap();
    assert_eq!(kinds.len(), 4);
    for input in tour["steps"][1]["input"].as_array().unwrap() {
        let kind = kinds
            .iter()
            .find(|kind| kind["properties"]["kind"]["const"] == input["kind"])
            .unwrap_or_else(|| panic!("schema has no input kind {}", input["kind"]));
        let mut required: Vec<&str> = kind["required"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|name| name.as_str())
            .collect();
        required.sort_unstable();
        let fields: Vec<&str> = input
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(required, fields);
    }
}

#[test]
fn coverage_asks_for_a_tour_per_journey_and_an_empty_state_per_surface() {
    let (manifest, env) = (unattended_manifest(), sample_env());
    let met = CoverageRequirements::new()
        .journeys(["first-piece"])
        .surface("panel-canvas", [EmptyStateKind::NoDataYet])
        .surface("panel-canvas", [])
        .fixture_states(["canvas/empty"]);
    let report = check_coverage_with(&manifest, &env, &met);
    assert!(report.is_ok(), "{:?}", report.errors);

    let unmet = CoverageRequirements::new()
        .journeys(["export-a-piece"])
        .surface(
            "panel-canvas",
            [EmptyStateKind::NoDataYet, EmptyStateKind::FilteredEmpty],
        )
        .surface("panel-inspector", [])
        .surface("panel-unknown", [])
        .fixture_states(["canvas/full"]);
    // Nothing of this is asked for unless the app asks.
    assert!(check_coverage(&manifest, &env).is_ok());
    let missing = |surface: &str, kind| CoverageError::MissingEmptyState {
        surface_id: surface.to_owned(),
        kind,
    };
    let unknown = |kind: &str, id: &str| CoverageError::MissingRef {
        context: "tour 'tour-first-piece'".to_owned(),
        kind: kind.to_owned(),
        target_id: id.to_owned(),
    };
    assert_eq!(
        check_coverage_with(&manifest, &env, &unmet).errors,
        [
            CoverageError::MissingTourForJourney {
                journey_id: "export-a-piece".to_owned()
            },
            unknown("journey_id", "first-piece"),
            unknown("start_state", "canvas/empty"),
            missing("panel-canvas", Some(EmptyStateKind::FilteredEmpty)),
            missing("panel-inspector", None),
            missing("panel-unknown", None),
        ]
    );
}

/// An app without a window: a guide, a catalogue, and input that is recorded.
struct ScriptedApp {
    guide: GuideController,
    commands: Rc<Commands>,
    inputs: Rc<RefCell<Vec<String>>>,
}

impl TourDriver for ScriptedApp {
    fn guide(&self) -> GuideController {
        self.guide.clone()
    }
    fn commands(&self) -> Rc<Commands> {
        self.commands.clone()
    }
    fn apply_input(&mut self, input: &TourInputSpec) -> Result<(), String> {
        if input.target.as_deref() == Some("Gone") {
            return Err("nothing labelled 'Gone'".to_owned());
        }
        self.inputs.borrow_mut().push(input.to_string());
        Ok(())
    }
}

/// Runs the sample tour with a catalogue of these actions. "piece.add" and
/// "piece.export" record their events when they have a handler.
fn run_scripted(manifest: &GuideManifest, actions: Vec<Action>) -> (LiveTourReport, Vec<String>) {
    let inputs: Rc<RefCell<Vec<String>>> = Rc::default();
    let report = run_tour_live(manifest, "tour-first-piece", |state| {
        assert_eq!(state, manifest.tours[0].start_state.as_deref());
        let guide = GuideController::new(manifest.clone(), NoopGuideSink);
        for (id, x) in [("btn-add", 40.0), ("btn-export", 150.0)] {
            guide.report_anchor(anchor("main", id, x, 60.0, 96.0, 32.0, id));
        }
        let commands = Commands::new(actions, Vec::new());
        let (blocked, performed) = (guide.clone(), guide.clone());
        commands.set_gate(ActionGate {
            key: 1,
            live: Rc::new(|| true),
            blocked: Rc::new(move |id| blocked.is_action_blocked(id)),
            performed: Rc::new(move |id| {
                performed.record_action(id);
                let event = if id == "piece.add" {
                    "event.piece_added"
                } else {
                    "event.exported"
                };
                performed.record_event(event);
            }),
        });
        Ok(ScriptedApp {
            guide,
            commands: Rc::new(commands),
            inputs: inputs.clone(),
        })
    });
    let inputs = inputs.borrow().clone();
    (report, inputs)
}

fn working(id: &str) -> Action {
    Action::new(id, id).on_invoke(|| {})
}

#[test]
fn a_live_tour_runs_from_the_manifest_alone() {
    let manifest = unattended_manifest();
    let actions = vec![working("piece.add"), working("piece.export")];
    let (report, inputs) = run_scripted(&manifest, actions);
    assert!(report.is_ok(), "{report}");
    assert_eq!(
        report.steps,
        ["step-intro", "step-add", "step-check", "step-export"]
    );
    assert_eq!(
        report.skipped,
        ["step-optional"],
        "its control is not there"
    );
    assert_eq!(report.journey_id.as_deref(), Some("first-piece"));
    assert_eq!(report.start_state.as_deref(), Some("canvas/empty"));
    assert_eq!(
        inputs,
        [
            "type 'Sleeve' on 'Name'",
            "select 'Cotton' on 'Fabric'",
            "click on 'Add'",
            "press 'Ctrl Enter'"
        ]
    );
}

#[test]
fn a_live_tour_names_the_step_whose_action_has_no_handler() {
    let manifest = unattended_manifest();
    for (export, problem, text) in [
        (
            Some(Action::new("piece.export", "Export")),
            ActionProblem::NoHandler,
            "step 'step-export': action 'piece.export' has no handler",
        ),
        (
            None,
            ActionProblem::NotInCatalogue,
            "step 'step-export': action 'piece.export' is not in the catalogue",
        ),
        (
            Some(working("piece.export").disabled(Some("No printer"))),
            ActionProblem::Disabled(Some("No printer".to_owned())),
            "step 'step-export': action 'piece.export' is disabled: No printer",
        ),
    ] {
        let actions = std::iter::once(working("piece.add"))
            .chain(export)
            .collect();
        let (report, _) = run_scripted(&manifest, actions);
        assert!(!report.is_ok() && !report.completed);
        assert_eq!(
            report.failures,
            [TourFailure::MissingHandler {
                step_id: "step-export".to_owned(),
                action_id: "piece.export".to_owned(),
                problem,
            }]
        );
        assert_eq!(report.failures[0].to_string(), text);
    }
}

#[test]
fn a_live_tour_reports_what_else_can_go_wrong() {
    let actions = || vec![working("piece.add"), working("piece.export")];
    let first_failure = |change: fn(&mut TourSpec)| {
        let mut manifest = unattended_manifest();
        change(&mut manifest.tours[0]);
        run_scripted(&manifest, actions()).0.failures[0].clone()
    };
    let step_id = || "step-add".to_owned();
    assert_eq!(
        first_failure(|tour| tour.steps[1].input = vec![TourInputSpec::click("Gone")]),
        TourFailure::InputFailed {
            step_id: step_id(),
            input: "click on 'Gone'".to_owned(),
            reason: "nothing labelled 'Gone'".to_owned(),
        }
    );
    // Only an event moves the step on, and nothing says how to cause it.
    assert_eq!(
        first_failure(|tour| {
            tour.steps[1].advance_on_action = None;
            tour.steps[1].input.clear();
        }),
        TourFailure::MissingInput {
            step_id: step_id(),
            event_id: "event.piece_added".to_owned(),
        }
    );
    // The input is done and the event still doesn't come.
    assert_eq!(
        first_failure(|tour| tour.steps[1].advance_on_action = None),
        TourFailure::DidNotAdvance { step_id: step_id() }
    );
    assert_eq!(
        first_failure(|tour| tour.steps[1].expected_event = Some("event.layout_changed".into())),
        TourFailure::MissingEvent {
            step_id: step_id(),
            event_id: "event.layout_changed".to_owned(),
        }
    );

    let manifest = unattended_manifest();
    let closed = run_tour_live(&manifest, "tour-first-piece", |_| {
        Err::<ScriptedApp, _>("no such state".to_owned())
    });
    assert_eq!(
        closed.failures[0].to_string(),
        "tour 'tour-first-piece': could not start from state 'canvas/empty': no such state"
    );
    let unknown = run_tour_live(&manifest, "nope", |_| -> Result<ScriptedApp, _> {
        panic!("nothing to launch")
    });
    assert_eq!(
        unknown.failures,
        [TourFailure::UnknownTour {
            tour_id: "nope".to_owned()
        }]
    );
}
