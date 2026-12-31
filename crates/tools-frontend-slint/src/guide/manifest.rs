//! Declarative guide manifest types, localization fallback, JSON loading, and validation.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Current supported guide manifest schema version.
pub const GUIDE_SCHEMA_VERSION: u32 = 1;

/// Map of locale tags (e.g. `"en"`, `"en-GB"`, `"fr"`) to localized strings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LocalizedText(pub BTreeMap<String, String>);

impl LocalizedText {
    /// Creates an empty localized text map.
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Creates a localized text map containing only `"en"`.
    pub fn from_en(text: impl Into<String>) -> Self {
        let mut map = BTreeMap::new();
        map.insert("en".to_owned(), text.into());
        Self(map)
    }

    /// Inserts a localized string and returns `self` for chaining.
    pub fn with(mut self, locale: impl Into<String>, text: impl Into<String>) -> Self {
        self.0.insert(locale.into(), text.into());
        self
    }

    /// Inserts a localized string into the map.
    pub fn insert(&mut self, locale: impl Into<String>, text: impl Into<String>) -> Option<String> {
        self.0.insert(locale.into(), text.into())
    }

    /// Returns `true` if no locale entries are present.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the number of locale entries.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns the exact entry for `locale`, if present.
    pub fn get(&self, locale: &str) -> Option<&str> {
        self.0.get(locale).map(String::as_str)
    }

    /// Resolves text for `locale` with fallback:
    /// exact `locale` -> base language subtag (e.g. `"fr-CA"` -> `"fr"`) -> `"en"` -> first entry -> `""`.
    pub fn resolve(&self, locale: &str) -> &str {
        if let Some(exact) = self.0.get(locale) {
            return exact.as_str();
        }
        if let Some((base, _)) = locale.split_once(['-', '_'])
            && let Some(matched) = self.0.get(base)
        {
            return matched.as_str();
        }
        if let Some(english) = self.0.get("en") {
            return english.as_str();
        }
        self.0.values().next().map_or("", String::as_str)
    }

    /// Iterates over all localized values.
    pub fn values(&self) -> impl Iterator<Item = &str> {
        self.0.values().map(String::as_str)
    }
}

/// A keyboard shortcut description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutSpec {
    pub keys: String,
    pub description: LocalizedText,
}

/// Welcome copy for first-run dialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WelcomeSpec {
    pub title: LocalizedText,
    pub body: LocalizedText,
    #[serde(default)]
    pub default_role_id: Option<String>,
}

/// Role focus option offered on first run and in the Guide Hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleSpec {
    pub id: String,
    pub label: LocalizedText,
    pub description: LocalizedText,
    pub layout_id: String,
    #[serde(default)]
    pub primary_panels: Vec<String>,
    #[serde(default)]
    pub welcome_tour_id: Option<String>,
}

/// Common task listed in a panel's contextual help drawer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelTaskSpec {
    pub label: LocalizedText,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub tour_id: Option<String>,
    #[serde(default)]
    pub anchor_id: Option<String>,
    #[serde(default)]
    pub terms: Vec<String>,
}

/// The four honest empty-state categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmptyStateKind {
    NotConfigured,
    NoDataYet,
    FilteredEmpty,
    PermissionLimited,
}

impl EmptyStateKind {
    pub const ALL: [Self; 4] = [
        Self::NotConfigured,
        Self::NoDataYet,
        Self::FilteredEmpty,
        Self::PermissionLimited,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::NoDataYet => "no_data_yet",
            Self::FilteredEmpty => "filtered_empty",
            Self::PermissionLimited => "permission_limited",
        }
    }
}

/// Copy and actions for an empty state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyStateSpec {
    pub title: LocalizedText,
    pub description: LocalizedText,
    #[serde(default)]
    pub primary_label: Option<LocalizedText>,
    #[serde(default)]
    pub primary_action_id: Option<String>,
    #[serde(default)]
    pub secondary_label: Option<LocalizedText>,
    #[serde(default)]
    pub secondary_action_id: Option<String>,
    #[serde(default)]
    pub guide_topic_id: Option<String>,
}

