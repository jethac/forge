//! Guide Kit state machine, `GuideSink` view projection, `PracticeHook`, and event dispatch.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use crate::docking::{DockController, DockEvent, DockLayout, DockLayoutLibrary};
use crate::preferences::PreferenceStore;

use super::anchors::{AnchorRect, AnchorRegistry};
use super::manifest::{EmptyStateKind, GuideManifest, StepKind};
use super::persistence::{GuidePersistence, GuideProgress};
use super::placement::{
    CardSide, DEFAULT_CARD_HEIGHT, DEFAULT_CARD_WIDTH, DEFAULT_GAP, DEFAULT_MARGIN, center_card,
    place_card,
};
use super::search::{matches_role, search_manifest};

/// Default window ID used when none is specified.
pub const DEFAULT_WINDOW_ID: &str = "main";
/// Default window size fallback when a host has not reported window dimensions.
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
/// Banner copy shown while a practice-mode tour is active.
/// The least of a target that must be visible to point at it, in pixels.
const MIN_VISIBLE_TARGET: f32 = 12.0;
pub const DEFAULT_PRACTICE_BANNER: &str =
    "Practice mode — changes made during this lesson are discarded when you exit.";
/// Shown in the practice banner after a blocked action.
pub const BLOCKED_PRACTICE_BANNER: &str =
    "That action is off during practice. Exit practice to use it.";

/// View projection of a role option (mirrors Slint `GuideRoleOption`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideRoleOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub layout_id: String,
}

/// View projection of a checklist item (mirrors Slint `GuideChecklistItem`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideChecklistItemView {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub completed: bool,
    pub tour_id: String,
    pub action_id: String,
    pub kind: String,
}

/// View projection of a tour summary (mirrors Slint `GuideTourSummary`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideTourSummary {
    pub id: String,
    pub title: String,
    pub description: String,
    pub step_count: usize,
    pub completed: bool,
    pub practice: bool,
}

/// View projection of a problem-phrased help topic (mirrors Slint `GuideTopicItem`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideTopicItemView {
    pub id: String,
    pub question: String,
    pub answer: String,
    pub tour_id: String,
    pub anchor_id: String,
    pub action_id: String,
    pub terms: String,
}

/// View projection of a panel common task (mirrors Slint `GuideHelpTask`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideHelpTask {
    pub label: String,
    pub action_id: String,
    pub tour_id: String,
    pub anchor_id: String,
}

/// View projection of a keyboard shortcut (mirrors Slint `GuideShortcut`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideShortcutView {
    pub keys: String,
    pub description: String,
}

/// View projection of a visible beacon (mirrors Slint `GuideBeaconView`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideBeaconView {
    pub id: String,
    pub anchor_id: String,
    pub window_id: String,
    pub title: String,
    pub body: String,
    pub action_label: String,
    pub action_id: String,
    pub tour_id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// View projection of the spotlight overlay (mirrors Slint `GuideSpotlightView`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideSpotlightView {
    pub active: bool,
    pub window_id: String,
    pub tour_id: String,
    pub tour_title: String,
    pub step_id: String,
    pub step_index: usize,
    pub step_count: usize,
    pub kind: StepKind,
    pub title: String,
    pub body: String,
    pub prompt: String,
    pub check_prompt: String,
    pub practice_active: bool,
    pub can_back: bool,
    pub can_next: bool,
    pub target_visible: bool,
    pub target_x: f32,
    pub target_y: f32,
    pub target_w: f32,
    pub target_h: f32,
    pub card_x: f32,
    pub card_y: f32,
    pub card_w: f32,
    pub card_h: f32,
    pub card_side: CardSide,
}

/// Resolved empty-state view ready for rendering `HonestEmptyState`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmptyStateView {
    pub kind: EmptyStateKind,
    pub title: String,
    pub description: String,
    pub primary_label: String,
    pub primary_action_id: String,
    pub secondary_label: String,
    pub secondary_action_id: String,
    pub guide_topic_id: String,
}

/// Full pure-Rust view snapshot published to a [`GuideSink`] (mirrors Slint `ShellGuide`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideView {
    pub locale: String,
    pub active_panel_id: String,
    pub active_role_id: String,
    pub active_role_label: String,
    pub practice_active: bool,
    pub practice_banner: String,
    pub show_everything: bool,
    pub first_run_open: bool,
    pub help_open: bool,
    pub hub_open: bool,
    pub checklist_open: bool,
    pub roles: Vec<GuideRoleOption>,
    pub welcome_title: String,
    pub welcome_body: String,
    pub help_title: String,
    pub help_purpose: String,
    pub help_tasks: Vec<GuideHelpTask>,
    pub panel_shortcuts: Vec<GuideShortcutView>,
    pub global_shortcuts: Vec<GuideShortcutView>,
    pub help_tours: Vec<GuideTourSummary>,
    pub search_query: String,
    pub checklist: Vec<GuideChecklistItemView>,
    pub checklist_done: usize,
    pub checklist_total: usize,
    pub tours: Vec<GuideTourSummary>,
    pub topics: Vec<GuideTopicItemView>,
    pub spotlight: GuideSpotlightView,
    pub beacons: Vec<GuideBeaconView>,
}

/// Consumer sink receiving updated [`GuideView`] snapshots (analogous to `DockSink`).
pub trait GuideSink {
    fn publish(&self, view: &GuideView);
    /// Runs an application action through the window's command catalogue.
    /// Returns `false` when the sink has no window to run it in.
    fn run_action(&self, _action_id: &str) -> bool {
        false
    }
    /// Asks every mounted anchor to report again. Returns `false` when the
    /// sink has no anchors that can answer.
    fn refresh_anchors(&self, _serial: i32) -> bool {
        false
    }
}

/// The event the shell records when a person opens the help drawer.
pub const EVENT_HELP_OPENED: &str = "shell.help_opened";
/// The event the shell records when a person opens the docking layouts panel.
pub const EVENT_LAYOUTS_OPENED: &str = "shell.layouts_opened";
/// The event the shell records when a person opens the command palette.
pub const EVENT_PALETTE_OPENED: &str = "shell.palette_opened";
/// Events every window reports without application wiring.
pub const SHELL_EVENTS: [&str; 3] = [
    EVENT_HELP_OPENED,
    EVENT_LAYOUTS_OPENED,
    EVENT_PALETTE_OPENED,
];

/// How long mounted anchors get to answer a refresh before the rest are
/// treated as unmounted.
const ANCHOR_REFRESH_GRACE: std::time::Duration = std::time::Duration::from_millis(80);
/// How often anchors are re-checked while a spotlight is showing.
const ANCHOR_REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

/// One attached native window.
struct WindowSink {
    window_id: String,
    sink: Rc<dyn GuideSink>,
    last: Option<GuideView>,
}

/// No-op sink for headless tests and callers that poll [`GuideController::view`].
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopGuideSink;

impl GuideSink for NoopGuideSink {
    fn publish(&self, _view: &GuideView) {}
}

/// Application-supplied sandbox hook for practice-mode lessons.
pub trait PracticeHook {
    /// Enters a discardable sandbox for `tour_id`. Returning `Err` aborts entering practice.
    fn enter_sandbox(&self, tour_id: &str) -> Result<(), String>;
    /// Exits the sandbox, discarding all changes made during practice and restoring prior state.
    fn exit_sandbox_discard(&self, tour_id: &str);
    /// Returns `true` if `action_id` is a long/destructive job that must be blocked in practice.
    fn is_action_blocked(&self, action_id: &str) -> bool;
}

/// Default no-op practice hook that allows sandboxing without blocking actions.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopPracticeHook;

impl PracticeHook for NoopPracticeHook {
    fn enter_sandbox(&self, _tour_id: &str) -> Result<(), String> {
        Ok(())
    }

    fn exit_sandbox_discard(&self, _tour_id: &str) {}

    fn is_action_blocked(&self, _action_id: &str) -> bool {
        false
    }
}

#[derive(Clone, Debug)]
struct ActiveTour {
    tour_id: String,
    step_index: usize,
    practice: bool,
    completed_steps: BTreeSet<usize>,
    skipped_required_steps: BTreeSet<usize>,
}

#[derive(Clone, Debug)]
struct ShowMeTarget {
    anchor_id: String,
    title: String,
    body: String,
}

type ActionCallback = Rc<dyn Fn(&str)>;
type RoleLayoutCallback = Rc<dyn Fn(&str, &str)>;
type WindowSizeProvider = Rc<dyn Fn(&str) -> (f32, f32)>;

