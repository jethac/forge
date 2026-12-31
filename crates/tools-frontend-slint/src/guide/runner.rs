//! "Tours are tests": static coverage checking and headless tour execution.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::anchors::AnchorRect;
use super::controller::{GuideController, NoopGuideSink};
use super::manifest::{EmptyStateKind, GuideManifest, ManifestError, StepKind};
use super::placement::{CardPlacement, MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH, Rect};

/// Host environment inventory passed to [`check_coverage`].
#[derive(Clone, Debug, Default)]
pub struct CoverageEnv {
    pub anchor_ids: BTreeSet<String>,
    pub action_ids: BTreeSet<String>,
    pub panel_ids: BTreeSet<String>,
    pub layout_ids: BTreeSet<String>,
    /// Events the application records, beside the shell's own
    /// ([`SHELL_EVENTS`](super::SHELL_EVENTS)).
    pub event_ids: BTreeSet<String>,
    /// Anchors present on a clean fresh launch (used to enforce the visible, named first-step rule).
    pub fresh_launch_anchors: Vec<AnchorRect>,
}

impl CoverageEnv {
    /// Reads the inventory from a running application: the anchors its windows
    /// have reported, the panels and layouts of its docks and the actions of
    /// `commands`. Call it on a fresh launch, before any interaction, so that
    /// renaming or removing a real control fails the check.
    pub fn from_live(
        controller: &GuideController,
        commands: &crate::Commands,
        event_ids: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let anchors = controller.anchors();
        Self {
            anchor_ids: anchors.anchor_ids(),
            action_ids: commands.actions.iter().map(|a| a.id.clone()).collect(),
            panel_ids: controller.panel_ids(),
            layout_ids: controller.layout_ids(),
            event_ids: event_ids.into_iter().map(Into::into).collect(),
            fresh_launch_anchors: controller.visible_anchors(),
        }
    }
}

/// What the application itself asks its guide to cover, checked by
/// [`check_coverage_with`]. Anything left empty is not checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverageRequirements {
    /// Journeys that each need a tour with that `journey_id`. A tour naming a
    /// journey outside the list is an error too.
    pub journey_ids: BTreeSet<String>,
    /// Surfaces (panels) that need empty states of their own in
    /// `panels[].empty_states`: the kinds each can show, or any for an empty set.
    pub surfaces: BTreeMap<String, BTreeSet<EmptyStateKind>>,
    /// The fixture states there are; every tour's `start_state` must be one.
    pub fixture_states: BTreeSet<String>,
}

impl CoverageRequirements {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn journeys(mut self, ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.journey_ids.extend(ids.into_iter().map(Into::into));
        self
    }

    /// `surface_id` can be empty for these reasons (none given: for any).
    pub fn surface(
        mut self,
        surface_id: impl Into<String>,
        kinds: impl IntoIterator<Item = EmptyStateKind>,
    ) -> Self {
        self.surfaces
            .entry(surface_id.into())
            .or_default()
            .extend(kinds);
        self
    }

    /// Usually [`FixtureRegistry::names`](crate::fixture::FixtureRegistry::names).
    pub fn fixture_states(mut self, names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.fixture_states
            .extend(names.into_iter().map(Into::into));
        self
    }
}

/// Typed failure reported by [`check_coverage`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverageError {
    ManifestInvalid(Vec<ManifestError>),
    MissingAnchor {
        context: String,
        anchor_id: String,
    },
    MissingAction {
        context: String,
        action_id: String,
    },
    MissingPanel {
        context: String,
        panel_id: String,
    },
    MissingLayout {
        role_id: String,
        layout_id: String,
    },
    /// Nothing records the event, so whatever waits for it never finishes.
    MissingEvent {
        context: String,
        event_id: String,
    },
    MissingRef {
        context: String,
        kind: String,
        target_id: String,
    },
    /// Every tour's first step must point to a visible, named control on a fresh launch.
    FirstStepNotVisibleOnFreshLaunch {
        tour_id: String,
        step_id: String,
        anchor_id: Option<String>,
        reason: String,
    },
    /// No tour has this `journey_id` ([`CoverageRequirements::journey_ids`]).
    MissingTourForJourney {
        journey_id: String,
    },
    /// The surface does not say what it shows when it is empty
    /// ([`CoverageRequirements::surfaces`]). `kind` is `None` when it declares
    /// no empty state at all and no kind was asked for.
    MissingEmptyState {
        surface_id: String,
        kind: Option<EmptyStateKind>,
    },
}