/// Default definitions for all four empty-state categories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyStates {
    pub not_configured: EmptyStateSpec,
    pub no_data_yet: EmptyStateSpec,
    pub filtered_empty: EmptyStateSpec,
    pub permission_limited: EmptyStateSpec,
}

impl EmptyStates {
    pub fn get(&self, kind: EmptyStateKind) -> &EmptyStateSpec {
        match kind {
            EmptyStateKind::NotConfigured => &self.not_configured,
            EmptyStateKind::NoDataYet => &self.no_data_yet,
            EmptyStateKind::FilteredEmpty => &self.filtered_empty,
            EmptyStateKind::PermissionLimited => &self.permission_limited,
        }
    }

    pub fn iter(&self) -> [(EmptyStateKind, &EmptyStateSpec); 4] {
        [
            (EmptyStateKind::NotConfigured, &self.not_configured),
            (EmptyStateKind::NoDataYet, &self.no_data_yet),
            (EmptyStateKind::FilteredEmpty, &self.filtered_empty),
            (EmptyStateKind::PermissionLimited, &self.permission_limited),
        ]
    }
}

/// Per-panel contextual help entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelHelpSpec {
    pub id: String,
    pub title: LocalizedText,
    pub purpose: LocalizedText,
    #[serde(default)]
    pub common_tasks: Vec<PanelTaskSpec>,
    #[serde(default)]
    pub shortcuts: Vec<ShortcutSpec>,
    #[serde(default)]
    pub tour_ids: Vec<String>,
    #[serde(default)]
    pub empty_states: BTreeMap<EmptyStateKind, EmptyStateSpec>,
}

/// Category of a starter checklist item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChecklistKind {
    Try,
    Learn,
    Check,
}

impl ChecklistKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Try => "try",
            Self::Learn => "learn",
            Self::Check => "check",
        }
    }
}

/// Starter task item completed from real application actions/events/panel visits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecklistItemSpec {
    pub id: String,
    #[serde(default)]
    pub role_ids: Vec<String>,
    pub kind: ChecklistKind,
    pub title: LocalizedText,
    pub summary: LocalizedText,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub tour_id: Option<String>,
    #[serde(default)]
    pub panel_id: Option<String>,
    #[serde(default)]
    pub complete_on_action: Option<String>,
    #[serde(default)]
    pub complete_on_event: Option<String>,
    #[serde(default)]
    pub complete_on_panel: Option<String>,
}

/// Behavior kind of a tour step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    #[default]
    Info,
    Action,
    Check,
}

impl StepKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Action => "action",
            Self::Check => "check",
        }
    }
}

fn default_true() -> bool {
    true
}

/// What one entry of a step's `input` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TourInputKind {
    /// Press the control named `target`.
    Click,
    /// Replace the text of the field named `target` with `value`.
    Type,
    /// Pick the option labelled `value` in the select named `target`.
    Select,
    /// Press the keys in `value`, written as shortcuts are (`"Ctrl K"`).
    Press,
}

impl TourInputKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Type => "type",
            Self::Select => "select",
            Self::Press => "press",
        }
    }
}

/// One thing a person does to carry out an action step. The guide ignores it;
/// [`run_tour_live`](super::run_tour_live) performs it when a tour runs unattended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TourInputSpec {
    pub kind: TourInputKind,
    /// The control's accessible name in the manifest's `default_locale`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

impl TourInputSpec {
    pub fn click(target: impl Into<String>) -> Self {
        Self {
            kind: TourInputKind::Click,
            target: Some(target.into()),
            value: None,
        }
    }

    pub fn type_text(target: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            kind: TourInputKind::Type,
            target: Some(target.into()),
            value: Some(value.into()),
        }
    }

    pub fn select(target: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            kind: TourInputKind::Select,
            target: Some(target.into()),
            value: Some(value.into()),
        }
    }

    pub fn press(keys: impl Into<String>) -> Self {
        Self {
            kind: TourInputKind::Press,
            target: None,
            value: Some(keys.into()),
        }
    }
}