struct GuideState {
    manifest: GuideManifest,
    persistence: Option<GuidePersistence>,
    sinks: Vec<WindowSink>,
    docks: BTreeMap<String, DockController>,
    /// Layouts roles select by `layout_id`.
    role_layouts: BTreeMap<String, DockLayout>,
    /// The layout in place before the first role layout, for "show everything".
    layout_before_role: Option<DockLayout>,
    /// Every dock as it was when practice started.
    practice_docks: Vec<(String, DockLayoutLibrary)>,
    /// The window help, hub, checklist and first-run show in.
    surface_window: String,
    /// The window whose event is being handled.
    event_window: Option<String>,
    /// The panel last used in each window.
    window_panels: BTreeMap<String, String>,
    checklist_after_tour: bool,
    anchor_serial: i32,
    anchor_refresh_pending: bool,
    practice_hook: Rc<dyn PracticeHook>,
    action_callback: Option<ActionCallback>,
    role_layout_callback: Option<RoleLayoutCallback>,
    window_size_provider: Option<WindowSizeProvider>,
    window_sizes: BTreeMap<String, (f32, f32)>,
    anchors: AnchorRegistry,
    progress: GuideProgress,
    locale: String,
    default_window_id: String,
    active_panel_id: String,
    first_run_open: bool,
    help_open: bool,
    hub_open: bool,
    checklist_open: bool,
    search_query: String,
    practice_active: bool,
    practice_banner: String,
    active_tour: Option<ActiveTour>,
    show_me: Option<ShowMeTarget>,
    card_size: (f32, f32),
    last_view: GuideView,
}

/// Pure-Rust controller managing Guide Kit tours, beacons, checklists, help drawer,
/// guide hub search, practice mode, multi-window anchors, and private persistence.
#[derive(Clone)]
pub struct GuideController {
    state: Rc<RefCell<GuideState>>,
}

impl GuideController {
    /// Creates an in-memory controller without persistence.
    pub fn new(manifest: GuideManifest, sink: impl GuideSink + 'static) -> Self {
        Self::build(manifest, None, Rc::new(sink))
    }

    /// Creates a controller backed by `store` using namespace `"forge.guide"` version `1`.
    pub fn with_store(
        manifest: GuideManifest,
        store: Arc<dyn PreferenceStore>,
        sink: impl GuideSink + 'static,
    ) -> Self {
        let persistence = GuidePersistence::new(store);
        Self::build(manifest, Some(persistence), Rc::new(sink))
    }

    /// Creates a controller backed by an explicit [`GuidePersistence`] adapter.
    pub fn with_persistence(
        manifest: GuideManifest,
        persistence: GuidePersistence,
        sink: impl GuideSink + 'static,
    ) -> Self {
        Self::build(manifest, Some(persistence), Rc::new(sink))
    }

    fn build(
        manifest: GuideManifest,
        persistence: Option<GuidePersistence>,
        sink: Rc<dyn GuideSink>,
    ) -> Self {
        let progress = persistence
            .as_ref()
            .and_then(|p| p.load().ok())
            .unwrap_or_default();
        let locale = manifest.default_locale.clone();
        let first_run_open = !progress.first_run_seen;

        let mut state = GuideState {
            manifest,
            persistence,
            sinks: vec![WindowSink {
                window_id: DEFAULT_WINDOW_ID.to_owned(),
                sink,
                last: None,
            }],
            docks: BTreeMap::new(),
            role_layouts: BTreeMap::new(),
            layout_before_role: None,
            practice_docks: Vec::new(),
            surface_window: DEFAULT_WINDOW_ID.to_owned(),
            event_window: None,
            window_panels: BTreeMap::new(),
            checklist_after_tour: false,
            anchor_serial: 0,
            anchor_refresh_pending: false,
            practice_hook: Rc::new(NoopPracticeHook),
            action_callback: None,
            role_layout_callback: None,
            window_size_provider: None,
            window_sizes: BTreeMap::new(),
            anchors: AnchorRegistry::new(),
            progress,
            locale,
            default_window_id: DEFAULT_WINDOW_ID.to_owned(),
            active_panel_id: String::new(),
            first_run_open,
            help_open: false,
            hub_open: false,
            checklist_open: false,
            search_query: String::new(),
            practice_active: false,
            practice_banner: String::new(),
            active_tour: None,
            show_me: None,
            card_size: (DEFAULT_CARD_WIDTH, DEFAULT_CARD_HEIGHT),
            last_view: GuideView::default(),
        };
        state.publish();

        Self {
            state: Rc::new(RefCell::new(state)),
        }
    }

    /// Returns a cloned copy of the active manifest.
    pub fn manifest(&self) -> GuideManifest {
        self.state.borrow().manifest.clone()
    }

    /// Returns the most recently published [`GuideView`].
    pub fn view(&self) -> GuideView {
        self.state.borrow().last_view.clone()
    }

    /// Returns a snapshot of the persisted learning progress.
    pub fn progress(&self) -> GuideProgress {
        self.state.borrow().progress.clone()
    }

    /// Returns a snapshot clone of the anchor registry.
    pub fn anchors(&self) -> AnchorRegistry {
        self.state.borrow().anchors.clone()
    }

    /// Returns the currently active `(tour_id, step_id, step_index)`, if a tour is running.
    pub fn active_tour_step(&self) -> Option<(String, String, usize)> {
        let state = self.state.borrow();
        let active = state.active_tour.as_ref()?;
        let tour = state.manifest.tour(&active.tour_id)?;
        let step = tour.steps.get(active.step_index)?;
        Some((tour.id.clone(), step.id.clone(), active.step_index))
    }

    pub fn is_tour_completed(&self, tour_id: &str) -> bool {
        self.state
            .borrow()
            .progress
            .completed_tours
            .contains(tour_id)
    }

    pub fn is_checklist_completed(&self, item_id: &str) -> bool {
        self.state
            .borrow()
            .progress
            .completed_checklist
            .contains(item_id)
    }

    pub fn is_beacon_dismissed(&self, beacon_id: &str) -> bool {
        self.state
            .borrow()
            .progress
            .dismissed_beacons
            .contains(beacon_id)
    }

    pub fn has_seen_event(&self, event_id: &str) -> bool {
        self.state.borrow().progress.seen_events.contains(event_id)
    }

    pub fn is_practice_active(&self) -> bool {
        self.state.borrow().practice_active
    }

    pub fn is_action_blocked(&self, action_id: &str) -> bool {
        let state = self.state.borrow();
        state.practice_active && state.practice_hook.is_action_blocked(action_id)
    }

    /// Installs the callback invoked when the guide requests an application action.
    pub fn set_action_callback(&self, callback: impl Fn(&str) + 'static) {
        self.state.borrow_mut().action_callback = Some(Rc::new(callback));
    }

    /// Installs the callback invoked as `(role_id, layout_id)` when a role is selected.
    pub fn set_role_layout_callback(&self, callback: impl Fn(&str, &str) + 'static) {
        self.state.borrow_mut().role_layout_callback = Some(Rc::new(callback));
    }

    /// Installs the application's [`PracticeHook`] for sandboxed lessons.
    pub fn set_practice_hook(&self, hook: Rc<dyn PracticeHook>) {
        self.state.borrow_mut().practice_hook = hook;
    }

    /// Installs a dynamic window-size lookup callback `(width, height)`.
    pub fn set_window_size_provider(&self, provider: impl Fn(&str) -> (f32, f32) + 'static) {
        let mut state = self.state.borrow_mut();
        state.window_size_provider = Some(Rc::new(provider));
        state.publish();
    }

    /// Sets the logical window dimensions used for spotlight placement in `window_id`.
    pub fn set_window_size(&self, window_id: &str, width: f32, height: f32) {
        let mut state = self.state.borrow_mut();
        state
            .window_sizes
            .insert(window_id.to_owned(), (width, height));
        state.publish();
    }

    /// Sets the spotlight card preferred dimensions for placement calculations.
    pub fn set_card_size(&self, width: f32, height: f32) {
        let mut state = self.state.borrow_mut();
        state.card_size = (width, height);
        state.publish();
    }

    /// Sets the active UI locale and republishes.
    pub fn set_locale(&self, locale: impl Into<String>) {
        let mut state = self.state.borrow_mut();
        state.locale = locale.into();
        state.publish();
    }

    /// Sets the preferred default window ID when resolving anchors across windows.
    pub fn set_default_window_id(&self, window_id: impl Into<String>) {
        let mut state = self.state.borrow_mut();
        let window_id = window_id.into();
        let old = std::mem::replace(&mut state.default_window_id, window_id.clone());
        if state.surface_window == old {
            state.surface_window = window_id.clone();
        }
        for entry in &mut state.sinks {
            if entry.window_id == old {
                entry.window_id = window_id.clone();
            }
        }
        state.publish();
    }

    /// Adds a native window. Tours, beacons and the practice banner follow
    /// their targets into it; help, hub and checklist open where they are asked for.
    pub fn attach_window(&self, window_id: &str, sink: impl GuideSink + 'static) {
        let mut state = self.state.borrow_mut();
        state.sinks.retain(|entry| entry.window_id != window_id);
        state.sinks.push(WindowSink {
            window_id: window_id.to_owned(),
            sink: Rc::new(sink),
            last: None,
        });
        state.publish();
    }