impl fmt::Display for CoverageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManifestInvalid(errs) => {
                write!(f, "manifest invalid ({} error(s))", errs.len())
            }
            Self::MissingAnchor { context, anchor_id } => {
                write!(f, "{context}: unknown anchor_id '{anchor_id}'")
            }
            Self::MissingAction { context, action_id } => {
                write!(f, "{context}: unknown action_id '{action_id}'")
            }
            Self::MissingPanel { context, panel_id } => {
                write!(f, "{context}: unknown panel_id '{panel_id}'")
            }
            Self::MissingLayout { role_id, layout_id } => {
                write!(f, "role '{role_id}': unknown layout_id '{layout_id}'")
            }
            Self::MissingEvent { context, event_id } => {
                write!(f, "{context}: nothing records event '{event_id}'")
            }
            Self::MissingRef {
                context,
                kind,
                target_id,
            } => write!(f, "{context}: unknown {kind} '{target_id}'"),
            Self::MissingTourForJourney { journey_id } => {
                write!(f, "journey '{journey_id}': no tour has this journey_id")
            }
            Self::MissingEmptyState { surface_id, kind } => match kind {
                Some(kind) => write!(
                    f,
                    "surface '{surface_id}': panels[].empty_states has no '{}'",
                    kind.as_str()
                ),
                None => write!(f, "surface '{surface_id}': declares no empty state"),
            },
            Self::FirstStepNotVisibleOnFreshLaunch {
                tour_id,
                step_id,
                anchor_id,
                reason,
            } => match anchor_id {
                Some(aid) => write!(
                    f,
                    "tour '{tour_id}' first step '{step_id}' (anchor '{aid}') is not a visible, named control on fresh launch: {reason}"
                ),
                None => write!(
                    f,
                    "tour '{tour_id}' first step '{step_id}' is not a visible, named control on fresh launch: {reason}"
                ),
            },
        }
    }
}

impl std::error::Error for CoverageError {}

/// Result of [`check_coverage`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoverageReport {
    pub errors: Vec<CoverageError>,
    pub checked_tours: usize,
    pub checked_anchors: usize,
    pub checked_actions: usize,
    pub checked_panels: usize,
    pub checked_layouts: usize,
}

impl CoverageReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn into_result(self) -> Result<Self, Vec<CoverageError>> {
        if self.errors.is_empty() {
            Ok(self)
        } else {
            Err(self.errors)
        }
    }
}