impl fmt::Display for TourInputSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind.as_str())?;
        if let Some(value) = &self.value {
            write!(f, " '{value}'")?;
        }
        if let Some(target) = &self.target {
            write!(f, " on '{target}'")?;
        }
        Ok(())
    }
}

/// A single step inside a spotlight tour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TourStepSpec {
    pub id: String,
    pub kind: StepKind,
    #[serde(default)]
    pub anchor_id: Option<String>,
    #[serde(default)]
    pub panel_id: Option<String>,
    pub title: LocalizedText,
    pub body: LocalizedText,
    #[serde(default)]
    pub terms: Vec<String>,
    #[serde(default)]
    pub action_prompt: Option<LocalizedText>,
    #[serde(default)]
    pub check_prompt: Option<LocalizedText>,
    #[serde(default)]
    pub advance_on_action: Option<String>,
    #[serde(default)]
    pub advance_on_event: Option<String>,
    #[serde(default = "default_true")]
    pub skip_if_unmounted: bool,
    #[serde(default)]
    pub expected_event: Option<String>,
    /// How to carry out an action step when the tour runs unattended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input: Vec<TourInputSpec>,
}

/// An interactive spotlight tour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TourSpec {
    pub id: String,
    #[serde(default)]
    pub role_ids: Vec<String>,
    pub title: LocalizedText,
    pub description: LocalizedText,
    /// Runs the lesson in practice mode however it is started: the app's
    /// `PracticeHook` blocks real jobs and everything changed is restored.
    #[serde(default)]
    pub practice_allowed: bool,
    /// The user journey the tour covers, from the app's own list of journeys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journey_id: Option<String>,
    /// The fixture state ([`crate::fixture`]) an unattended run starts from.
    /// Absent means the registry's first state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_state: Option<String>,
    pub steps: Vec<TourStepSpec>,
}

/// Short problem-phrased help topic linked to a tour, anchor, or action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicSpec {
    pub id: String,
    pub question: LocalizedText,
    pub answer: LocalizedText,
    #[serde(default)]
    pub terms: Vec<String>,
    #[serde(default)]
    pub tour_id: Option<String>,
    #[serde(default)]
    pub anchor_id: Option<String>,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub panel_ids: Vec<String>,
    #[serde(default)]
    pub role_ids: Vec<String>,
}

/// Conditional, permanently dismissable feature beacon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeaconSpec {
    pub id: String,
    pub anchor_id: String,
    #[serde(default)]
    pub panel_id: Option<String>,
    pub title: LocalizedText,
    pub body: LocalizedText,
    #[serde(default)]
    pub action_label: Option<LocalizedText>,
    #[serde(default)]
    pub action_id: Option<String>,
    #[serde(default)]
    pub tour_id: Option<String>,
    #[serde(default)]
    pub show_when_event_missing: Option<String>,
    #[serde(default)]
    pub show_on_first_run: bool,
    #[serde(default)]
    pub role_ids: Vec<String>,
}

/// Complete declarative guide manifest for an application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuideManifest {
    pub schema_version: u32,
    pub app_id: String,
    pub app_name: LocalizedText,
    pub default_locale: String,
    pub welcome: WelcomeSpec,
    pub roles: Vec<RoleSpec>,
    pub global_shortcuts: Vec<ShortcutSpec>,
    pub panels: Vec<PanelHelpSpec>,
    pub checklist: Vec<ChecklistItemSpec>,
    pub tours: Vec<TourSpec>,
    pub topics: Vec<TopicSpec>,
    pub beacons: Vec<BeaconSpec>,
    pub empty_states: EmptyStates,
}

/// A structural or referential validation error in a [`GuideManifest`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestError {
    pub path: String,
    pub message: String,
}