    /// Forgets a closed window: its anchors, dock and size. Anything shown in
    /// it moves to the default window.
    pub fn detach_window(&self, window_id: &str) {
        let mut state = self.state.borrow_mut();
        if window_id != state.default_window_id {
            state.sinks.retain(|entry| entry.window_id != window_id);
        }
        state.docks.remove(window_id);
        state.window_sizes.remove(window_id);
        state.window_panels.remove(window_id);
        state.anchors.clear_window(window_id);
        if state.surface_window == window_id {
            state.surface_window = state.default_window_id.clone();
        }
        state.publish();
    }

    /// The attached windows, in the order they were attached.
    pub fn window_ids(&self) -> Vec<String> {
        let state = self.state.borrow();
        state.sinks.iter().map(|e| e.window_id.clone()).collect()
    }

    /// Connects a window's docking workspace. Role layouts apply to it, tour
    /// steps bring their panel to the front of its tabs, targets are clipped
    /// to the panel that shows them, and practice restores its layout.
    pub fn attach_dock(&self, window_id: &str, dock: &DockController) {
        let mut state = self.state.borrow_mut();
        state.docks.insert(window_id.to_owned(), dock.clone());
        state.publish();
    }

    /// Registers the layout a role's `layout_id` selects.
    pub fn add_role_layout(&self, layout_id: impl Into<String>, layout: DockLayout) {
        let mut state = self.state.borrow_mut();
        state.role_layouts.insert(layout_id.into(), layout);
    }

    /// Layout ids a role can select: registered ones and the layouts the
    /// person has saved by name.
    pub fn layout_ids(&self) -> BTreeSet<String> {
        let state = self.state.borrow();
        let mut ids: BTreeSet<String> = state.role_layouts.keys().cloned().collect();
        if let Some(dock) = state.docks.get(&state.default_window_id) {
            ids.extend(dock.library().layouts.into_keys());
        }
        ids
    }

    /// The anchors a person can see now, clipped to the panels that show
    /// them. Hidden tabs and anything scrolled away are left out.
    pub fn visible_anchors(&self) -> Vec<AnchorRect> {
        let state = self.state.borrow();
        state
            .anchors
            .all()
            .into_iter()
            .filter_map(|rect| state.visible_part(rect, state.panel_of_anchor(&rect.anchor_id)))
            .collect()
    }

    /// Panels registered with the attached docks.
    pub fn panel_ids(&self) -> BTreeSet<String> {
        let state = self.state.borrow();
        state.docks.values().flat_map(|d| d.panel_ids()).collect()
    }

    /// Registers or updates an anchor reported by a window.
    pub fn report_anchor(&self, rect: AnchorRect) {
        let mut state = self.state.borrow_mut();
        let serial = state.anchor_serial;
        state
            .anchors
            .mark_seen(&rect.window_id, &rect.anchor_id, serial);
        state.anchors.register(rect);
        state.publish();
    }

    /// Removes an anchor from a specific window.
    pub fn unmount_anchor(&self, window_id: &str, anchor_id: &str) {
        let mut state = self.state.borrow_mut();
        state.anchors.unmount(window_id, anchor_id);
        state.publish();
    }

    /// Removes all anchors belonging to a window (for example on window close).
    pub fn clear_window_anchors(&self, window_id: &str) {
        let mut state = self.state.borrow_mut();
        state.anchors.clear_window(window_id);
        state.publish();
    }

    /// Resolves localized empty-state copy and actions for `kind` (and optional panel override).
    pub fn empty_state_view(&self, kind: EmptyStateKind, panel_id: Option<&str>) -> EmptyStateView {
        let state = self.state.borrow();
        let locale = &state.locale;
        let spec = state.manifest.empty_state(kind, panel_id);
        EmptyStateView {
            kind,
            title: spec.title.resolve(locale).to_owned(),
            description: spec.description.resolve(locale).to_owned(),
            primary_label: spec
                .primary_label
                .as_ref()
                .map(|l| l.resolve(locale).to_owned())
                .unwrap_or_default(),
            primary_action_id: spec.primary_action_id.clone().unwrap_or_default(),
            secondary_label: spec
                .secondary_label
                .as_ref()
                .map(|l| l.resolve(locale).to_owned())
                .unwrap_or_default(),
            secondary_action_id: spec.secondary_action_id.clone().unwrap_or_default(),
            guide_topic_id: spec.guide_topic_id.clone().unwrap_or_default(),
        }
    }

    /// Runs `action_id` for the guide: through the callback set with
    /// [`set_action_callback`](Self::set_action_callback), or else through the
    /// command catalogue of the window the request came from.
    ///
    /// Returns `false` if practice mode blocks it or nothing could run it.
    pub fn run_action(&self, action_id: &str) -> bool {
        if self.block_action(action_id) {
            return false;
        }
        let (callback, sink) = {
            let state = self.state.borrow();
            let window = state
                .event_window
                .as_ref()
                .unwrap_or(&state.default_window_id);
            let sink = state
                .sinks
                .iter()
                .find(|entry| entry.window_id == *window)
                .or_else(|| state.sinks.first())
                .map(|entry| entry.sink.clone());
            (state.action_callback.clone(), sink)
        };
        if let Some(callback) = callback {
            callback(action_id);
            return true;
        }
        sink.is_some_and(|sink| sink.run_action(action_id))
    }

    /// Whether practice mode turns `action_id` off. When it does, the practice
    /// banner says so, so a blocked control never looks broken.
    pub fn block_action(&self, action_id: &str) -> bool {
        if !self.is_action_blocked(action_id) {
            return false;
        }
        let mut state = self.state.borrow_mut();
        state.practice_banner = BLOCKED_PRACTICE_BANNER.to_owned();
        state.publish();
        true
    }

    /// Makes `panel_id` the panel in use in `window_id`: help describes it and
    /// "visit this panel" checklist items complete.
    pub fn set_active_panel(&self, window_id: &str, panel_id: &str) {
        self.activate_panel(window_id, panel_id, true);
    }

    /// Makes `panel_id` the panel help describes in `window_id`, because the
    /// pointer rests over it. That is not a visit: no checklist item completes.
    pub fn hover_panel(&self, window_id: &str, panel_id: &str) {
        self.activate_panel(window_id, panel_id, false);
    }

    fn activate_panel(&self, window_id: &str, panel_id: &str, visit: bool) {
        let mut state = self.state.borrow_mut();
        let current = state.active_panel_id == panel_id
            && state.window_panels.get(window_id).map(String::as_str) == Some(panel_id);
        if current && !visit {
            return;
        }
        state
            .window_panels
            .insert(window_id.to_owned(), panel_id.to_owned());
        state.active_panel_id = panel_id.to_owned();
        let matched: Vec<String> = state
            .manifest
            .checklist
            .iter()
            .filter(|item| visit && item.complete_on_panel.as_deref() == Some(panel_id))
            .map(|item| item.id.clone())
            .collect();
        let mut changed = false;
        for id in matched {
            changed |= state.progress.completed_checklist.insert(id);
        }
        if changed {
            state.persist();
        }
        if changed || !current {
            state.publish();
        }
    }

    /// Dispatches an event raised by `window_id`'s own guide components.
    pub fn handle_window_event(&self, window_id: &str, kind: &str, arg: &str) -> bool {
        let previous = {
            let mut state = self.state.borrow_mut();
            // Asking for a surface in another window brings it there.
            if matches!(
                kind,
                "open-help"
                    | "toggle-help"
                    | "open-hub"
                    | "toggle-hub"
                    | "open-checklist"
                    | "toggle-checklist"
                    | "open-first-run"
            ) && state.surface_window != window_id
            {
                state.surface_window = window_id.to_owned();
                match kind {
                    "toggle-help" => state.help_open = false,
                    "toggle-hub" => state.hub_open = false,
                    "toggle-checklist" => state.checklist_open = false,
                    _ => {}
                }
            }
            state.event_window.replace(window_id.to_owned())
        };
        let handled = if kind == "set-active-panel" {
            self.set_active_panel(window_id, arg);
            true
        } else if kind == "hover-panel" {
            self.hover_panel(window_id, arg);
            true
        } else {
            self.handle_event(kind, arg)
        };
        self.state.borrow_mut().event_window = previous;
        handled
    }

    /// Ends practice for `tour_id`: docks return to the layouts they had, then
    /// the application discards its own changes.
    fn leave_practice(&self, tour_id: &str) {
        let (hook, docks) = {
            let mut state = self.state.borrow_mut();
            let saved = std::mem::take(&mut state.practice_docks);
            let docks: Vec<(DockController, DockLayoutLibrary)> = saved
                .into_iter()
                .filter_map(|(id, library)| Some((state.docks.get(&id)?.clone(), library)))
                .collect();
            (state.practice_hook.clone(), docks)
        };
        hook.exit_sandbox_discard(tour_id);
        for (dock, library) in docks {
            dock.restore_library(library);
        }
    }

