//! Private learning-progress persistence adapter over [`PreferenceStore`].
//!
//! Privacy invariant: ONLY learning state is persisted (first-run flag, selected
//! role, show-everything toggle, completed tour/checklist IDs, dismissed beacon
//! IDs, and seen event IDs). Search queries, filenames, document content, and
//! arbitrary free text are explicitly NEVER stored.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::preferences::{PreferenceError, PreferenceStore, PreferenceValue, PreferenceValues};

/// Preference namespace reserved for the Forge Guide Kit.
pub const GUIDE_PREF_NAMESPACE: &str = "forge.guide";
/// Current schema version for guide preference records.
pub const GUIDE_PREF_VERSION: u32 = 1;

const KEY_FIRST_RUN_SEEN: &str = "first_run_seen";
const KEY_ACTIVE_ROLE_ID: &str = "active_role_id";
const KEY_SHOW_EVERYTHING: &str = "show_everything";
const KEY_COMPLETED_TOURS: &str = "completed_tours";
const KEY_COMPLETED_CHECKLIST: &str = "completed_checklist";
const KEY_DISMISSED_BEACONS: &str = "dismissed_beacons";
const KEY_SEEN_EVENTS: &str = "seen_events";

/// Exhaustive allowlist of keys written and removed by the guide persistence adapter.
pub const GUIDE_PREF_KEYS: [&str; 7] = [
    KEY_FIRST_RUN_SEEN,
    KEY_ACTIVE_ROLE_ID,
    KEY_SHOW_EVERYTHING,
    KEY_COMPLETED_TOURS,
    KEY_COMPLETED_CHECKLIST,
    KEY_DISMISSED_BEACONS,
    KEY_SEEN_EVENTS,
];

/// Persisted private learning progress. Contains zero free-text or user content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideProgress {
    pub first_run_seen: bool,
    pub active_role_id: Option<String>,
    pub show_everything: bool,
    pub completed_tours: BTreeSet<String>,
    pub completed_checklist: BTreeSet<String>,
    pub dismissed_beacons: BTreeSet<String>,
    pub seen_events: BTreeSet<String>,
}

/// Thin wrapper around a [`PreferenceStore`] scoped to guide progress keys.
#[derive(Clone)]
pub struct GuidePersistence {
    store: Arc<dyn PreferenceStore>,
    namespace: String,
    version: u32,
}

impl GuidePersistence {
    /// Creates an adapter using the default `"forge.guide"` namespace and version `1`.
    pub fn new(store: Arc<dyn PreferenceStore>) -> Self {
        Self {
            store,
            namespace: GUIDE_PREF_NAMESPACE.to_owned(),
            version: GUIDE_PREF_VERSION,
        }
    }

    /// Creates an adapter with an explicit namespace and version.
    pub fn with_namespace(
        store: Arc<dyn PreferenceStore>,
        namespace: impl Into<String>,
        version: u32,
    ) -> Self {
        Self {
            store,
            namespace: namespace.into(),
            version,
        }
    }

    pub fn load(&self) -> Result<GuideProgress, PreferenceError> {
        load_from_ns(self.store.as_ref(), &self.namespace, self.version)
    }

    pub fn save(&self, progress: &GuideProgress) -> Result<(), PreferenceError> {
        save_to_ns(self.store.as_ref(), &self.namespace, self.version, progress)
    }

    pub fn reset(&self) -> Result<(), PreferenceError> {
        reset_in_ns(self.store.as_ref(), &self.namespace, self.version)
    }
}

/// Loads [`GuideProgress`] from `store` under `GUIDE_PREF_NAMESPACE` v`GUIDE_PREF_VERSION`.
/// Unknown keys (if any) are ignored and never propagated.
pub fn load_guide_progress(store: &dyn PreferenceStore) -> Result<GuideProgress, PreferenceError> {
    load_from_ns(store, GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION)
}