/// Verifies every anchor, action, panel, layout, internal reference, and the
/// critical fresh-launch rule: every tour's **first step** must target a
/// visible, named control on a fresh launch.
pub fn check_coverage(manifest: &GuideManifest, env: &CoverageEnv) -> CoverageReport {
    let mut report = CoverageReport::default();

    if let Err(manifest_errors) = manifest.validate() {
        report
            .errors
            .push(CoverageError::ManifestInvalid(manifest_errors));
    }

    for (context, event_id) in manifest.event_references() {
        if !env.event_ids.contains(event_id) && !super::SHELL_EVENTS.contains(&event_id) {
            report.errors.push(CoverageError::MissingEvent {
                context,
                event_id: event_id.to_owned(),
            });
        }
    }

    let tour_ids: BTreeSet<&str> = manifest.tours.iter().map(|t| t.id.as_str()).collect();
    let topic_ids: BTreeSet<&str> = manifest.topics.iter().map(|t| t.id.as_str()).collect();

    // Roles: layouts & panels.
    for role in &manifest.roles {
        report.checked_layouts += 1;
        if !env.layout_ids.contains(&role.layout_id) {
            report.errors.push(CoverageError::MissingLayout {
                role_id: role.id.clone(),
                layout_id: role.layout_id.clone(),
            });
        }
        for pid in &role.primary_panels {
            check_panel(&format!("role '{}'", role.id), pid, env, &mut report);
        }
    }

    // Panels: panel_id, common tasks, overrides.
    for panel in &manifest.panels {
        check_panel(
            &format!("panel '{}'", panel.id),
            &panel.id,
            env,
            &mut report,
        );
        for (i, task) in panel.common_tasks.iter().enumerate() {
            let ctx = format!("panel '{}'.common_tasks[{i}]", panel.id);
            if let Some(aid) = &task.action_id {
                check_action(&ctx, aid, env, &mut report);
            }
            if let Some(anchor) = &task.anchor_id {
                check_anchor(&ctx, anchor, env, &mut report);
            }
            if let Some(tid) = &task.tour_id
                && !tour_ids.contains(tid.as_str())
            {
                report.errors.push(CoverageError::MissingRef {
                    context: ctx,
                    kind: "tour_id".to_owned(),
                    target_id: tid.clone(),
                });
            }
        }
        for (kind, spec) in &panel.empty_states {
            let ctx = format!("panel '{}'.empty_states.{}", panel.id, kind.as_str());
            if let Some(aid) = &spec.primary_action_id {
                check_action(&ctx, aid, env, &mut report);
            }
            if let Some(aid) = &spec.secondary_action_id {
                check_action(&ctx, aid, env, &mut report);
            }
            if let Some(tid) = &spec.guide_topic_id
                && !topic_ids.contains(tid.as_str())
            {
                report.errors.push(CoverageError::MissingRef {
                    context: ctx,
                    kind: "guide_topic_id".to_owned(),
                    target_id: tid.clone(),
                });
            }
        }
    }

    // Checklist.
    for item in &manifest.checklist {
        let ctx = format!("checklist '{}'", item.id);
        if let Some(aid) = &item.action_id {
            check_action(&ctx, aid, env, &mut report);
        }
        if let Some(aid) = &item.complete_on_action {
            check_action(&ctx, aid, env, &mut report);
        }
        if let Some(pid) = &item.panel_id {
            check_panel(&ctx, pid, env, &mut report);
        }
        if let Some(pid) = &item.complete_on_panel {
            check_panel(&ctx, pid, env, &mut report);
        }
        if let Some(tid) = &item.tour_id
            && !tour_ids.contains(tid.as_str())
        {
            report.errors.push(CoverageError::MissingRef {
                context: ctx,
                kind: "tour_id".to_owned(),
                target_id: tid.clone(),
            });
        }
    }

    // Topics.
    for topic in &manifest.topics {
        let ctx = format!("topic '{}'", topic.id);
        if let Some(anchor) = &topic.anchor_id {
            check_anchor(&ctx, anchor, env, &mut report);
        }
        if let Some(aid) = &topic.action_id {
            check_action(&ctx, aid, env, &mut report);
        }
        for pid in &topic.panel_ids {
            check_panel(&ctx, pid, env, &mut report);
        }
        if let Some(tid) = &topic.tour_id
            && !tour_ids.contains(tid.as_str())
        {
            report.errors.push(CoverageError::MissingRef {
                context: ctx,
                kind: "tour_id".to_owned(),
                target_id: tid.clone(),
            });
        }
    }

    // Beacons.
    for beacon in &manifest.beacons {
        let ctx = format!("beacon '{}'", beacon.id);
        check_anchor(&ctx, &beacon.anchor_id, env, &mut report);
        if let Some(pid) = &beacon.panel_id {
            check_panel(&ctx, pid, env, &mut report);
        }
        if let Some(aid) = &beacon.action_id {
            check_action(&ctx, aid, env, &mut report);
        }
        if let Some(tid) = &beacon.tour_id
            && !tour_ids.contains(tid.as_str())
        {
            report.errors.push(CoverageError::MissingRef {
                context: ctx,
                kind: "tour_id".to_owned(),
                target_id: tid.clone(),
            });
        }
    }

    // Global empty states.
    for (kind, spec) in manifest.empty_states.iter() {
        let ctx = format!("empty_states.{}", kind.as_str());
        if let Some(aid) = &spec.primary_action_id {
            check_action(&ctx, aid, env, &mut report);
        }
        if let Some(aid) = &spec.secondary_action_id {
            check_action(&ctx, aid, env, &mut report);
        }
        if let Some(tid) = &spec.guide_topic_id
            && !topic_ids.contains(tid.as_str())
        {
            report.errors.push(CoverageError::MissingRef {
                context: ctx,
                kind: "guide_topic_id".to_owned(),
                target_id: tid.clone(),
            });
        }
    }

    // Tours: step refs + critical fresh-launch first-step rule.
    for tour in &manifest.tours {
        report.checked_tours += 1;
        for step in &tour.steps {
            let ctx = format!("tour '{}'.step '{}'", tour.id, step.id);
            if let Some(anchor) = &step.anchor_id {
                check_anchor(&ctx, anchor, env, &mut report);
            }
            if let Some(pid) = &step.panel_id {
                check_panel(&ctx, pid, env, &mut report);
            }
            if let Some(aid) = &step.advance_on_action {
                check_action(&ctx, aid, env, &mut report);
            }
        }

        if let Some(first_step) = tour.steps.first() {
            match &first_step.anchor_id {
                None => report
                    .errors
                    .push(CoverageError::FirstStepNotVisibleOnFreshLaunch {
                        tour_id: tour.id.clone(),
                        step_id: first_step.id.clone(),
                        anchor_id: None,
                        reason: "first step has no anchor_id".to_owned(),
                    }),
                Some(anchor_id) => {
                    let matching: Vec<&AnchorRect> = env
                        .fresh_launch_anchors
                        .iter()
                        .filter(|a| a.anchor_id == *anchor_id)
                        .collect();
                    if matching.is_empty() {
                        report
                            .errors
                            .push(CoverageError::FirstStepNotVisibleOnFreshLaunch {
                                tour_id: tour.id.clone(),
                                step_id: first_step.id.clone(),
                                anchor_id: Some(anchor_id.clone()),
                                reason: "anchor is not mounted on fresh launch".to_owned(),
                            });
                    } else if !matching.iter().any(|a| a.is_visible_named()) {
                        let reason = if !matching.iter().any(|a| a.is_renderable()) {
                            "anchor is hidden or zero-sized on fresh launch"
                        } else {
                            "anchor has no visible name/label on fresh launch"
                        };
                        report
                            .errors
                            .push(CoverageError::FirstStepNotVisibleOnFreshLaunch {
                                tour_id: tour.id.clone(),
                                step_id: first_step.id.clone(),
                                anchor_id: Some(anchor_id.clone()),
                                reason: reason.to_owned(),
                            });
                    }
                }
            }
        }
    }

    report
}

