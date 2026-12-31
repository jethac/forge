//! Runs a tour unattended in the running application.
//!
//! The manifest says everything the run needs: `start_state` is where the app
//! starts, `input` is what a person would do in an action step, and an action
//! step with `advance_on_action` runs that action through the app's own
//! [`Commands`]. Anything that goes wrong is a [`TourFailure`] naming the step.

use std::fmt;
use std::rc::Rc;

use super::controller::GuideController;
use super::manifest::{GuideManifest, StepKind, TourInputSpec, TourStepSpec};
use super::placement::Rect;
use crate::commands::Commands;

/// The tour card's buttons that move a tour on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourCardButton {
    /// "Next", or "Done" on the last step.
    Next,
    /// "Checked & continue" on a check step.
    Confirm,
}

impl TourCardButton {
    /// The [`GuideController::handle_event`] kind the button raises.
    pub const fn event(self) -> &'static str {
        match self {
            Self::Next => "tour-next",
            Self::Confirm => "tour-check-confirm",
        }
    }
}

/// The running application, as [`run_tour_live`] drives it.
/// `testing::Headless` implements it for windows without a display.
pub trait TourDriver {
    fn guide(&self) -> GuideController;
    fn commands(&self) -> Rc<Commands>;

    /// Does what one `input` entry says. The error says what was wrong with it.
    fn apply_input(&mut self, input: &TourInputSpec) -> Result<(), String>;

    /// Lets layout, timers and change handlers finish.
    fn settle(&mut self) {}

    /// Presses a button of the tour card. By default it raises the event the
    /// button raises, without the button.
    fn press_card(&mut self, button: TourCardButton) -> Result<(), String> {
        self.guide().handle_event(button.event(), "");
        Ok(())
    }

    /// The tour card as laid out. `None` checks the planned one.
    fn card_rect(&self) -> Option<Rect> {
        None
    }

    /// The size of the window that shows the tour, if the driver knows it.
    fn window_size(&self) -> Option<(f32, f32)> {
        None
    }
}

/// Why [`Commands::invoke`] would not run an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionProblem {
    /// The catalogue has no such action.
    NotInCatalogue,
    /// The action exists, but does nothing when invoked.
    NoHandler,
    /// The action is disabled, with the reason it gives.
    Disabled(Option<String>),
    /// Practice mode blocks it.
    Blocked,
}

/// A failure of an unattended tour.
#[derive(Clone, Debug, PartialEq)]
pub enum TourFailure {
    UnknownTour {
        tour_id: String,
    },
    /// The app did not open in the tour's `start_state` (`None`: the default).
    StartState {
        tour_id: String,
        state: Option<String>,
        reason: String,
    },
    DidNotStart {
        tour_id: String,
    },
    /// Nothing runs the action the step waits for.
    MissingHandler {
        step_id: String,
        action_id: String,
        problem: ActionProblem,
    },
    /// The step waits for an event and has no `input` that would cause it.
    MissingInput {
        step_id: String,
        event_id: String,
    },
    InputFailed {
        step_id: String,
        input: String,
        reason: String,
    },
    CardFailed {
        step_id: String,
        reason: String,
    },
    TargetNotVisible {
        step_id: String,
    },
    CardCoversTarget {
        step_id: String,
        card: Rect,
        target: Rect,
    },
    CardLeavesWindow {
        step_id: String,
        card: Rect,
        window: (f32, f32),
    },
    /// The step was carried out and its `expected_event` never came.
    MissingEvent {
        step_id: String,
        event_id: String,
    },
    /// The step was carried out and the tour still waits at it.
    DidNotAdvance {
        step_id: String,
    },
    DidNotComplete {
        tour_id: String,
    },
}