/// Saves ONLY allowed learning-progress keys to `store` under `GUIDE_PREF_NAMESPACE`
/// v`GUIDE_PREF_VERSION`, preserving any unrelated keys if present.
pub fn save_guide_progress(
    store: &dyn PreferenceStore,
    progress: &GuideProgress,
) -> Result<(), PreferenceError> {
    save_to_ns(store, GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION, progress)
}

/// Removes ONLY guide keys from `store`, leaving unrelated namespaces and keys untouched.
pub fn reset_guide(store: &dyn PreferenceStore) -> Result<(), PreferenceError> {
    reset_in_ns(store, GUIDE_PREF_NAMESPACE, GUIDE_PREF_VERSION)
}

fn load_from_ns(
    store: &dyn PreferenceStore,
    namespace: &str,
    version: u32,
) -> Result<GuideProgress, PreferenceError> {
    let values = store.read(namespace, version)?;
    let mut progress = GuideProgress::default();

    if let Some(PreferenceValue::Bool(v)) = values.get(KEY_FIRST_RUN_SEEN) {
        progress.first_run_seen = *v;
    }
    if let Some(PreferenceValue::String(v)) = values.get(KEY_ACTIVE_ROLE_ID)
        && !v.trim().is_empty()
    {
        progress.active_role_id = Some(v.clone());
    }
    if let Some(PreferenceValue::Bool(v)) = values.get(KEY_SHOW_EVERYTHING) {
        progress.show_everything = *v;
    }
    progress.completed_tours = read_set(&values, KEY_COMPLETED_TOURS);
    progress.completed_checklist = read_set(&values, KEY_COMPLETED_CHECKLIST);
    progress.dismissed_beacons = read_set(&values, KEY_DISMISSED_BEACONS);
    progress.seen_events = read_set(&values, KEY_SEEN_EVENTS);

    Ok(progress)
}

fn save_to_ns(
    store: &dyn PreferenceStore,
    namespace: &str,
    version: u32,
    progress: &GuideProgress,
) -> Result<(), PreferenceError> {
    let mut values = store.read(namespace, version).unwrap_or_default();

    values.insert(
        KEY_FIRST_RUN_SEEN.to_owned(),
        PreferenceValue::Bool(progress.first_run_seen),
    );
    match &progress.active_role_id {
        Some(role) if !role.trim().is_empty() => {
            values.insert(
                KEY_ACTIVE_ROLE_ID.to_owned(),
                PreferenceValue::String(role.clone()),
            );
        }
        _ => {
            values.remove(KEY_ACTIVE_ROLE_ID);
        }
    }
    values.insert(
        KEY_SHOW_EVERYTHING.to_owned(),
        PreferenceValue::Bool(progress.show_everything),
    );
    write_set(&mut values, KEY_COMPLETED_TOURS, &progress.completed_tours)?;
    write_set(
        &mut values,
        KEY_COMPLETED_CHECKLIST,
        &progress.completed_checklist,
    )?;
    write_set(
        &mut values,
        KEY_DISMISSED_BEACONS,
        &progress.dismissed_beacons,
    )?;
    write_set(&mut values, KEY_SEEN_EVENTS, &progress.seen_events)?;

    store.write(namespace, version, &values)
}

fn reset_in_ns(
    store: &dyn PreferenceStore,
    namespace: &str,
    version: u32,
) -> Result<(), PreferenceError> {
    let mut values = store.read(namespace, version)?;
    let mut changed = false;
    for key in GUIDE_PREF_KEYS {
        if values.remove(key).is_some() {
            changed = true;
        }
    }
    if changed {
        store.write(namespace, version, &values)?;
    }
    Ok(())
}

fn read_set(values: &PreferenceValues, key: &str) -> BTreeSet<String> {
    let Some(PreferenceValue::String(raw)) = values.get(key) else {
        return BTreeSet::new();
    };
    serde_json::from_str::<BTreeSet<String>>(raw).unwrap_or_default()
}

fn write_set(
    values: &mut PreferenceValues,
    key: &str,
    set: &BTreeSet<String>,
) -> Result<(), PreferenceError> {
    let raw = serde_json::to_string(set)?;
    values.insert(key.to_owned(), PreferenceValue::String(raw));
    Ok(())
}
