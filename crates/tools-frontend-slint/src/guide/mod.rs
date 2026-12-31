//! In-app Guide Kit engine for `jethac-forge-slint`.
//!
//! Provides a pure-Rust declarative guide manifest, multi-window anchor registry,
//! never-cover-the-subject spotlight card placement, deterministic offline search,
//! private learning-progress persistence, headless and live tour runners, a coverage
//! checker, and [`GuideController`] matching the `ShellGuide` Slint contract.

pub mod anchors;
pub mod controller;
pub mod live;
pub mod manifest;
pub mod persistence;
pub mod placement;
pub mod runner;
pub mod search;

pub use anchors::{AnchorRect, AnchorRegistry};
pub use controller::{
    BLOCKED_PRACTICE_BANNER, DEFAULT_PRACTICE_BANNER, DEFAULT_WINDOW_ID, DEFAULT_WINDOW_SIZE,
    EVENT_HELP_OPENED, EVENT_LAYOUTS_OPENED, EVENT_PALETTE_OPENED, EmptyStateView, GuideBeaconView,
    GuideChecklistItemView, GuideController, GuideHelpTask, GuideRoleOption, GuideShortcutView,
    GuideSink, GuideSpotlightView, GuideTopicItemView, GuideTourSummary, GuideView, NoopGuideSink,
    NoopPracticeHook, PracticeHook, SHELL_EVENTS,
};
pub use live::{
    ActionProblem, LiveTourReport, TourCardButton, TourDriver, TourFailure, run_tour_live,
};
pub use manifest::{
    BeaconSpec, ChecklistItemSpec, ChecklistKind, EmptyStateKind, EmptyStateSpec, EmptyStates,
    GUIDE_SCHEMA_VERSION, GuideManifest, LocalizedText, ManifestError, ManifestLoadError,
    PanelHelpSpec, PanelTaskSpec, RoleSpec, ShortcutSpec, StepKind, TopicSpec, TourInputKind,
    TourInputSpec, TourSpec, TourStepSpec, WelcomeSpec,
};
pub use persistence::{
    GUIDE_PREF_KEYS, GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION, GuidePersistence, GuideProgress,
    load_guide_progress, reset_guide, save_guide_progress,
};
pub use placement::{
    CardPlacement, CardSide, DEFAULT_CARD_HEIGHT, DEFAULT_CARD_WIDTH, DEFAULT_GAP, DEFAULT_MARGIN,
    MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH, Rect, center_card, place_card, place_card_default,
};
pub use runner::{
    CoverageEnv, CoverageError, CoverageReport, CoverageRequirements, StepTrace, TourRunReport,
    TourSimEnv, check_coverage, check_coverage_with, run_tour_headless,
};
pub use search::{SearchHit, SearchResultKind, SearchResults, matches_role, search_manifest};