    /// Brings the panel of the current target to the front of its tabs and
    /// re-checks which anchors are still mounted.
    fn follow_target(&self) {
        let (panel, dock) = {
            let state = self.state.borrow();
            let panel = state.target_panel();
            let dock = panel.as_deref().and_then(|panel| {
                state
                    .docks
                    .values()
                    .find(|dock| dock.owned_panel_ids().iter().any(|id| id == panel))
                    .cloned()
            });
            (panel, dock)
        };
        if let (Some(panel), Some(dock)) = (panel, dock) {
            if dock.maximized().is_some_and(|id| id != panel) {
                dock.handle(DockEvent::Restore);
            }
            let hidden = dock
                .view()
                .panels
                .iter()
                .any(|view| view.id == panel && !view.visible);
            if hidden {
                let _ = dock.activate(&panel);
                self.state.borrow_mut().publish();
            }
        }
        self.refresh_anchors();
    }

    /// Asks mounted anchors to report again and drops the ones that do not:
    /// Slint has no callback for an element going away.
    pub fn refresh_anchors(&self) {
        let (serial, sinks) = {
            let mut state = self.state.borrow_mut();
            if state.anchor_refresh_pending {
                return;
            }
            state.anchor_serial = state.anchor_serial.wrapping_add(1);
            let sinks: Vec<(String, Rc<dyn GuideSink>)> = state
                .sinks
                .iter()
                .map(|entry| (entry.window_id.clone(), entry.sink.clone()))
                .collect();
            (state.anchor_serial, sinks)
        };
        let asked: Vec<String> = sinks
            .into_iter()
            .filter(|(_, sink)| sink.refresh_anchors(serial))
            .map(|(id, _)| id)
            .collect();
        if asked.is_empty() {
            return;
        }
        self.state.borrow_mut().anchor_refresh_pending = true;
        let weak = Rc::downgrade(&self.state);
        slint::Timer::single_shot(ANCHOR_REFRESH_GRACE, move || {
            let Some(state) = weak.upgrade() else { return };
            GuideController { state }.finish_anchor_refresh(&asked, serial);
        });
    }

    fn finish_anchor_refresh(&self, windows: &[String], serial: i32) {
        let (left_practice, showing) = {
            let mut state = self.state.borrow_mut();
            state.anchor_refresh_pending = false;
            for window in windows {
                state.anchors.drop_unseen(window, serial);
            }
            let exit = state.skip_missing_target();
            state.publish();
            (exit, state.active_tour.is_some() || state.show_me.is_some())
        };
        if let Some(tour_id) = left_practice {
            self.leave_practice(&tour_id);
        }
        if showing {
            let weak = Rc::downgrade(&self.state);
            slint::Timer::single_shot(ANCHOR_REFRESH_INTERVAL, move || {
                let Some(state) = weak.upgrade() else { return };
                let controller = GuideController { state };
                let showing = {
                    let state = controller.state.borrow();
                    state.active_tour.is_some() || state.show_me.is_some()
                };
                if showing {
                    controller.refresh_anchors();
                }
            });
        }
    }

    /// Records that the application executed `action_id`.
    ///
    /// Advances the active tour (including follow-along catch-up to later steps)
    /// and completes checklist items keyed on `complete_on_action`.
    pub fn record_action(&self, action_id: &str) {
        if action_id.trim().is_empty() {
            return;
        }
        let before = self.state.borrow().target_key();
        let mut exit_practice_tour = None;
        let mut changed = false;
        {
            let mut state = self.state.borrow_mut();

            // Checklist milestones keyed on action.
            let matched_items: Vec<String> = state
                .manifest
                .checklist
                .iter()
                .filter(|item| item.complete_on_action.as_deref() == Some(action_id))
                .map(|item| item.id.clone())
                .collect();
            for id in matched_items {
                if state.progress.completed_checklist.insert(id) {
                    changed = true;
                }
            }

            // Active tour progression + follow-along catch-up.
            if let Some(tour_exit) = state.advance_tour_for_trigger(Some(action_id), None) {
                exit_practice_tour = Some(tour_exit);
            }

            if changed {
                state.persist();
            }
            state.publish();
        }
        if let Some(tour_id) = exit_practice_tour {
            self.leave_practice(&tour_id);
        }
        self.after_target_change(before);
    }

    /// Records a real application domain event `event_id`.
    ///
    /// Advances the active tour (including follow-along catch-up to later steps),
    /// completes event-driven checklist milestones, and suppresses beacons whose
    /// `show_when_event_missing` matches `event_id`.
    pub fn record_event(&self, event_id: &str) {
        if event_id.trim().is_empty() {
            return;
        }
        let before = self.state.borrow().target_key();
        let mut exit_practice_tour = None;
        {
            let mut state = self.state.borrow_mut();
            // Only events the manifest names are kept, so an application
            // event can never put anything else in the stored progress.
            if state.manifest.references_event(event_id) {
                state.progress.seen_events.insert(event_id.to_owned());
            }

            // Event-driven checklist milestones.
            let matched_items: Vec<String> = state
                .manifest
                .checklist
                .iter()
                .filter(|item| item.complete_on_event.as_deref() == Some(event_id))
                .map(|item| item.id.clone())
                .collect();
            for id in matched_items {
                state.progress.completed_checklist.insert(id);
            }

            if let Some(tour_exit) = state.advance_tour_for_trigger(None, Some(event_id)) {
                exit_practice_tour = Some(tour_exit);
            }

            state.persist();
            state.publish();
        }
        if let Some(tour_id) = exit_practice_tour {
            self.leave_practice(&tour_id);
        }
        self.after_target_change(before);
    }

    /// Clears only persisted guide progress and reopens clean defaults.
    pub fn reset_guide(&self) {
        let exit_practice_tour = {
            let mut state = self.state.borrow_mut();
            let practice_tour = if state.practice_active {
                state.active_tour.as_ref().map(|t| t.tour_id.clone())
            } else {
                None
            };
            if let Some(p) = &state.persistence {
                let _ = p.reset();
            }
            state.progress = GuideProgress::default();
            state.active_tour = None;
            state.show_me = None;
            state.practice_active = false;
            state.practice_banner.clear();
            state.search_query.clear();
            state.help_open = false;
            state.hub_open = false;
            state.checklist_open = false;
            state.first_run_open = true;
            state.publish();
            practice_tour
        };
        if let Some(tour_id) = exit_practice_tour {
            self.leave_practice(&tour_id);
        }
    }

    /// Dispatches a `ShellGuide.event(kind, arg)` string protocol event.
    ///
    /// Returns `true` if `kind` was recognized and handled.
    pub fn handle_event(&self, kind: &str, arg: &str) -> bool {
        let before = self.state.borrow().target_key();
        let handled = self.dispatch_event(kind, arg);
        self.after_target_change(before);
        handled
    }

    fn after_target_change(&self, before: Option<String>) {
        let after = self.state.borrow().target_key();
        if after.is_some() && after != before {
            self.follow_target();
        }
    }

    /// Applies the layout registered (or saved by the person) under `layout_id`.
    fn apply_role_layout(&self, layout_id: &str) {
        let (dock, layout) = {
            let mut state = self.state.borrow_mut();
            let Some(dock) = state.docks.get(&state.default_window_id).cloned() else {
                return;
            };
            let library = dock.library();
            let saved = library.layouts.get(layout_id).cloned();
            let Some(layout) = saved.or_else(|| state.role_layouts.get(layout_id).cloned()) else {
                return;
            };
            state.layout_before_role.get_or_insert(library.current);
            (dock, layout)
        };
        dock.apply_layout(&layout);
    }