impl fmt::Display for TourFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTour { tour_id } => write!(f, "unknown tour_id '{tour_id}'"),
            Self::StartState {
                tour_id,
                state,
                reason,
            } => write!(
                f,
                "tour '{tour_id}': could not start from {}: {reason}",
                match state {
                    Some(state) => format!("state '{state}'"),
                    None => "the default state".to_owned(),
                }
            ),
            Self::DidNotStart { tour_id } => write!(f, "tour '{tour_id}' did not start"),
            Self::MissingHandler {
                step_id,
                action_id,
                problem,
            } => {
                write!(f, "step '{step_id}': action '{action_id}' ")?;
                match problem {
                    ActionProblem::NotInCatalogue => f.write_str("is not in the catalogue"),
                    ActionProblem::NoHandler => f.write_str("has no handler"),
                    ActionProblem::Disabled(Some(reason)) => write!(f, "is disabled: {reason}"),
                    ActionProblem::Disabled(None) => f.write_str("is disabled"),
                    ActionProblem::Blocked => f.write_str("is blocked by practice mode"),
                }
            }
            Self::MissingInput { step_id, event_id } => write!(
                f,
                "step '{step_id}' waits for event '{event_id}' and has no input that causes it"
            ),
            Self::InputFailed {
                step_id,
                input,
                reason,
            } => write!(f, "step '{step_id}': could not {input}: {reason}"),
            Self::CardFailed { step_id, reason } => {
                write!(f, "step '{step_id}': the tour card: {reason}")
            }
            Self::TargetNotVisible { step_id } => {
                write!(f, "step '{step_id}': the target is not visible")
            }
            Self::CardCoversTarget {
                step_id,
                card,
                target,
            } => write!(f, "step '{step_id}': the card {card:?} covers {target:?}"),
            Self::CardLeavesWindow {
                step_id,
                card,
                window: (width, height),
            } => write!(
                f,
                "step '{step_id}': the card {card:?} leaves the {width}x{height} window"
            ),
            Self::MissingEvent { step_id, event_id } => {
                write!(f, "step '{step_id}': event '{event_id}' was not recorded")
            }
            Self::DidNotAdvance { step_id } => write!(
                f,
                "step '{step_id}': the tour did not move on after the step was carried out"
            ),
            Self::DidNotComplete { tour_id } => write!(f, "tour '{tour_id}' did not complete"),
        }
    }
}

impl std::error::Error for TourFailure {}

/// What [`run_tour_live`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveTourReport {
    pub tour_id: String,
    pub journey_id: Option<String>,
    pub start_state: Option<String>,
    pub completed: bool,
    /// The steps the tour stopped at, in order.
    pub steps: Vec<String>,
    /// The steps before the last one reached that the tour passed over,
    /// because their control was not there.
    pub skipped: Vec<String>,
    pub failures: Vec<TourFailure>,
}

impl LiveTourReport {
    pub fn is_ok(&self) -> bool {
        self.completed && self.failures.is_empty()
    }

    fn fail(mut self, failure: TourFailure) -> Self {
        self.failures.push(failure);
        self
    }
}

impl fmt::Display for LiveTourReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tour '{}': {}",
            self.tour_id,
            if self.is_ok() { "ok" } else { "failed" }
        )?;
        for failure in &self.failures {
            write!(f, "\n  - {failure}")?;
        }
        Ok(())
    }
}

/// Runs the tour `tour_id` of `manifest` from start to end in a real app.
///
/// `launch` opens the app in the given fixture state, or its default one for
/// `None`, usually with
/// [`FixtureRegistry::launch`](crate::fixture::FixtureRegistry::launch). For
/// each step the run checks that the target shows and that the card neither
/// covers it nor leaves the window, then
///
/// - presses the card's button on an info or check step;
/// - on an action step applies `input`, and if the step still waits for
///   `advance_on_action`, runs that action through [`Commands::invoke`].
///
/// The run ends at the first step that can't be carried out.
pub fn run_tour_live<D: TourDriver>(
    manifest: &GuideManifest,
    tour_id: &str,
    launch: impl FnOnce(Option<&str>) -> Result<D, String>,
) -> LiveTourReport {
    let mut report = LiveTourReport {
        tour_id: tour_id.to_owned(),
        ..Default::default()
    };
    let unknown = || TourFailure::UnknownTour {
        tour_id: tour_id.to_owned(),
    };
    let Some(tour) = manifest.tour(tour_id) else {
        return report.fail(unknown());
    };
    report.journey_id = tour.journey_id.clone();
    report.start_state = tour.start_state.clone();
    let mut driver = match launch(tour.start_state.as_deref()) {
        Ok(driver) => driver,
        Err(reason) => {
            return report.fail(TourFailure::StartState {
                tour_id: tour_id.to_owned(),
                state: tour.start_state.clone(),
                reason,
            });
        }
    };
    let guide = driver.guide();
    if guide.manifest().tour(tour_id).is_none() {
        return report.fail(unknown());
    }
    // A first launch opens with these over the window.
    guide.handle_event("dismiss-first-run", "");
    guide.handle_event("close-checklist", "");
    driver.settle();
    guide.handle_event("start-tour", tour_id);
    driver.settle();

    let mut passed = 0;
    while let Some((_, step_id, index)) = guide
        .active_tour_step()
        .filter(|(active, _, _)| active == tour_id)
    {
        let Some(step) = tour.steps.get(index).filter(|step| step.id == step_id) else {
            // The app runs another version of the tour than `manifest`.
            return report.fail(TourFailure::DidNotStart {
                tour_id: tour_id.to_owned(),
            });
        };
        if index < passed {
            return report.fail(TourFailure::DidNotAdvance { step_id });
        }
        report
            .skipped
            .extend(tour.steps[passed..index].iter().map(|step| step.id.clone()));
        passed = index + 1;
        report.steps.push(step_id.clone());

        check_card(&driver, &guide, &step_id, &mut report.failures);
        if let Err(failure) = carry_out(&mut driver, &guide, tour_id, step) {
            return report.fail(failure);
        }
        if is_at(&guide, tour_id, &step_id) {
            return report.fail(TourFailure::DidNotAdvance { step_id });
        }
        if let Some(event_id) = &step.expected_event
            && !guide.has_seen_event(event_id)
        {
            report.failures.push(TourFailure::MissingEvent {
                step_id,
                event_id: event_id.clone(),
            });
        }
    }
    report.completed = guide.is_tour_completed(tour_id);
    if report.steps.is_empty() {
        return report.fail(TourFailure::DidNotStart {
            tour_id: tour_id.to_owned(),
        });
    }
    if !report.completed {
        return report.fail(TourFailure::DidNotComplete {
            tour_id: tour_id.to_owned(),
        });
    }
    report
}