impl ManifestError {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for ManifestError {}

/// Error returned by [`GuideManifest::from_json_str`].
#[derive(Debug)]
pub enum ManifestLoadError {
    Json(serde_json::Error),
    Validation(Vec<ManifestError>),
}

impl fmt::Display for ManifestLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(err) => write!(f, "invalid guide manifest JSON: {err}"),
            Self::Validation(errs) => {
                write!(
                    f,
                    "guide manifest failed validation ({} error(s)):",
                    errs.len()
                )?;
                for err in errs {
                    write!(f, "\n  - {err}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ManifestLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(err) => Some(err),
            Self::Validation(_) => None,
        }
    }
}

impl From<serde_json::Error> for ManifestLoadError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl GuideManifest {
    /// Parses a JSON string into a [`GuideManifest`] and runs strict validation.
    pub fn from_json_str(raw: &str) -> Result<Self, ManifestLoadError> {
        let manifest: Self = serde_json::from_str(raw)?;
        manifest.validate().map_err(ManifestLoadError::Validation)?;
        Ok(manifest)
    }

    /// Looks up a role by ID.
    pub fn role(&self, id: &str) -> Option<&RoleSpec> {
        self.roles.iter().find(|r| r.id == id)
    }

    /// Looks up a panel help definition by ID.
    pub fn panel(&self, id: &str) -> Option<&PanelHelpSpec> {
        self.panels.iter().find(|p| p.id == id)
    }

    /// Looks up a tour by ID.
    pub fn tour(&self, id: &str) -> Option<&TourSpec> {
        self.tours.iter().find(|t| t.id == id)
    }

    /// Looks up a topic by ID.
    pub fn topic(&self, id: &str) -> Option<&TopicSpec> {
        self.topics.iter().find(|t| t.id == id)
    }

    /// Looks up a beacon by ID.
    pub fn beacon(&self, id: &str) -> Option<&BeaconSpec> {
        self.beacons.iter().find(|b| b.id == id)
    }

    /// Every event the manifest waits for, with where it is named.
    pub fn event_references(&self) -> Vec<(String, &str)> {
        let mut out = Vec::new();
        for item in &self.checklist {
            if let Some(event) = &item.complete_on_event {
                out.push((format!("checklist '{}'", item.id), event.as_str()));
            }
        }
        for tour in &self.tours {
            for step in &tour.steps {
                for event in [&step.advance_on_event, &step.expected_event]
                    .into_iter()
                    .flatten()
                {
                    out.push((
                        format!("tour '{}'.step '{}'", tour.id, step.id),
                        event.as_str(),
                    ));
                }
            }
        }
        for beacon in &self.beacons {
            if let Some(event) = &beacon.show_when_event_missing {
                out.push((format!("beacon '{}'", beacon.id), event.as_str()));
            }
        }
        out
    }

    /// Whether anything in the manifest waits for `event_id`.
    pub fn references_event(&self, event_id: &str) -> bool {
        self.event_references()
            .iter()
            .any(|(_, event)| *event == event_id)
    }

    /// Looks up a checklist item by ID.
    pub fn checklist_item(&self, id: &str) -> Option<&ChecklistItemSpec> {
        self.checklist.iter().find(|c| c.id == id)
    }

    /// Resolves an empty-state definition, preferring a panel-specific override when present.
    pub fn empty_state(&self, kind: EmptyStateKind, panel_id: Option<&str>) -> &EmptyStateSpec {
        if let Some(pid) = panel_id
            && let Some(panel) = self.panel(pid)
            && let Some(override_spec) = panel.empty_states.get(&kind)
        {
            return override_spec;
        }
        self.empty_states.get(kind)
    }