/// [`check_coverage`], and what the application asks for beyond it: a tour for
/// every journey, an empty state for every surface and a fixture state behind
/// every `start_state`.
pub fn check_coverage_with(
    manifest: &GuideManifest,
    env: &CoverageEnv,
    requirements: &CoverageRequirements,
) -> CoverageReport {
    let mut report = check_coverage(manifest, env);
    let covered: BTreeSet<&str> = manifest
        .tours
        .iter()
        .filter_map(|tour| tour.journey_id.as_deref())
        .collect();
    for journey_id in &requirements.journey_ids {
        if !covered.contains(journey_id.as_str()) {
            report.errors.push(CoverageError::MissingTourForJourney {
                journey_id: journey_id.clone(),
            });
        }
    }
    for tour in &manifest.tours {
        for (kind, id, known) in [
            ("journey_id", &tour.journey_id, &requirements.journey_ids),
            (
                "start_state",
                &tour.start_state,
                &requirements.fixture_states,
            ),
        ] {
            if let Some(id) = id
                && !known.is_empty()
                && !known.contains(id)
            {
                report.errors.push(CoverageError::MissingRef {
                    context: format!("tour '{}'", tour.id),
                    kind: kind.to_owned(),
                    target_id: id.clone(),
                });
            }
        }
    }
    for (surface_id, kinds) in &requirements.surfaces {
        let declared = manifest.panel(surface_id).map(|panel| &panel.empty_states);
        let missing = |kind| CoverageError::MissingEmptyState {
            surface_id: surface_id.clone(),
            kind,
        };
        if kinds.is_empty() && declared.is_none_or(BTreeMap::is_empty) {
            report.errors.push(missing(None));
        }
        for kind in kinds {
            if declared.is_none_or(|declared| !declared.contains_key(kind)) {
                report.errors.push(missing(Some(*kind)));
            }
        }
    }
    report
}

