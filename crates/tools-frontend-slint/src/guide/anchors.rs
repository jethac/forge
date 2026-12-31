//! Multi-window anchor geometry registry for tours, beacons, and "Show me".

use std::collections::{BTreeMap, BTreeSet};

use super::placement::Rect;

/// Geometry and visibility metadata reported by a mounted `GuideAnchor`.
#[derive(Clone, Debug, PartialEq)]
pub struct AnchorRect {
    pub anchor_id: String,
    pub window_id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub visible: bool,
    pub named: bool,
    pub label: String,
}

impl AnchorRect {
    /// Returns the anchor rectangle in logical window coordinates.
    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            w: self.width,
            h: self.height,
        }
    }

    /// Returns `true` when the anchor is visible and has positive area.
    pub fn is_renderable(&self) -> bool {
        self.visible
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    /// Returns `true` when the anchor is visible, has positive area, and is visibly named.
    pub fn is_visible_named(&self) -> bool {
        self.is_renderable() && self.named && !self.label.trim().is_empty()
    }
}

/// Tracks mounted guide anchors across one or more native windows.
#[derive(Clone, Debug, Default)]
pub struct AnchorRegistry {
    entries: BTreeMap<(String, String), AnchorRect>,
    /// The refresh each anchor last answered.
    seen: BTreeMap<(String, String), i32>,
}

impl AnchorRegistry {
    /// Creates an empty anchor registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or updates an anchor keyed by `(window_id, anchor_id)`.
    pub fn register(&mut self, rect: AnchorRect) {
        self.entries
            .insert((rect.window_id.clone(), rect.anchor_id.clone()), rect);
    }

    /// Notes that an anchor reported during refresh `serial`.
    pub(super) fn mark_seen(&mut self, window_id: &str, anchor_id: &str, serial: i32) {
        self.seen
            .insert((window_id.to_owned(), anchor_id.to_owned()), serial);
    }

    /// Removes the anchors of `window_id` that did not answer refresh `serial`.
    pub(super) fn drop_unseen(&mut self, window_id: &str, serial: i32) {
        let seen = &self.seen;
        self.entries
            .retain(|key, _| key.0 != window_id || seen.get(key) == Some(&serial));
    }

    /// Removes an anchor from a specific window.
    pub fn unmount(&mut self, window_id: &str, anchor_id: &str) -> Option<AnchorRect> {
        self.entries
            .remove(&(window_id.to_owned(), anchor_id.to_owned()))
    }

    /// Removes all anchors belonging to `window_id` (for example when a window closes).
    pub fn clear_window(&mut self, window_id: &str) {
        self.entries.retain(|(wid, _), _| wid != window_id);
    }

    /// Looks up an anchor in a specific window.
    pub fn get(&self, window_id: &str, anchor_id: &str) -> Option<&AnchorRect> {
        self.entries
            .get(&(window_id.to_owned(), anchor_id.to_owned()))
    }

    /// Looks up `anchor_id` in any window, preferring visible anchors.
    pub fn find_any(&self, anchor_id: &str) -> Option<&AnchorRect> {
        let mut fallback = None;
        for ((_, aid), rect) in &self.entries {
            if aid == anchor_id {
                if rect.is_renderable() {
                    return Some(rect);
                }
                if fallback.is_none() {
                    fallback = Some(rect);
                }
            }
        }
        fallback
    }

    /// Looks up `anchor_id`, preferring a renderable match in `preferred_window`,
    /// then any renderable match in another window, then any mounted match.
    pub fn find_preferred(&self, anchor_id: &str, preferred_window: &str) -> Option<&AnchorRect> {
        if let Some(rect) = self.get(preferred_window, anchor_id)
            && rect.is_renderable()
        {
            return Some(rect);
        }
        self.find_any(anchor_id)
    }

    /// Lists all anchors registered in `window_id`.
    pub fn all_in_window(&self, window_id: &str) -> Vec<&AnchorRect> {
        self.entries
            .iter()
            .filter(|((wid, _), _)| wid == window_id)
            .map(|(_, rect)| rect)
            .collect()
    }

    /// Lists all visible, named anchors across all windows (used for fresh-launch checks).
    pub fn visible_named_anchors(&self) -> Vec<&AnchorRect> {
        self.entries
            .values()
            .filter(|rect| rect.is_visible_named())
            .collect()
    }

    /// Lists all registered anchors across all windows.
    pub fn all(&self) -> Vec<&AnchorRect> {
        self.entries.values().collect()
    }

    /// Collects the distinct set of currently registered anchor IDs.
    pub fn anchor_ids(&self) -> BTreeSet<String> {
        self.entries
            .values()
            .map(|rect| rect.anchor_id.clone())
            .collect()
    }

    /// Number of registered `(window_id, anchor_id)` entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no anchors are registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Removes all anchors across all windows.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