    /// Strictly validates structure, localized text, ID uniqueness, step rules,
    /// and internal cross-references.
    pub fn validate(&self) -> Result<(), Vec<ManifestError>> {
        let mut errors = Vec::new();

        if self.schema_version != GUIDE_SCHEMA_VERSION {
            errors.push(ManifestError::new(
                "schema_version",
                format!(
                    "unsupported schema_version {} (expected {GUIDE_SCHEMA_VERSION})",
                    self.schema_version
                ),
            ));
        }

        check_non_empty(&self.app_id, "app_id", &mut errors);
        check_non_empty(&self.default_locale, "default_locale", &mut errors);
        check_localized(&self.app_name, "app_name", &mut errors);
        check_localized(&self.welcome.title, "welcome.title", &mut errors);
        check_localized(&self.welcome.body, "welcome.body", &mut errors);

        let role_ids = collect_unique_ids(
            self.roles.iter().map(|r| r.id.as_str()),
            "roles",
            &mut errors,
        );
        let panel_ids = collect_unique_ids(
            self.panels.iter().map(|p| p.id.as_str()),
            "panels",
            &mut errors,
        );
        let _checklist_ids = collect_unique_ids(
            self.checklist.iter().map(|c| c.id.as_str()),
            "checklist",
            &mut errors,
        );
        let tour_ids = collect_unique_ids(
            self.tours.iter().map(|t| t.id.as_str()),
            "tours",
            &mut errors,
        );
        let topic_ids = collect_unique_ids(
            self.topics.iter().map(|t| t.id.as_str()),
            "topics",
            &mut errors,
        );
        let _beacon_ids = collect_unique_ids(
            self.beacons.iter().map(|b| b.id.as_str()),
            "beacons",
            &mut errors,
        );

        if let Some(default_role) = &self.welcome.default_role_id {
            check_ref(
                default_role,
                &role_ids,
                "welcome.default_role_id",
                "role",
                &mut errors,
            );
        }

        for (i, shortcut) in self.global_shortcuts.iter().enumerate() {
            let p = format!("global_shortcuts[{i}]");
            check_non_empty(&shortcut.keys, &format!("{p}.keys"), &mut errors);
            check_localized(
                &shortcut.description,
                &format!("{p}.description"),
                &mut errors,
            );
        }

        for (i, role) in self.roles.iter().enumerate() {
            let p = format!("roles[{i}]");
            check_localized(&role.label, &format!("{p}.label"), &mut errors);
            check_localized(&role.description, &format!("{p}.description"), &mut errors);
            check_non_empty(&role.layout_id, &format!("{p}.layout_id"), &mut errors);
            for (j, panel_id) in role.primary_panels.iter().enumerate() {
                check_ref(
                    panel_id,
                    &panel_ids,
                    &format!("{p}.primary_panels[{j}]"),
                    "panel",
                    &mut errors,
                );
            }
            if let Some(tour_id) = &role.welcome_tour_id {
                check_ref(
                    tour_id,
                    &tour_ids,
                    &format!("{p}.welcome_tour_id"),
                    "tour",
                    &mut errors,
                );
            }
        }

        for (i, panel) in self.panels.iter().enumerate() {
            let p = format!("panels[{i}]");
            check_localized(&panel.title, &format!("{p}.title"), &mut errors);
            check_localized(&panel.purpose, &format!("{p}.purpose"), &mut errors);
            for (j, task) in panel.common_tasks.iter().enumerate() {
                let tp = format!("{p}.common_tasks[{j}]");
                check_localized(&task.label, &format!("{tp}.label"), &mut errors);
                if let Some(tour_id) = &task.tour_id {
                    check_ref(
                        tour_id,
                        &tour_ids,
                        &format!("{tp}.tour_id"),
                        "tour",
                        &mut errors,
                    );
                }
                check_opt_non_empty(&task.action_id, &format!("{tp}.action_id"), &mut errors);
                check_opt_non_empty(&task.anchor_id, &format!("{tp}.anchor_id"), &mut errors);
            }
            for (j, sc) in panel.shortcuts.iter().enumerate() {
                let sp = format!("{p}.shortcuts[{j}]");
                check_non_empty(&sc.keys, &format!("{sp}.keys"), &mut errors);
                check_localized(&sc.description, &format!("{sp}.description"), &mut errors);
            }
            for (j, tour_id) in panel.tour_ids.iter().enumerate() {
                check_ref(
                    tour_id,
                    &tour_ids,
                    &format!("{p}.tour_ids[{j}]"),
                    "tour",
                    &mut errors,
                );
            }
            for (kind, spec) in &panel.empty_states {
                validate_empty_state(
                    spec,
                    &format!("{p}.empty_states.{}", kind.as_str()),
                    &topic_ids,
                    &mut errors,
                );
            }
        }

        for (i, item) in self.checklist.iter().enumerate() {
            let p = format!("checklist[{i}]");
            check_localized(&item.title, &format!("{p}.title"), &mut errors);
            check_localized(&item.summary, &format!("{p}.summary"), &mut errors);
            for (j, rid) in item.role_ids.iter().enumerate() {
                check_ref(
                    rid,
                    &role_ids,
                    &format!("{p}.role_ids[{j}]"),
                    "role",
                    &mut errors,
                );
            }
            if let Some(tour_id) = &item.tour_id {
                check_ref(
                    tour_id,
                    &tour_ids,
                    &format!("{p}.tour_id"),
                    "tour",
                    &mut errors,
                );
            }
            if let Some(panel_id) = &item.panel_id {
                check_ref(
                    panel_id,
                    &panel_ids,
                    &format!("{p}.panel_id"),
                    "panel",
                    &mut errors,
                );
            }
            if let Some(panel_id) = &item.complete_on_panel {
                check_ref(
                    panel_id,
                    &panel_ids,
                    &format!("{p}.complete_on_panel"),
                    "panel",
                    &mut errors,
                );
            }
            check_opt_non_empty(&item.action_id, &format!("{p}.action_id"), &mut errors);
            check_opt_non_empty(
                &item.complete_on_action,
                &format!("{p}.complete_on_action"),
                &mut errors,
            );
            check_opt_non_empty(
                &item.complete_on_event,
                &format!("{p}.complete_on_event"),
                &mut errors,
            );
        }

        for (i, tour) in self.tours.iter().enumerate() {
            let p = format!("tours[{i}]");
            check_localized(&tour.title, &format!("{p}.title"), &mut errors);
            check_localized(&tour.description, &format!("{p}.description"), &mut errors);
            for (j, rid) in tour.role_ids.iter().enumerate() {
                check_ref(
                    rid,
                    &role_ids,
                    &format!("{p}.role_ids[{j}]"),
                    "role",
                    &mut errors,
                );
            }
            check_opt_non_empty(&tour.journey_id, &format!("{p}.journey_id"), &mut errors);
            check_opt_non_empty(&tour.start_state, &format!("{p}.start_state"), &mut errors);
            if tour.steps.is_empty() {
                errors.push(ManifestError::new(
                    format!("{p}.steps"),
                    "tour must contain at least one step",
                ));
            }
            let _step_ids = collect_unique_ids(
                tour.steps.iter().map(|s| s.id.as_str()),
                &format!("{p}.steps"),
                &mut errors,
            );
            for (j, step) in tour.steps.iter().enumerate() {
                let sp = format!("{p}.steps[{j}]");
                check_localized(&step.title, &format!("{sp}.title"), &mut errors);
                check_localized(&step.body, &format!("{sp}.body"), &mut errors);
                check_opt_non_empty(&step.anchor_id, &format!("{sp}.anchor_id"), &mut errors);
                if let Some(pid) = &step.panel_id {
                    check_ref(
                        pid,
                        &panel_ids,
                        &format!("{sp}.panel_id"),
                        "panel",
                        &mut errors,
                    );
                }
                if let Some(prompt) = &step.action_prompt {
                    check_localized(prompt, &format!("{sp}.action_prompt"), &mut errors);
                }
                if let Some(prompt) = &step.check_prompt {
                    check_localized(prompt, &format!("{sp}.check_prompt"), &mut errors);
                }
                check_opt_non_empty(
                    &step.advance_on_action,
                    &format!("{sp}.advance_on_action"),
                    &mut errors,
                );
                check_opt_non_empty(
                    &step.advance_on_event,
                    &format!("{sp}.advance_on_event"),
                    &mut errors,
                );
                check_opt_non_empty(
                    &step.expected_event,
                    &format!("{sp}.expected_event"),
                    &mut errors,
                );
                if !step.input.is_empty() && step.kind != StepKind::Action {
                    errors.push(ManifestError::new(
                        format!("{sp}.input"),
                        "only an action step can carry input",
                    ));
                }
                for (k, input) in step.input.iter().enumerate() {
                    validate_input(input, &format!("{sp}.input[{k}]"), &mut errors);
                }
                match step.kind {
                    StepKind::Action => {
                        if step.advance_on_action.is_none() && step.advance_on_event.is_none() {
                            errors.push(ManifestError::new(
                                &sp,
                                "action step must define advance_on_action or advance_on_event",
                            ));
                        }
                    }
                    StepKind::Check => {
                        if step.check_prompt.is_none() {
                            errors.push(ManifestError::new(
                                format!("{sp}.check_prompt"),
                                "check step must define check_prompt",
                            ));
                        }
                    }
                    StepKind::Info => {}
                }
            }
        }

        for (i, topic) in self.topics.iter().enumerate() {
            let p = format!("topics[{i}]");
            check_localized(&topic.question, &format!("{p}.question"), &mut errors);
            check_localized(&topic.answer, &format!("{p}.answer"), &mut errors);
            if let Some(tour_id) = &topic.tour_id {
                check_ref(
                    tour_id,
                    &tour_ids,
                    &format!("{p}.tour_id"),
                    "tour",
                    &mut errors,
                );
            }
            check_opt_non_empty(&topic.anchor_id, &format!("{p}.anchor_id"), &mut errors);
            check_opt_non_empty(&topic.action_id, &format!("{p}.action_id"), &mut errors);
            for (j, pid) in topic.panel_ids.iter().enumerate() {
                check_ref(
                    pid,
                    &panel_ids,
                    &format!("{p}.panel_ids[{j}]"),
                    "panel",
                    &mut errors,
                );
            }
            for (j, rid) in topic.role_ids.iter().enumerate() {
                check_ref(
                    rid,
                    &role_ids,
                    &format!("{p}.role_ids[{j}]"),
                    "role",
                    &mut errors,
                );
            }
        }

        for (i, beacon) in self.beacons.iter().enumerate() {
            let p = format!("beacons[{i}]");
            check_non_empty(&beacon.anchor_id, &format!("{p}.anchor_id"), &mut errors);
            if let Some(pid) = &beacon.panel_id {
                check_ref(
                    pid,
                    &panel_ids,
                    &format!("{p}.panel_id"),
                    "panel",
                    &mut errors,
                );
            }
            check_localized(&beacon.title, &format!("{p}.title"), &mut errors);
            check_localized(&beacon.body, &format!("{p}.body"), &mut errors);
            if let Some(label) = &beacon.action_label {
                check_localized(label, &format!("{p}.action_label"), &mut errors);
            }
            check_opt_non_empty(&beacon.action_id, &format!("{p}.action_id"), &mut errors);
            if beacon.action_id.is_some() && beacon.action_label.is_none() {
                errors.push(ManifestError::new(
                    format!("{p}.action_label"),
                    "beacon with action_id must define action_label",
                ));
            }
            if let Some(tour_id) = &beacon.tour_id {
                check_ref(
                    tour_id,
                    &tour_ids,
                    &format!("{p}.tour_id"),
                    "tour",
                    &mut errors,
                );
            }
            check_opt_non_empty(
                &beacon.show_when_event_missing,
                &format!("{p}.show_when_event_missing"),
                &mut errors,
            );
            for (j, rid) in beacon.role_ids.iter().enumerate() {
                check_ref(
                    rid,
                    &role_ids,
                    &format!("{p}.role_ids[{j}]"),
                    "role",
                    &mut errors,
                );
            }
        }

        for (kind, spec) in self.empty_states.iter() {
            validate_empty_state(
                spec,
                &format!("empty_states.{}", kind.as_str()),
                &topic_ids,
                &mut errors,
            );
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// `click` takes a target, `press` a value (keys the shell can parse), and
/// `type` and `select` both.
fn validate_input(input: &TourInputSpec, path: &str, errors: &mut Vec<ManifestError>) {
    let kind = input.kind.as_str();
    let (needs_target, needs_value) = match input.kind {
        TourInputKind::Click => (true, false),
        TourInputKind::Press => (false, true),
        TourInputKind::Type | TourInputKind::Select => (true, true),
    };
    for (name, field, needed) in [
        ("target", &input.target, needs_target),
        ("value", &input.value, needs_value),
    ] {
        match field {
            // Typing "" clears a field.
            Some(text) if needed && (name == "target" || input.kind != TourInputKind::Type) => {
                check_non_empty(text, &format!("{path}.{name}"), errors);
            }
            Some(_) if needed => {}
            Some(_) => errors.push(ManifestError::new(
                format!("{path}.{name}"),
                format!("{kind} input takes no {name}"),
            )),
            None if needed => errors.push(ManifestError::new(
                format!("{path}.{name}"),
                format!("{kind} input must define {name}"),
            )),
            None => {}
        }
    }
    if input.kind == TourInputKind::Press
        && let Some(keys) = input
            .value
            .as_deref()
            .filter(|keys| !keys.trim().is_empty())
        && crate::shortcuts::KeyChord::parse(keys).is_none()
    {
        errors.push(ManifestError::new(
            format!("{path}.value"),
            format!("'{keys}' is not a key or shortcut"),
        ));
    }
}

fn check_non_empty(value: &str, path: &str, errors: &mut Vec<ManifestError>) {
    if value.trim().is_empty() {
        errors.push(ManifestError::new(path, "must not be empty"));
    }
}

fn check_opt_non_empty(value: &Option<String>, path: &str, errors: &mut Vec<ManifestError>) {
    if let Some(s) = value {
        check_non_empty(s, path, errors);
    }
}

fn check_localized(text: &LocalizedText, path: &str, errors: &mut Vec<ManifestError>) {
    if text.is_empty() {
        errors.push(ManifestError::new(
            path,
            "localized text must have at least one locale entry",
        ));
        return;
    }
    for (locale, value) in &text.0 {
        if locale.trim().is_empty() {
            errors.push(ManifestError::new(path, "locale key must not be empty"));
        }
        if value.trim().is_empty() {
            errors.push(ManifestError::new(
                format!("{path}.{locale}"),
                "localized string must not be empty",
            ));
        }
    }
}

fn collect_unique_ids<'a>(
    ids: impl Iterator<Item = &'a str>,
    path: &str,
    errors: &mut Vec<ManifestError>,
) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for (i, id) in ids.enumerate() {
        let item_path = format!("{path}[{i}].id");
        if id.trim().is_empty() {
            errors.push(ManifestError::new(item_path, "id must not be empty"));
        } else if !seen.insert(id.to_owned()) {
            errors.push(ManifestError::new(
                item_path,
                format!("duplicate id '{id}'"),
            ));
        }
    }
    seen
}

fn check_ref(
    id: &str,
    known: &BTreeSet<String>,
    path: &str,
    kind: &str,
    errors: &mut Vec<ManifestError>,
) {
    if id.trim().is_empty() {
        errors.push(ManifestError::new(path, "reference id must not be empty"));
    } else if !known.contains(id) {
        errors.push(ManifestError::new(
            path,
            format!("unknown {kind} id '{id}'"),
        ));
    }
}

fn validate_empty_state(
    spec: &EmptyStateSpec,
    path: &str,
    topic_ids: &BTreeSet<String>,
    errors: &mut Vec<ManifestError>,
) {
    check_localized(&spec.title, &format!("{path}.title"), errors);
    check_localized(&spec.description, &format!("{path}.description"), errors);
    if let Some(label) = &spec.primary_label {
        check_localized(label, &format!("{path}.primary_label"), errors);
    }
    check_opt_non_empty(
        &spec.primary_action_id,
        &format!("{path}.primary_action_id"),
        errors,
    );
    if spec.primary_action_id.is_some() && spec.primary_label.is_none() {
        errors.push(ManifestError::new(
            format!("{path}.primary_label"),
            "primary_action_id requires primary_label",
        ));
    }
    if let Some(label) = &spec.secondary_label {
        check_localized(label, &format!("{path}.secondary_label"), errors);
    }
    check_opt_non_empty(
        &spec.secondary_action_id,
        &format!("{path}.secondary_action_id"),
        errors,
    );
    if spec.secondary_action_id.is_some() && spec.secondary_label.is_none() {
        errors.push(ManifestError::new(
            format!("{path}.secondary_label"),
            "secondary_action_id requires secondary_label",
        ));
    }
    if let Some(topic_id) = &spec.guide_topic_id {
        check_ref(
            topic_id,
            topic_ids,
            &format!("{path}.guide_topic_id"),
            "topic",
            errors,
        );
    }
}