fn check_anchor(ctx: &str, anchor_id: &str, env: &CoverageEnv, report: &mut CoverageReport) {
    report.checked_anchors += 1;
    if !env.anchor_ids.contains(anchor_id) {
        report.errors.push(CoverageError::MissingAnchor {
            context: ctx.to_owned(),
            anchor_id: anchor_id.to_owned(),
        });
    }
}

fn check_action(ctx: &str, action_id: &str, env: &CoverageEnv, report: &mut CoverageReport) {
    report.checked_actions += 1;
    if !env.action_ids.contains(action_id) {
        report.errors.push(CoverageError::MissingAction {
            context: ctx.to_owned(),
            action_id: action_id.to_owned(),
        });
    }
}

fn check_panel(ctx: &str, panel_id: &str, env: &CoverageEnv, report: &mut CoverageReport) {
    report.checked_panels += 1;
    if !env.panel_ids.contains(panel_id) {
        report.errors.push(CoverageError::MissingPanel {
            context: ctx.to_owned(),
            panel_id: panel_id.to_owned(),
        });
    }
}

/// Host simulator used by [`run_tour_headless`].
pub trait TourSimEnv {
    /// Ensures `anchor_id` is mounted if available and returns its geometry, or `None` if unmounted.
    fn ensure_anchor(&mut self, anchor_id: &str) -> Option<AnchorRect>;
    /// Executes `action_id` and returns any real application event IDs emitted.
    fn perform_action(&mut self, action_id: &str) -> Vec<String>;
    /// Window size `(width, height)` for spotlight placement verification.
    /// Defaults to the smallest supported shell window size (`840×540`).
    fn window_size(&self) -> (f32, f32) {
        (MIN_SHELL_WIDTH, MIN_SHELL_HEIGHT)
    }
    /// Called for `StepKind::Check` steps to confirm the check condition.
    fn check_confirm(&mut self, _step_id: &str) -> bool {
        true
    }
    /// Optional hook to trigger an event when a step waits only on `advance_on_event`.
    fn trigger_event(&mut self, _event_id: &str) -> bool {
        true
    }
}

/// Trace recorded for a single tour step during headless execution.
#[derive(Clone, Debug, PartialEq)]
pub struct StepTrace {
    pub step_id: String,
    pub skipped: bool,
    pub window_size: (f32, f32),
    pub placement: Option<CardPlacement>,
    pub actions_run: Vec<String>,
    pub events_seen: Vec<String>,
}

/// Summary report returned by [`run_tour_headless`].
#[derive(Clone, Debug, PartialEq)]
pub struct TourRunReport {
    pub tour_id: String,
    pub completed: bool,
    pub steps: Vec<StepTrace>,
    pub failures: Vec<String>,
}

impl TourRunReport {
    pub fn is_ok(&self) -> bool {
        self.completed && self.failures.is_empty()
    }
}