fn is_at(guide: &GuideController, tour_id: &str, step_id: &str) -> bool {
    guide
        .active_tour_step()
        .is_some_and(|(tour, step, _)| tour == tour_id && step == step_id)
}

fn check_card(
    driver: &impl TourDriver,
    guide: &GuideController,
    step_id: &str,
    failures: &mut Vec<TourFailure>,
) {
    let view = guide.view().spotlight;
    let step_id = step_id.to_owned();
    if !view.target_visible {
        failures.push(TourFailure::TargetNotVisible { step_id });
        return;
    }
    let target = Rect {
        x: view.target_x,
        y: view.target_y,
        w: view.target_w,
        h: view.target_h,
    };
    let card = driver.card_rect().unwrap_or(Rect {
        x: view.card_x,
        y: view.card_y,
        w: view.card_w,
        h: view.card_h,
    });
    if card.intersects(&target) {
        failures.push(TourFailure::CardCoversTarget {
            step_id: step_id.clone(),
            card,
            target,
        });
    }
    if let Some(window) = driver.window_size()
        && (card.x < 0.0 || card.y < 0.0 || card.right() > window.0 || card.bottom() > window.1)
    {
        failures.push(TourFailure::CardLeavesWindow {
            step_id,
            card,
            window,
        });
    }
}

fn carry_out(
    driver: &mut impl TourDriver,
    guide: &GuideController,
    tour_id: &str,
    step: &TourStepSpec,
) -> Result<(), TourFailure> {
    let step_id = || step.id.clone();
    let button = match step.kind {
        StepKind::Info => TourCardButton::Next,
        StepKind::Check => TourCardButton::Confirm,
        StepKind::Action => {
            for input in &step.input {
                driver
                    .apply_input(input)
                    .map_err(|reason| TourFailure::InputFailed {
                        step_id: step_id(),
                        input: input.to_string(),
                        reason,
                    })?;
                driver.settle();
            }
            if !is_at(guide, tour_id, &step.id) {
                return Ok(());
            }
            if let Some(action_id) = &step.advance_on_action {
                run_action(&driver.commands(), action_id).map_err(|problem| {
                    TourFailure::MissingHandler {
                        step_id: step_id(),
                        action_id: action_id.clone(),
                        problem,
                    }
                })?;
                driver.settle();
            } else if let Some(event_id) = &step.advance_on_event
                && step.input.is_empty()
            {
                return Err(TourFailure::MissingInput {
                    step_id: step_id(),
                    event_id: event_id.clone(),
                });
            }
            return Ok(());
        }
    };
    driver
        .press_card(button)
        .map_err(|reason| TourFailure::CardFailed {
            step_id: step_id(),
            reason,
        })?;
    driver.settle();
    Ok(())
}

fn run_action(commands: &Commands, action_id: &str) -> Result<(), ActionProblem> {
    let action = commands
        .action(action_id)
        .ok_or(ActionProblem::NotInCatalogue)?;
    if action.is_disabled() {
        return Err(ActionProblem::Disabled(action.reason()));
    }
    // Without this the guide would count an action that does nothing as done.
    if !action.has_handler() {
        return Err(ActionProblem::NoHandler);
    }
    if commands.invoke(action_id) {
        Ok(())
    } else {
        Err(ActionProblem::Blocked)
    }
}
