//! Never-cover-the-subject spotlight card placement solver.

use serde::{Deserialize, Serialize};

/// Smallest supported shell window width in logical pixels.
pub const MIN_SHELL_WIDTH: f32 = 840.0;
/// Smallest supported shell window height in logical pixels.
pub const MIN_SHELL_HEIGHT: f32 = 540.0;
/// Default preferred spotlight card width.
pub const DEFAULT_CARD_WIDTH: f32 = 340.0;
/// Default preferred spotlight card height.
pub const DEFAULT_CARD_HEIGHT: f32 = 220.0;
/// Default safe window margin.
pub const DEFAULT_MARGIN: f32 = 16.0;
/// Default gap between target anchor and spotlight card.
pub const DEFAULT_GAP: f32 = 12.0;

const MIN_CARD_WIDTH: f32 = 180.0;
const MIN_CARD_HEIGHT: f32 = 100.0;
const EMERGENCY_MIN_WIDTH: f32 = 96.0;
const EMERGENCY_MIN_HEIGHT: f32 = 64.0;

/// Side of the target anchor where the spotlight card was placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSide {
    #[default]
    Right,
    Left,
    Bottom,
    Top,
    Center,
}

impl CardSide {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
            Self::Bottom => "bottom",
            Self::Top => "top",
            Self::Center => "center",
        }
    }
}

/// Axis-aligned rectangle in logical window coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Returns `true` if `self` and `other` share interior area (edge-touching is `false`).
    pub fn intersects(&self, other: &Self) -> bool {
        self.w > 0.0
            && self.h > 0.0
            && other.w > 0.0
            && other.h > 0.0
            && self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }
}

/// Computed spotlight card placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPlacement {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub side: CardSide,
    pub overlaps_target: bool,
}

impl CardPlacement {
    /// Returns the placed card bounds as a [`Rect`].
    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }
}

/// Places a spotlight card with default dimensions, margin, and gap.
pub fn place_card_default(window_w: f32, window_h: f32, target: Rect) -> CardPlacement {
    place_card(
        window_w,
        window_h,
        target,
        (DEFAULT_CARD_WIDTH, DEFAULT_CARD_HEIGHT),
        DEFAULT_MARGIN,
        DEFAULT_GAP,
    )
}

/// Centers a card inside the window bounds (used when a step has no mounted target).
pub fn center_card(
    window_w: f32,
    window_h: f32,
    card_size: (f32, f32),
    margin: f32,
) -> CardPlacement {
    let win_w = window_w.max(0.0);
    let win_h = window_h.max(0.0);
    let eff_m = margin.max(0.0).min(win_w * 0.25).min(win_h * 0.25);
    let max_w = (win_w - 2.0 * eff_m).max(0.0);
    let max_h = (win_h - 2.0 * eff_m).max(0.0);
    let w = card_size.0.max(0.0).min(max_w);
    let h = card_size.1.max(0.0).min(max_h);
    let x = ((win_w - w) * 0.5).clamp(eff_m, (win_w - eff_m - w).max(eff_m));
    let y = ((win_h - h) * 0.5).clamp(eff_m, (win_h - eff_m - h).max(eff_m));
    CardPlacement {
        x,
        y,
        w,
        h,
        side: CardSide::Center,
        overlaps_target: false,
    }
}