    fn dispatch_event(&self, kind: &str, arg: &str) -> bool {
        match kind {
            "open-help" => {
                {
                    let mut state = self.state.borrow_mut();
                    state.choose_help_panel(arg);
                    state.help_open = true;
                    state.publish();
                }
                self.record_event(EVENT_HELP_OPENED);
                true
            }
            "close-help" => {
                let mut state = self.state.borrow_mut();
                state.help_open = false;
                state.publish();
                true
            }
            "toggle-help" => {
                if !self.state.borrow().help_open {
                    return self.handle_event("open-help", arg);
                }
                self.handle_event("close-help", "")
            }
            "record-action" => {
                self.record_action(arg);
                true
            }
            "record-event" => {
                self.record_event(arg);
                true
            }
            "open-checklist-item" => {
                let (tour, action, panel) = {
                    let state = self.state.borrow();
                    let Some(item) = state.manifest.checklist_item(arg) else {
                        return false;
                    };
                    (
                        item.tour_id.clone(),
                        item.action_id.clone(),
                        item.panel_id.clone(),
                    )
                };
                if let Some(tour) = tour {
                    self.handle_event("start-tour", &tour)
                } else if let Some(action) = action {
                    self.run_action(&action)
                } else if let Some(panel) = panel {
                    let docks: Vec<DockController> =
                        self.state.borrow().docks.values().cloned().collect();
                    docks.iter().any(|dock| dock.activate(&panel).is_ok())
                } else {
                    false
                }
            }
            "open-hub" => {
                let mut state = self.state.borrow_mut();
                state.hub_open = true;
                state.publish();
                true
            }
            "close-hub" => {
                let mut state = self.state.borrow_mut();
                state.hub_open = false;
                state.publish();
                true
            }
            "toggle-hub" => {
                let mut state = self.state.borrow_mut();
                state.hub_open = !state.hub_open;
                state.publish();
                true
            }
            "open-checklist" => {
                let mut state = self.state.borrow_mut();
                state.checklist_open = true;
                state.publish();
                true
            }
            "close-checklist" => {
                let mut state = self.state.borrow_mut();
                state.checklist_open = false;
                state.publish();
                true
            }
            "toggle-checklist" => {
                let mut state = self.state.borrow_mut();
                state.checklist_open = !state.checklist_open;
                state.publish();
                true
            }
            "open-first-run" => {
                let mut state = self.state.borrow_mut();
                state.first_run_open = true;
                state.publish();
                true
            }
            "dismiss-first-run" => {
                let mut state = self.state.borrow_mut();
                state.first_run_open = false;
                state.progress.first_run_seen = true;
                state.checklist_open = !state.manifest.checklist.is_empty();
                state.persist();
                state.publish();
                true
            }
            "first-run-start" => {
                let tour_id = {
                    let mut state = self.state.borrow_mut();
                    state.first_run_open = false;
                    state.progress.first_run_seen = true;
                    state.checklist_open = !state.manifest.checklist.is_empty();
                    let role_id = if !arg.is_empty() {
                        Some(arg)
                    } else {
                        state.progress.active_role_id.as_deref()
                    };
                    let tour = role_id
                        .and_then(|rid| state.manifest.role(rid))
                        .and_then(|r| r.welcome_tour_id.clone())
                        .or_else(|| state.manifest.tours.first().map(|t| t.id.clone()));
                    state.persist();
                    state.publish();
                    tour
                };
                if let Some(tid) = tour_id {
                    self.handle_event("start-tour", &tid)
                } else {
                    true
                }
            }
            "open-topic" => {
                let (anchor_id, tour_id, action_id, question) = {
                    let state = self.state.borrow();
                    let Some(topic) = state.manifest.topic(arg) else {
                        return false;
                    };
                    (
                        topic.anchor_id.clone(),
                        topic.tour_id.clone(),
                        topic.action_id.clone(),
                        topic.question.resolve(&state.locale).to_owned(),
                    )
                };
                if let Some(aid) = anchor_id {
                    self.handle_event("show-me", &aid)
                } else if let Some(tid) = tour_id {
                    self.handle_event("start-tour", &tid)
                } else if let Some(act) = action_id {
                    self.run_action(&act);
                    true
                } else {
                    let mut state = self.state.borrow_mut();
                    state.hub_open = true;
                    state.search_query = question;
                    state.publish();
                    true
                }
            }
            "select-role" => {
                let layout_cb;
                let selected_layout;
                {
                    let mut state = self.state.borrow_mut();
                    let Some(role) = state.manifest.role(arg) else {
                        return false;
                    };
                    selected_layout = role.layout_id.clone();
                    state.progress.active_role_id = Some(arg.to_owned());
                    state.progress.show_everything = false;
                    state.progress.first_run_seen = true;
                    layout_cb = state.role_layout_callback.clone();
                    state.persist();
                    state.publish();
                }
                self.apply_role_layout(&selected_layout);
                if let Some(cb) = layout_cb {
                    cb(arg, &selected_layout);
                }
                true
            }
            "show-everything" => {
                let (restore, dock) = {
                    let mut state = self.state.borrow_mut();
                    let value = match arg {
                        "" | "true" | "1" => true,
                        "false" | "0" => false,
                        _ => !state.progress.show_everything,
                    };
                    state.progress.show_everything = value;
                    state.persist();
                    state.publish();
                    let restore = value.then(|| state.layout_before_role.take()).flatten();
                    (restore, state.docks.get(&state.default_window_id).cloned())
                };
                if let (Some(layout), Some(dock)) = (restore, dock) {
                    dock.apply_layout(&layout);
                }
                true
            }
            "start-tour" => {
                let practised = match self.state.borrow().manifest.tour(arg) {
                    Some(tour) => tour.practice_allowed,
                    None => return false,
                };
                // Every button that starts a lesson sends this, so a practice
                // lesson can never run against the person's real work.
                if practised {
                    return self.handle_event("start-practice", arg);
                }
                let exit_practice_tour = {
                    let mut state = self.state.borrow_mut();
                    let old_practice = if state.practice_active {
                        state.active_tour.as_ref().map(|t| t.tour_id.clone())
                    } else {
                        None
                    };
                    state.practice_active = false;
                    state.practice_banner.clear();
                    state.start_tour_internal(arg, false);
                    state.publish();
                    old_practice
                };
                if let Some(tour_id) = exit_practice_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "start-practice" => {
                let (hook, allowed) = {
                    let state = self.state.borrow();
                    let Some(tour) = state.manifest.tour(arg) else {
                        return false;
                    };
                    (state.practice_hook.clone(), tour.practice_allowed)
                };
                if !allowed {
                    return false;
                }
                // A lesson already being practised ends (and restores) first.
                if self.is_practice_active() {
                    self.handle_event("exit-practice", "");
                }
                if hook.enter_sandbox(arg).is_err() {
                    return false;
                }
                let started = {
                    let mut state = self.state.borrow_mut();
                    state.practice_docks = state
                        .docks
                        .iter()
                        .map(|(id, dock)| (id.clone(), dock.library()))
                        .collect();
                    state.practice_active = true;
                    state.practice_banner = DEFAULT_PRACTICE_BANNER.to_owned();
                    state.start_tour_internal(arg, true);
                    state.publish();
                    state.active_tour.is_some()
                };
                if !started {
                    self.leave_practice(arg);
                }
                started
            }
            "exit-practice" => {
                let exit_tour = {
                    let mut state = self.state.borrow_mut();
                    let tour_id = state.active_tour.as_ref().map(|t| t.tour_id.clone());
                    let was_practice = state.practice_active;
                    state.practice_active = false;
                    state.practice_banner.clear();
                    if was_practice {
                        state.active_tour = None;
                    }
                    state.publish();
                    if was_practice { tour_id } else { None }
                };
                if let Some(tour_id) = exit_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "tour-next" => {
                let exit_practice_tour = {
                    let mut state = self.state.borrow_mut();
                    if state.show_me.is_some() {
                        state.show_me = None;
                        state.publish();
                        return true;
                    }
                    let exit = state.tour_next();
                    state.publish();
                    exit
                };
                if let Some(tour_id) = exit_practice_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "tour-back" => {
                let mut state = self.state.borrow_mut();
                state.tour_back();
                state.publish();
                true
            }
            "tour-skip" => {
                let exit_practice_tour = {
                    let mut state = self.state.borrow_mut();
                    let exit = state.tour_skip();
                    state.publish();
                    exit
                };
                if let Some(tour_id) = exit_practice_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "tour-cancel" => {
                let exit_practice_tour = {
                    let mut state = self.state.borrow_mut();
                    let practice_tour = if state.practice_active {
                        state.active_tour.as_ref().map(|t| t.tour_id.clone())
                    } else {
                        None
                    };
                    state.active_tour = None;
                    state.show_me = None;
                    state.practice_active = false;
                    state.practice_banner.clear();
                    state.publish();
                    practice_tour
                };
                if let Some(tour_id) = exit_practice_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "tour-check-confirm" => {
                let exit_practice_tour = {
                    let mut state = self.state.borrow_mut();
                    let exit = state.tour_check_confirm();
                    state.publish();
                    exit
                };
                if let Some(tour_id) = exit_practice_tour {
                    self.leave_practice(&tour_id);
                }
                true
            }
            "run-action" => {
                self.run_action(arg);
                true
            }
            "show-me" => {
                // Pointing at something else ends a lesson, and its sandbox.
                if self.is_practice_active() {
                    self.handle_event("exit-practice", "");
                }
                let mut state = self.state.borrow_mut();
                let Some(rect) = state
                    .anchors
                    .find_preferred(arg, &state.default_window_id)
                    .cloned()
                else {
                    return false;
                };
                let label = if rect.label.trim().is_empty() {
                    arg.to_owned()
                } else {
                    rect.label.clone()
                };
                state.active_tour = None;
                state.help_open = false;
                state.hub_open = false;
                state.show_me = Some(ShowMeTarget {
                    anchor_id: arg.to_owned(),
                    title: label,
                    body: format!("Look here in the \"{}\" window.", rect.window_id),
                });
                state.publish();
                true
            }
            "complete-checklist" => {
                let mut state = self.state.borrow_mut();
                let Some(item) = state.manifest.checklist_item(arg) else {
                    return false;
                };
                // Event-driven milestones cannot be spoofed manually.
                if let Some(required_event) = &item.complete_on_event
                    && !state.progress.seen_events.contains(required_event)
                {
                    return false;
                }
                if state.progress.completed_checklist.insert(arg.to_owned()) {
                    state.persist();
                }
                state.publish();
                true
            }
            "dismiss-beacon" => {
                let mut state = self.state.borrow_mut();
                if state.manifest.beacon(arg).is_none() {
                    return false;
                }
                if state.progress.dismissed_beacons.insert(arg.to_owned()) {
                    state.persist();
                }
                state.publish();
                true
            }
            "beacon-action" => {
                let (action_id, tour_id) = {
                    let state = self.state.borrow();
                    let Some(beacon) = state.manifest.beacon(arg) else {
                        return false;
                    };
                    (beacon.action_id.clone(), beacon.tour_id.clone())
                };
                if let Some(aid) = action_id {
                    self.run_action(&aid);
                } else if let Some(tid) = tour_id {
                    return self.handle_event("start-tour", &tid);
                }
                true
            }
            "search-changed" => {
                // Privacy invariant: search queries live in memory ONLY and are never persisted.
                let mut state = self.state.borrow_mut();
                state.search_query = arg.to_owned();
                state.publish();
                true
            }
            "reset-guide" => {
                self.reset_guide();
                true
            }
            "set-active-panel" => {
                let window = {
                    let state = self.state.borrow();
                    state
                        .event_window
                        .clone()
                        .unwrap_or_else(|| state.default_window_id.clone())
                };
                self.set_active_panel(&window, arg);
                true
            }
            _ => false,
        }
    }
}

impl GuideState {
    fn persist(&self) {
        if let Some(persistence) = &self.persistence {
            let _ = persistence.save(&self.progress);
        }
    }

    /// Identifies what the spotlight points at, to notice when it moves on.
    fn target_key(&self) -> Option<String> {
        if let Some(show_me) = &self.show_me {
            return Some(format!("show-me/{}", show_me.anchor_id));
        }
        self.active_tour
            .as_ref()
            .map(|tour| format!("tour/{}/{}", tour.tour_id, tour.step_index))
    }

    fn active_step(&self) -> Option<&super::manifest::TourStepSpec> {
        let active = self.active_tour.as_ref()?;
        self.manifest
            .tour(&active.tour_id)?
            .steps
            .get(active.step_index)
    }

    /// The panel that holds the spotlight's target, as the manifest places it.
    fn target_panel(&self) -> Option<String> {
        if let Some(show_me) = &self.show_me {
            return self.panel_of_anchor(&show_me.anchor_id).map(str::to_owned);
        }
        self.active_step()?.panel_id.clone()
    }

    fn panel_of_anchor(&self, anchor_id: &str) -> Option<&str> {
        self.manifest
            .tours
            .iter()
            .flat_map(|tour| &tour.steps)
            .find(|step| step.anchor_id.as_deref() == Some(anchor_id) && step.panel_id.is_some())
            .and_then(|step| step.panel_id.as_deref())
    }

    /// The part of `rect` a person can see: clipped to the panel that shows
    /// it. `None` when the panel is a hidden tab or it is scrolled away.
    fn visible_part(&self, rect: &AnchorRect, panel_id: Option<&str>) -> Option<AnchorRect> {
        if !rect.is_renderable() {
            return None;
        }
        let (Some(panel_id), Some(dock)) = (panel_id, self.docks.get(&rect.window_id)) else {
            return Some(rect.clone());
        };
        let area = dock.panel_window_rect(panel_id)?;
        let (left, top) = (rect.x.max(area.0), rect.y.max(area.1));
        let right = (rect.x + rect.width).min(area.0 + area.2);
        let bottom = (rect.y + rect.height).min(area.1 + area.3);
        // A sliver is not something to point at.
        (right - left >= MIN_VISIBLE_TARGET.min(rect.width)
            && bottom - top >= MIN_VISIBLE_TARGET.min(rect.height))
        .then(|| AnchorRect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
            ..rect.clone()
        })
    }

    /// The anchor as it can be seen now, in whichever window shows it.
    fn find_target(&self, anchor_id: &str, panel_id: Option<&str>) -> Option<AnchorRect> {
        let default = self
            .anchors
            .get(&self.default_window_id, anchor_id)
            .and_then(|rect| self.visible_part(rect, panel_id));
        default.or_else(|| {
            self.anchors
                .all()
                .into_iter()
                .filter(|rect| rect.anchor_id == anchor_id)
                .find_map(|rect| self.visible_part(rect, panel_id))
        })
    }

    /// Whether some window owns `panel_id` but shows another tab over it.
    fn panel_can_be_revealed(&self, panel_id: &str) -> bool {
        self.docks.values().any(|dock| {
            dock.owned_panel_ids().iter().any(|id| id == panel_id)
                && dock.panel_window_rect(panel_id).is_none()
        })
    }

    /// Moves on when the current step's control has gone away.
    fn skip_missing_target(&mut self) -> Option<String> {
        if let Some(show_me) = &self.show_me {
            let id = show_me.anchor_id.clone();
            if self.anchors.find_any(&id).is_none() {
                self.show_me = None;
            }
            return None;
        }
        let step = self.active_step()?;
        let (anchor, panel, skip) = (
            step.anchor_id.clone(),
            step.panel_id.clone(),
            step.skip_if_unmounted,
        );
        if self.is_step_mountable(anchor.as_deref(), panel.as_deref(), skip) {
            return None;
        }
        self.tour_skip()
    }

    /// Help describes `requested` when it names a panel, else the panel last
    /// used in the window help opens in, else the first panel that window shows.
    fn choose_help_panel(&mut self, requested: &str) {
        let window = self
            .event_window
            .clone()
            .unwrap_or_else(|| self.default_window_id.clone());
        let panel = if self.manifest.panel(requested).is_some() {
            Some(requested.to_owned())
        } else {
            self.docks
                .get(&window)
                .and_then(|dock| {
                    let used = self.window_panels.get(&window);
                    let shown: Vec<String> = dock
                        .view()
                        .panels
                        .into_iter()
                        .filter(|panel| panel.visible)
                        .map(|panel| panel.id)
                        .collect();
                    used.filter(|id| shown.contains(id))
                        .cloned()
                        .or_else(|| shown.into_iter().next())
                })
                .or_else(|| self.window_panels.get(&window).cloned())
        };
        if let Some(panel) = panel {
            self.active_panel_id = panel;
        }
    }

    fn window_size_for(&self, window_id: &str) -> (f32, f32) {
        if let Some(provider) = &self.window_size_provider {
            let (w, h) = provider(window_id);
            if w > 0.0 && h > 0.0 {
                return (w, h);
            }
        }
        self.window_sizes
            .get(window_id)
            .copied()
            .unwrap_or(DEFAULT_WINDOW_SIZE)
    }

    fn is_step_mountable(
        &self,
        anchor_id: Option<&str>,
        panel_id: Option<&str>,
        skip_if_unmounted: bool,
    ) -> bool {
        if !skip_if_unmounted {
            return true;
        }
        let Some(anchor_id) = anchor_id else {
            return true;
        };
        self.find_target(anchor_id, panel_id).is_some()
            || (self.anchors.find_any(anchor_id).is_some()
                && panel_id.is_some_and(|panel| self.panel_can_be_revealed(panel)))
    }

    fn find_next_mountable(&self, tour_id: &str, start_index: usize) -> Option<usize> {
        let tour = self.manifest.tour(tour_id)?;
        for (idx, step) in tour.steps.iter().enumerate().skip(start_index) {
            if self.is_step_mountable(
                step.anchor_id.as_deref(),
                step.panel_id.as_deref(),
                step.skip_if_unmounted,
            ) {
                return Some(idx);
            }
        }
        None
    }

    fn find_prev_mountable(&self, tour_id: &str, before_index: usize) -> Option<usize> {
        let tour = self.manifest.tour(tour_id)?;
        for idx in (0..before_index).rev() {
            let step = &tour.steps[idx];
            if self.is_step_mountable(
                step.anchor_id.as_deref(),
                step.panel_id.as_deref(),
                step.skip_if_unmounted,
            ) {
                return Some(idx);
            }
        }
        None
    }

    fn start_tour_internal(&mut self, tour_id: &str, practice: bool) {
        self.show_me = None;
        self.first_run_open = false;
        self.help_open = false;
        self.hub_open = false;
        // The checklist card would sit over the lesson; it comes back after.
        self.checklist_after_tour |= std::mem::take(&mut self.checklist_open);

        if let Some(first_idx) = self.find_next_mountable(tour_id, 0) {
            self.active_tour = Some(ActiveTour {
                tour_id: tour_id.to_owned(),
                step_index: first_idx,
                practice,
                completed_steps: BTreeSet::new(),
                skipped_required_steps: BTreeSet::new(),
            });
        } else {
            // All steps unmounted; nothing to display.
            self.active_tour = None;
            if practice {
                self.practice_active = false;
                self.practice_banner.clear();
            }
        }
    }

    fn finish_active_tour(&mut self, mark_complete_if_eligible: bool) -> Option<String> {
        let active = self.active_tour.take()?;
        let practice_exit = if active.practice {
            self.practice_active = false;
            self.practice_banner.clear();
            Some(active.tour_id.clone())
        } else {
            None
        };

        if mark_complete_if_eligible && active.skipped_required_steps.is_empty() {
            self.progress.completed_tours.insert(active.tour_id);
            self.persist();
        }
        practice_exit
    }

    fn tour_next(&mut self) -> Option<String> {
        let (tour_id, curr_idx, kind, already_done) = {
            let active = self.active_tour.as_ref()?;
            let tour = self.manifest.tour(&active.tour_id)?;
            let step = tour.steps.get(active.step_index)?;
            (
                active.tour_id.clone(),
                active.step_index,
                step.kind,
                active.completed_steps.contains(&active.step_index),
            )
        };

        // Check steps require explicit confirmation (`tour-check-confirm`) or `tour-skip`.
        if kind == StepKind::Check && !already_done {
            return None;
        }

        if let Some(active) = self.active_tour.as_mut() {
            if kind == StepKind::Info {
                active.completed_steps.insert(curr_idx);
            } else if !already_done {
                // Stepping past an action step with Next does not count as performing it.
                active.skipped_required_steps.insert(curr_idx);
            }
        }

        if let Some(next_idx) = self.find_next_mountable(&tour_id, curr_idx + 1) {
            if let Some(active) = self.active_tour.as_mut() {
                active.step_index = next_idx;
            }
            None
        } else {
            self.finish_active_tour(true)
        }
    }

    fn tour_back(&mut self) {
        let Some((tour_id, curr_idx)) = self
            .active_tour
            .as_ref()
            .map(|a| (a.tour_id.clone(), a.step_index))
        else {
            return;
        };
        if let Some(prev_idx) = self.find_prev_mountable(&tour_id, curr_idx)
            && let Some(active) = self.active_tour.as_mut()
        {
            active.step_index = prev_idx;
        }
    }

    fn tour_skip(&mut self) -> Option<String> {
        let (tour_id, curr_idx, kind, already_done) = {
            let active = self.active_tour.as_ref()?;
            let tour = self.manifest.tour(&active.tour_id)?;
            let step = tour.steps.get(active.step_index)?;
            (
                active.tour_id.clone(),
                active.step_index,
                step.kind,
                active.completed_steps.contains(&active.step_index),
            )
        };

        if let Some(active) = self.active_tour.as_mut()
            && kind != StepKind::Info
            && !already_done
        {
            active.skipped_required_steps.insert(curr_idx);
        }

        if let Some(next_idx) = self.find_next_mountable(&tour_id, curr_idx + 1) {
            if let Some(active) = self.active_tour.as_mut() {
                active.step_index = next_idx;
            }
            None
        } else {
            self.finish_active_tour(true)
        }
    }

    fn tour_check_confirm(&mut self) -> Option<String> {
        let (tour_id, curr_idx, kind) = {
            let active = self.active_tour.as_ref()?;
            let tour = self.manifest.tour(&active.tour_id)?;
            let step = tour.steps.get(active.step_index)?;
            (active.tour_id.clone(), active.step_index, step.kind)
        };
        if kind != StepKind::Check {
            return None;
        }
        if let Some(active) = self.active_tour.as_mut() {
            active.completed_steps.insert(curr_idx);
            active.skipped_required_steps.remove(&curr_idx);
        }
        if let Some(next_idx) = self.find_next_mountable(&tour_id, curr_idx + 1) {
            if let Some(active) = self.active_tour.as_mut() {
                active.step_index = next_idx;
            }
            None
        } else {
            self.finish_active_tour(true)
        }
    }

    /// Advances the active tour when `action_id` or `event_id` matches the current step
    /// OR catches up when the person jumps ahead to a later step (follow-along).
    fn advance_tour_for_trigger(
        &mut self,
        action_id: Option<&str>,
        event_id: Option<&str>,
    ) -> Option<String> {
        let (tour_id, curr_idx) = self
            .active_tour
            .as_ref()
            .map(|a| (a.tour_id.clone(), a.step_index))?;
        let tour = self.manifest.tour(&tour_id)?;

        // Scan forward from current step so jumping ahead catches up immediately.
        let matched_idx = (curr_idx..tour.steps.len()).find(|&idx| {
            let step = &tour.steps[idx];
            let action_match = action_id.is_some()
                && step.advance_on_action.is_some()
                && step.advance_on_action.as_deref() == action_id;
            let event_match = event_id.is_some()
                && ((step.advance_on_event.is_some()
                    && step.advance_on_event.as_deref() == event_id)
                    || (step.expected_event.is_some()
                        && step.expected_event.as_deref() == event_id));
            action_match || event_match
        })?;

        if let Some(active) = self.active_tour.as_mut() {
            for i in curr_idx..=matched_idx {
                active.completed_steps.insert(i);
                active.skipped_required_steps.remove(&i);
            }
        }

        if let Some(next_idx) = self.find_next_mountable(&tour_id, matched_idx + 1) {
            if let Some(active) = self.active_tour.as_mut() {
                active.step_index = next_idx;
            }
            None
        } else {
            self.finish_active_tour(true)
        }
    }

    fn build_spotlight(&self) -> GuideSpotlightView {
        let locale = &self.locale;

        if let Some(show_me) = &self.show_me {
            if let Some(rect) =
                self.find_target(&show_me.anchor_id, self.panel_of_anchor(&show_me.anchor_id))
            {
                let (win_w, win_h) = self.window_size_for(&rect.window_id);
                let placed = place_card(
                    win_w,
                    win_h,
                    rect.rect(),
                    self.card_size,
                    DEFAULT_MARGIN,
                    DEFAULT_GAP,
                );
                return GuideSpotlightView {
                    active: true,
                    window_id: rect.window_id.clone(),
                    tour_id: String::new(),
                    tour_title: "Show me".to_owned(),
                    step_id: show_me.anchor_id.clone(),
                    step_index: 0,
                    step_count: 1,
                    kind: StepKind::Info,
                    title: show_me.title.clone(),
                    body: show_me.body.clone(),
                    prompt: String::new(),
                    check_prompt: String::new(),
                    practice_active: self.practice_active,
                    can_back: false,
                    can_next: true,
                    target_visible: true,
                    target_x: rect.x,
                    target_y: rect.y,
                    target_w: rect.width,
                    target_h: rect.height,
                    card_x: placed.x,
                    card_y: placed.y,
                    card_w: placed.w,
                    card_h: placed.h,
                    card_side: placed.side,
                };
            }
            return GuideSpotlightView::default();
        }

        let Some(active) = &self.active_tour else {
            return GuideSpotlightView::default();
        };
        let Some(tour) = self.manifest.tour(&active.tour_id) else {
            return GuideSpotlightView::default();
        };
        let Some(step) = tour.steps.get(active.step_index) else {
            return GuideSpotlightView::default();
        };

        let anchor = step
            .anchor_id
            .as_deref()
            .and_then(|aid| self.find_target(aid, step.panel_id.as_deref()));

        let window_id = anchor
            .as_ref()
            .map(|r| r.window_id.clone())
            .unwrap_or_else(|| self.default_window_id.clone());
        let (win_w, win_h) = self.window_size_for(&window_id);

        let (target_visible, target_x, target_y, target_w, target_h, placed) =
            if let Some(rect) = &anchor {
                let p = place_card(
                    win_w,
                    win_h,
                    rect.rect(),
                    self.card_size,
                    DEFAULT_MARGIN,
                    DEFAULT_GAP,
                );
                (true, rect.x, rect.y, rect.width, rect.height, p)
            } else {
                let p = center_card(win_w, win_h, self.card_size, DEFAULT_MARGIN);
                (false, 0.0, 0.0, 0.0, 0.0, p)
            };

        let can_back = self
            .find_prev_mountable(&active.tour_id, active.step_index)
            .is_some();
        let can_next =
            step.kind != StepKind::Check || active.completed_steps.contains(&active.step_index);

        GuideSpotlightView {
            active: true,
            window_id,
            tour_id: tour.id.clone(),
            tour_title: tour.title.resolve(locale).to_owned(),
            step_id: step.id.clone(),
            step_index: active.step_index,
            step_count: tour.steps.len(),
            kind: step.kind,
            title: step.title.resolve(locale).to_owned(),
            body: step.body.resolve(locale).to_owned(),
            prompt: step
                .action_prompt
                .as_ref()
                .map(|p| p.resolve(locale).to_owned())
                .unwrap_or_default(),
            check_prompt: step
                .check_prompt
                .as_ref()
                .map(|p| p.resolve(locale).to_owned())
                .unwrap_or_default(),
            practice_active: active.practice,
            can_back,
            can_next,
            target_visible,
            target_x,
            target_y,
            target_w,
            target_h,
            card_x: placed.x,
            card_y: placed.y,
            card_w: placed.w,
            card_h: placed.h,
            card_side: placed.side,
        }
    }

    fn build_beacons(&self) -> Vec<GuideBeaconView> {
        let locale = &self.locale;
        let active_role = self.progress.active_role_id.as_deref();
        let mut out = Vec::new();
        for beacon in &self.manifest.beacons {
            if self.progress.dismissed_beacons.contains(&beacon.id) {
                continue;
            }
            if !matches_role(&beacon.role_ids, active_role, self.progress.show_everything) {
                continue;
            }
            if let Some(ev) = &beacon.show_when_event_missing
                && self.progress.seen_events.contains(ev)
            {
                continue;
            }
            let Some(rect) = self.find_target(&beacon.anchor_id, beacon.panel_id.as_deref()) else {
                continue;
            };
            out.push(GuideBeaconView {
                id: beacon.id.clone(),
                anchor_id: beacon.anchor_id.clone(),
                window_id: rect.window_id.clone(),
                title: beacon.title.resolve(locale).to_owned(),
                body: beacon.body.resolve(locale).to_owned(),
                action_label: beacon
                    .action_label
                    .as_ref()
                    .map(|l| l.resolve(locale).to_owned())
                    .unwrap_or_default(),
                action_id: beacon.action_id.clone().unwrap_or_default(),
                tour_id: beacon.tour_id.clone().unwrap_or_default(),
                x: rect.x,
                y: rect.y,
                w: rect.width,
                h: rect.height,
            });
        }
        out
    }

    fn build_view(&self) -> GuideView {
        let locale = &self.locale;
        let active_role = self.progress.active_role_id.as_deref();
        let show_all = self.progress.show_everything;

        let roles = self
            .manifest
            .roles
            .iter()
            .map(|r| GuideRoleOption {
                id: r.id.clone(),
                label: r.label.resolve(locale).to_owned(),
                description: r.description.resolve(locale).to_owned(),
                layout_id: r.layout_id.clone(),
            })
            .collect();

        let global_shortcuts = self
            .manifest
            .global_shortcuts
            .iter()
            .map(|s| GuideShortcutView {
                keys: s.keys.clone(),
                description: s.description.resolve(locale).to_owned(),
            })
            .collect();

        let (help_title, help_purpose, help_tasks, panel_shortcuts, help_tours) =
            if let Some(panel) = self.manifest.panel(&self.active_panel_id) {
                let tasks = panel
                    .common_tasks
                    .iter()
                    .map(|t| GuideHelpTask {
                        label: t.label.resolve(locale).to_owned(),
                        action_id: t.action_id.clone().unwrap_or_default(),
                        tour_id: t.tour_id.clone().unwrap_or_default(),
                        anchor_id: t.anchor_id.clone().unwrap_or_default(),
                    })
                    .collect();
                let shortcuts = panel
                    .shortcuts
                    .iter()
                    .map(|s| GuideShortcutView {
                        keys: s.keys.clone(),
                        description: s.description.resolve(locale).to_owned(),
                    })
                    .collect();
                let tours = panel
                    .tour_ids
                    .iter()
                    .filter_map(|tid| self.manifest.tour(tid))
                    .map(|t| GuideTourSummary {
                        id: t.id.clone(),
                        title: t.title.resolve(locale).to_owned(),
                        description: t.description.resolve(locale).to_owned(),
                        step_count: t.steps.len(),
                        completed: self.progress.completed_tours.contains(&t.id),
                        practice: t.practice_allowed,
                    })
                    .collect();
                (
                    panel.title.resolve(locale).to_owned(),
                    panel.purpose.resolve(locale).to_owned(),
                    tasks,
                    shortcuts,
                    tours,
                )
            } else {
                (
                    String::new(),
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )
            };

        let search_trimmed = self.search_query.trim();
        let (tour_filter, topic_filter, checklist_filter) = if search_trimmed.is_empty() {
            (None, None, None)
        } else {
            let results = search_manifest(&self.manifest, search_trimmed, locale, active_role);
            (
                Some(results.tour_ids),
                Some(results.topic_ids),
                Some(results.checklist_ids),
            )
        };

        let checklist: Vec<GuideChecklistItemView> = if let Some(ids) = checklist_filter {
            ids.iter()
                .filter_map(|id| self.manifest.checklist_item(id))
                .map(|c| GuideChecklistItemView {
                    id: c.id.clone(),
                    title: c.title.resolve(locale).to_owned(),
                    summary: c.summary.resolve(locale).to_owned(),
                    completed: self.progress.completed_checklist.contains(&c.id),
                    tour_id: c.tour_id.clone().unwrap_or_default(),
                    action_id: c.action_id.clone().unwrap_or_default(),
                    kind: c.kind.as_str().to_owned(),
                })
                .collect()
        } else {
            self.manifest
                .checklist
                .iter()
                .filter(|c| matches_role(&c.role_ids, active_role, show_all))
                .map(|c| GuideChecklistItemView {
                    id: c.id.clone(),
                    title: c.title.resolve(locale).to_owned(),
                    summary: c.summary.resolve(locale).to_owned(),
                    completed: self.progress.completed_checklist.contains(&c.id),
                    tour_id: c.tour_id.clone().unwrap_or_default(),
                    action_id: c.action_id.clone().unwrap_or_default(),
                    kind: c.kind.as_str().to_owned(),
                })
                .collect()
        };
        let checklist_total = checklist.len();
        let checklist_done = checklist.iter().filter(|c| c.completed).count();

        let tours: Vec<GuideTourSummary> = if let Some(ids) = tour_filter {
            ids.iter()
                .filter_map(|id| self.manifest.tour(id))
                .map(|t| GuideTourSummary {
                    id: t.id.clone(),
                    title: t.title.resolve(locale).to_owned(),
                    description: t.description.resolve(locale).to_owned(),
                    step_count: t.steps.len(),
                    completed: self.progress.completed_tours.contains(&t.id),
                    practice: t.practice_allowed,
                })
                .collect()
        } else {
            self.manifest
                .tours
                .iter()
                .filter(|t| matches_role(&t.role_ids, active_role, show_all))
                .map(|t| GuideTourSummary {
                    id: t.id.clone(),
                    title: t.title.resolve(locale).to_owned(),
                    description: t.description.resolve(locale).to_owned(),
                    step_count: t.steps.len(),
                    completed: self.progress.completed_tours.contains(&t.id),
                    practice: t.practice_allowed,
                })
                .collect()
        };

        let topics: Vec<GuideTopicItemView> = if let Some(ids) = topic_filter {
            ids.iter()
                .filter_map(|id| self.manifest.topic(id))
                .map(|t| GuideTopicItemView {
                    id: t.id.clone(),
                    question: t.question.resolve(locale).to_owned(),
                    answer: t.answer.resolve(locale).to_owned(),
                    tour_id: t.tour_id.clone().unwrap_or_default(),
                    anchor_id: t.anchor_id.clone().unwrap_or_default(),
                    action_id: t.action_id.clone().unwrap_or_default(),
                    terms: t.terms.join(", "),
                })
                .collect()
        } else {
            self.manifest
                .topics
                .iter()
                .filter(|t| matches_role(&t.role_ids, active_role, show_all))
                .map(|t| GuideTopicItemView {
                    id: t.id.clone(),
                    question: t.question.resolve(locale).to_owned(),
                    answer: t.answer.resolve(locale).to_owned(),
                    tour_id: t.tour_id.clone().unwrap_or_default(),
                    anchor_id: t.anchor_id.clone().unwrap_or_default(),
                    action_id: t.action_id.clone().unwrap_or_default(),
                    terms: t.terms.join(", "),
                })
                .collect()
        };

        GuideView {
            locale: locale.clone(),
            active_panel_id: self.active_panel_id.clone(),
            active_role_id: self.progress.active_role_id.clone().unwrap_or_default(),
            active_role_label: self
                .manifest
                .roles
                .iter()
                .find(|role| Some(role.id.as_str()) == active_role)
                .map(|role| role.label.resolve(locale).to_owned())
                .unwrap_or_default(),
            practice_active: self.practice_active,
            practice_banner: self.practice_banner.clone(),
            show_everything: show_all,
            first_run_open: self.first_run_open,
            help_open: self.help_open,
            hub_open: self.hub_open,
            checklist_open: self.checklist_open,
            roles,
            welcome_title: self.manifest.welcome.title.resolve(locale).to_owned(),
            welcome_body: self.manifest.welcome.body.resolve(locale).to_owned(),
            help_title,
            help_purpose,
            help_tasks,
            panel_shortcuts,
            global_shortcuts,
            help_tours,
            search_query: self.search_query.clone(),
            checklist,
            checklist_done,
            checklist_total,
            tours,
            topics,
            spotlight: self.build_spotlight(),
            beacons: self.build_beacons(),
        }
    }

    fn publish(&mut self) {
        if self.active_tour.is_none() && std::mem::take(&mut self.checklist_after_tour) {
            self.checklist_open = true;
        }
        let view = self.build_view();
        for entry in &mut self.sinks {
            let mut shown = view.clone();
            if entry.window_id != self.surface_window {
                shown.first_run_open = false;
                shown.help_open = false;
                shown.hub_open = false;
                shown.checklist_open = false;
            }
            if entry.last.as_ref() != Some(&shown) {
                entry.sink.publish(&shown);
                entry.last = Some(shown);
            }
        }
        self.last_view = view;
    }
}