/// Executes a tour headlessly against `sim`, exercising the real [`GuideController`]
/// state machine, checking spotlight placement at `sim.window_size()` (default
/// `840×540`), asserting expected events, and recording skipped unmounted steps.
pub fn run_tour_headless(
    manifest: &GuideManifest,
    tour_id: &str,
    sim: &mut impl TourSimEnv,
) -> Result<TourRunReport, String> {
    let tour = manifest
        .tour(tour_id)
        .ok_or_else(|| format!("unknown tour_id '{tour_id}'"))?;

    let controller = GuideController::new(manifest.clone(), NoopGuideSink);
    let win_size = sim.window_size();
    controller.set_window_size("main", win_size.0, win_size.1);

    let mut report = TourRunReport {
        tour_id: tour_id.to_owned(),
        completed: false,
        steps: Vec::new(),
        failures: Vec::new(),
    };

    // Mount all currently available anchors so initial step resolution & skip-unmounted match reality.
    let mut unmounted_step_ids = BTreeSet::new();
    for step in &tour.steps {
        if let Some(aid) = &step.anchor_id {
            if let Some(rect) = sim.ensure_anchor(aid) {
                controller.set_window_size(&rect.window_id, win_size.0, win_size.1);
                controller.report_anchor(rect);
            } else {
                unmounted_step_ids.insert(step.id.clone());
                if !step.skip_if_unmounted {
                    report.failures.push(format!(
                        "step '{}': required anchor '{aid}' is unmounted and skip_if_unmounted is false",
                        step.id
                    ));
                }
            }
        }
    }

    for step in &tour.steps {
        if unmounted_step_ids.contains(&step.id) && step.skip_if_unmounted {
            report.steps.push(StepTrace {
                step_id: step.id.clone(),
                skipped: true,
                window_size: win_size,
                placement: None,
                actions_run: Vec::new(),
                events_seen: Vec::new(),
            });
        }
    }

    if !controller.handle_event("start-tour", tour_id) {
        report
            .failures
            .push(format!("failed to start tour '{tour_id}'"));
        return Ok(report);
    }

    let max_iters = tour.steps.len() * 2 + 2;
    let mut emitted_all = BTreeSet::new();

    for _ in 0..max_iters {
        let Some((_, active_step_id, active_idx)) = controller.active_tour_step() else {
            break;
        };
        let step = &tour.steps[active_idx];
        let spotlight = controller.view().spotlight;

        let mut placement = None;
        if spotlight.target_visible {
            let target_rect = Rect {
                x: spotlight.target_x,
                y: spotlight.target_y,
                w: spotlight.target_w,
                h: spotlight.target_h,
            };
            let card_rect = Rect {
                x: spotlight.card_x,
                y: spotlight.card_y,
                w: spotlight.card_w,
                h: spotlight.card_h,
            };
            let overlaps = card_rect.intersects(&target_rect);
            placement = Some(CardPlacement {
                x: spotlight.card_x,
                y: spotlight.card_y,
                w: spotlight.card_w,
                h: spotlight.card_h,
                side: spotlight.card_side,
                overlaps_target: overlaps,
            });
            if overlaps {
                report.failures.push(format!(
                    "step '{}': spotlight card covers target at {}x{}",
                    step.id, win_size.0, win_size.1
                ));
            }
        }

        let mut trace = StepTrace {
            step_id: active_step_id.clone(),
            skipped: false,
            window_size: win_size,
            placement,
            actions_run: Vec::new(),
            events_seen: Vec::new(),
        };

        match step.kind {
            StepKind::Info => {
                if let Some(expected) = &step.expected_event
                    && !emitted_all.contains(expected)
                {
                    report.failures.push(format!(
                        "step '{}': expected event '{expected}' was not emitted",
                        step.id
                    ));
                }
                controller.handle_event("tour-next", "");
            }
            StepKind::Action => {
                if let Some(action_id) = &step.advance_on_action {
                    trace.actions_run.push(action_id.clone());
                    let events = sim.perform_action(action_id);
                    controller.record_action(action_id);
                    for ev in events {
                        emitted_all.insert(ev.clone());
                        trace.events_seen.push(ev.clone());
                        controller.record_event(&ev);
                    }
                    if let Some(expected) = &step.expected_event
                        && !emitted_all.contains(expected)
                    {
                        report.failures.push(format!(
                            "step '{}': action '{action_id}' did not emit expected event '{expected}'",
                            step.id
                        ));
                    }
                } else if let Some(event_id) = &step.advance_on_event {
                    if sim.trigger_event(event_id) {
                        emitted_all.insert(event_id.clone());
                        trace.events_seen.push(event_id.clone());
                        controller.record_event(event_id);
                    } else {
                        report.failures.push(format!(
                            "step '{}': event '{event_id}' was not emitted",
                            step.id
                        ));
                        controller.handle_event("tour-skip", "");
                    }
                }
                // If step did not advance (e.g. broken action wiring), stop spinning.
                if controller
                    .active_tour_step()
                    .is_some_and(|(_, sid, _)| sid == active_step_id)
                {
                    report.failures.push(format!(
                        "step '{}': did not advance after action/event",
                        step.id
                    ));
                    report.steps.push(trace);
                    break;
                }
            }
            StepKind::Check => {
                if sim.check_confirm(&step.id) {
                    controller.handle_event("tour-check-confirm", "");
                } else {
                    report.failures.push(format!(
                        "step '{}': check confirmation returned false",
                        step.id
                    ));
                    controller.handle_event("tour-skip", "");
                }
            }
        }

        report.steps.push(trace);
    }

    report.completed = controller.is_tour_completed(tour_id);
    if !report.completed && report.failures.is_empty() {
        report
            .failures
            .push(format!("tour '{tour_id}' did not reach completion"));
    }

    Ok(report)
}