/// Computes the best spotlight card placement that keeps the card inside window
/// bounds and does **not** cover `target` whenever geometrically possible.
///
/// Preference order is `Right`, `Left`, `Bottom`, `Top`, falling back to shrinking
/// into the largest available strip and reducing `gap` to `0` before ever
/// overlapping the target.
pub fn place_card(
    window_w: f32,
    window_h: f32,
    target: Rect,
    card_size: (f32, f32),
    margin: f32,
    gap: f32,
) -> CardPlacement {
    let win_w = window_w.max(0.0);
    let win_h = window_h.max(0.0);
    let eff_margin = margin.max(0.0).min(win_w * 0.25).min(win_h * 0.25);
    let inner_left = eff_margin;
    let inner_top = eff_margin;
    let inner_right = (win_w - eff_margin).max(inner_left);
    let inner_bottom = (win_h - eff_margin).max(inner_top);
    let avail_total_w = (inner_right - inner_left).max(0.0);
    let avail_total_h = (inner_bottom - inner_top).max(0.0);

    let desired_w = card_size.0.max(0.0).min(avail_total_w);
    let desired_h = card_size.1.max(0.0).min(avail_total_h);
    let eff_gap = gap.max(0.0);

    // Phase 1: full desired size on preferred side order with requested gap.
    for side in [
        CardSide::Right,
        CardSide::Left,
        CardSide::Bottom,
        CardSide::Top,
    ] {
        if let Some(p) = try_side_exact(
            side,
            target,
            desired_w,
            desired_h,
            inner_left,
            inner_top,
            inner_right,
            inner_bottom,
            eff_gap,
        ) {
            return p;
        }
    }

    // Phase 2: shrink to fit the largest available strip with requested gap (legible floor).
    let min_w = MIN_CARD_WIDTH.min(desired_w);
    let min_h = MIN_CARD_HEIGHT.min(desired_h);
    if let Some(p) = best_shrunk_side(
        target,
        desired_w,
        desired_h,
        min_w,
        min_h,
        inner_left,
        inner_top,
        inner_right,
        inner_bottom,
        eff_gap,
    ) {
        return p;
    }

    // Phase 3: relax gap to 0 and try with outer window margin (and emergency floor)
    // so the subject is still never covered if any side strip exists.
    for (m_left, m_top, m_right, m_bottom, g, floor_w, floor_h) in [
        (
            inner_left,
            inner_top,
            inner_right,
            inner_bottom,
            0.0,
            min_w,
            min_h,
        ),
        (
            0.0,
            0.0,
            win_w,
            win_h,
            0.0,
            EMERGENCY_MIN_WIDTH.min(desired_w),
            EMERGENCY_MIN_HEIGHT.min(desired_h),
        ),
    ] {
        if let Some(p) = best_shrunk_side(
            target, desired_w, desired_h, floor_w, floor_h, m_left, m_top, m_right, m_bottom, g,
        ) {
            return p;
        }
    }

    // Phase 4: target occupies essentially the entire window; center fallback.
    let mut fallback = center_card(win_w, win_h, (desired_w, desired_h), eff_margin);
    fallback.overlaps_target = fallback.rect().intersects(&target);
    fallback
}

#[allow(clippy::too_many_arguments)]
fn try_side_exact(
    side: CardSide,
    target: Rect,
    w: f32,
    h: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    gap: f32,
) -> Option<CardPlacement> {
    let (x, y) = match side {
        CardSide::Right => {
            let x = target.right() + gap;
            if x + w > right {
                return None;
            }
            let y = clamp_span(target.y, h, top, bottom);
            (x, y)
        }
        CardSide::Left => {
            let x = target.x - gap - w;
            if x < left {
                return None;
            }
            let y = clamp_span(target.y, h, top, bottom);
            (x, y)
        }
        CardSide::Bottom => {
            let y = target.bottom() + gap;
            if y + h > bottom {
                return None;
            }
            let x = clamp_span(target.x, w, left, right);
            (x, y)
        }
        CardSide::Top => {
            let y = target.y - gap - h;
            if y < top {
                return None;
            }
            let x = clamp_span(target.x, w, left, right);
            (x, y)
        }
        CardSide::Center => return None,
    };

    let placement = CardPlacement {
        x,
        y,
        w,
        h,
        side,
        overlaps_target: false,
    };
    if placement.rect().intersects(&target) {
        None
    } else {
        Some(placement)
    }
}

#[allow(clippy::too_many_arguments)]
fn best_shrunk_side(
    target: Rect,
    desired_w: f32,
    desired_h: f32,
    min_w: f32,
    min_h: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    gap: f32,
) -> Option<CardPlacement> {
    let max_h = (bottom - top).max(0.0);
    let max_w = (right - left).max(0.0);

    let candidates = [
        (CardSide::Right, right - (target.right() + gap), max_h),
        (CardSide::Left, (target.x - gap) - left, max_h),
        (CardSide::Bottom, max_w, bottom - (target.bottom() + gap)),
        (CardSide::Top, max_w, (target.y - gap) - top),
    ];

    let mut best: Option<(f32, CardPlacement)> = None;
    for (side, avail_w, avail_h) in candidates {
        let w = avail_w.min(desired_w);
        let h = avail_h.min(desired_h);
        if w < min_w || h < min_h || w <= 0.0 || h <= 0.0 {
            continue;
        }
        if let Some(p) = try_side_exact(side, target, w, h, left, top, right, bottom, gap) {
            let area = w * h;
            let replace = match &best {
                None => true,
                Some((best_area, _)) => area > *best_area + 1.0,
            };
            if replace {
                best = Some((area, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

fn clamp_span(preferred_start: f32, size: f32, min_edge: f32, max_edge: f32) -> f32 {
    let upper = (max_edge - size).max(min_edge);
    preferred_start.clamp(min_edge, upper)
}
