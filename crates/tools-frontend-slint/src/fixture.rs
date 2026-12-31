//! Fixture mode: launching an application into a named, synthetic state.
//!
//! An app fills a [`FixtureRegistry`] with its states. Each is a closure that
//! loads synthetic data into the running app and applies any follow-up
//! actions. The same registry then serves the command line
//! ([`FixtureCommand`]), tests and captures (`testing`, behind the feature of
//! that name) and unattended tours
//! ([`run_tour_live`](crate::guide::run_tour_live)).
//!
//! ```
//! use jethac_forge_slint::fixture::{FixtureCommand, FixtureEnv, FixtureRegistry};
//!
//! struct App { pieces: std::cell::RefCell<Vec<String>> }
//! let registry = FixtureRegistry::<App>::new()
//!     .state("fresh", "A first launch", |_, _| Ok(()))
//!     .state("library/dense", "Many pieces", |app, env| {
//!         let mut rng = env.rng();
//!         *app.pieces.borrow_mut() = (0..60).map(|i| format!("Piece {i}-{}", rng.below(10))).collect();
//!         Ok(())
//!     });
//!
//! let args = ["--fixture", "--state", "library/dense", "--dark"].map(str::to_owned);
//! let (command, rest) = FixtureCommand::parse(args).unwrap();
//! assert_eq!(rest, ["--dark"]);
//! let FixtureCommand::Launch(state) = command else { unreachable!() };
//! let name = registry.resolve(state.as_deref()).unwrap().to_owned();
//! // `env.data_dir()` is new and empty, and goes away with `running`.
//! let running = registry
//!     .launch(&name, |_env: &FixtureEnv| Ok(App { pieces: Default::default() }))
//!     .unwrap();
//! assert_eq!(running.app.pieces.borrow().len(), 60);
//! ```

use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use crate::commands::Commands;
use crate::guide::GuideController;

/// When every fixture takes place: 2026-01-15 09:41:00 UTC.
pub const FIXTURE_TIME: Duration = Duration::from_secs(1_768_470_060);
/// The seed of [`FixtureEnv::rng`] unless [`FixtureRegistry::seed`] sets another.
pub const FIXTURE_SEED: u64 = 0x_f0_96_e5;

/// Where an application reads the time. Hold one and call [`Clock::now`]
/// wherever a time is shown, so that a fixture can fix it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clock {
    #[default]
    System,
    Fixed(SystemTime),
}

impl Clock {
    pub fn now(self) -> SystemTime {
        match self {
            Self::System => SystemTime::now(),
            Self::Fixed(time) => time,
        }
    }
}

/// Seeded random numbers (SplitMix64), the same on every platform and run.
/// For synthetic data, not for anything secret.
#[derive(Clone, Debug)]
pub struct FixtureRng(u64);

impl FixtureRng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `0..bound` (0 when `bound` is 0).
    pub fn below(&mut self, bound: usize) -> usize {
        ((u128::from(self.next_u64()) * bound as u128) >> 64) as usize
    }

    /// One of `items`, or `None` when there are none.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        items.get(self.below(items.len()))
    }
}

/// A new, empty directory, removed with everything in it when dropped.
#[derive(Debug)]
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let nanos = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |time| time.subsec_nanos());
            let path = std::env::temp_dir().join(format!(
                "forge-fixture-{}-{}-{nanos}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            // Never an existing directory: a leftover would not be a clean start.
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a fixture launch runs in: an empty data directory, a fixed time and a
/// seed.
#[derive(Debug)]
pub struct FixtureEnv {
    dir: TempDir,
    now: SystemTime,
    seed: u64,
}

impl FixtureEnv {
    /// Where the app must keep its settings, layouts and guide progress for
    /// this launch. Removed when the launch ends.
    pub fn data_dir(&self) -> &Path {
        &self.dir.0
    }

    /// The clock to give the app.
    pub fn clock(&self) -> Clock {
        Clock::Fixed(self.now)
    }

    pub fn now(&self) -> SystemTime {
        self.now
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Random numbers for synthetic data, from the start of the seed's sequence.
    pub fn rng(&self) -> FixtureRng {
        FixtureRng::new(self.seed)
    }
}

/// Why a fixture could not be launched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixtureError {
    UnknownState {
        name: String,
        known: Vec<String>,
    },
    NoStates,
    /// The command line does not make sense.
    Usage(String),
    /// The data directory, the app's launch or the state's own closure failed.
    Launch {
        state: String,
        reason: String,
    },
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownState { name, known } => {
                write!(
                    f,
                    "unknown fixture state '{name}' (known: {})",
                    known.join(", ")
                )
            }
            Self::NoStates => f.write_str("the application registers no fixture states"),
            Self::Usage(message) => f.write_str(message),
            Self::Launch { state, reason } => write!(f, "fixture state '{state}': {reason}"),
        }
    }
}

impl std::error::Error for FixtureError {}

type ApplyState<A> = Rc<dyn Fn(&A, &FixtureEnv) -> Result<(), String>>;

/// A named state of the application `A`.
pub struct FixtureState<A> {
    pub name: String,
    pub description: String,
    apply: ApplyState<A>,
}

impl<A> fmt::Debug for FixtureState<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FixtureState")
            .field("name", &self.name)
            .field("description", &self.description)
            .finish_non_exhaustive()
    }
}

/// The states an application can be launched into. `A` is whatever the app's
/// launch returns: the thing the state closures act on.
#[derive(Debug)]
pub struct FixtureRegistry<A> {
    states: Vec<FixtureState<A>>,
    now: SystemTime,
    seed: u64,
}

impl<A> Default for FixtureRegistry<A> {
    fn default() -> Self {
        Self {
            states: Vec::new(),
            now: SystemTime::UNIX_EPOCH + FIXTURE_TIME,
            seed: FIXTURE_SEED,
        }
    }
}

impl<A> FixtureRegistry<A> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a state. The first one is the default. `apply` runs once the app's
    /// main window exists, before it is drawn.
    ///
    /// # Panics
    ///
    /// When the name is taken, or is not made of `a-z`, `0-9`, `-`, `_` and
    /// `/` (it becomes part of a file name in captures).
    pub fn state(
        mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        apply: impl Fn(&A, &FixtureEnv) -> Result<(), String> + 'static,
    ) -> Self {
        let name = name.into();
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_/".contains(c);
        assert!(
            !name.is_empty() && name.chars().all(allowed) && !name.starts_with('-'),
            "fixture state name '{name}' may only hold a-z, 0-9, '-', '_' and '/'"
        );
        // Captures write "library/dense" as "library-dense".
        assert!(
            self.states
                .iter()
                .all(|state| state.name.replace('/', "-") != name.replace('/', "-")),
            "fixture state '{name}' is already registered"
        );
        self.states.push(FixtureState {
            name,
            description: description.into(),
            apply: Rc::new(apply),
        });
        self
    }

    /// The time every launch sees, instead of [`FIXTURE_TIME`].
    pub fn at(mut self, now: SystemTime) -> Self {
        self.now = now;
        self
    }

    /// The seed every launch gets, instead of [`FIXTURE_SEED`].
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn states(&self) -> &[FixtureState<A>] {
        &self.states
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.states.iter().map(|state| state.name.as_str())
    }

    /// The state called `name`, or the first one registered for `None`.
    pub fn resolve(&self, name: Option<&str>) -> Result<&str, FixtureError> {
        self.find(name).map(|state| state.name.as_str())
    }

    fn find(&self, name: Option<&str>) -> Result<&FixtureState<A>, FixtureError> {
        let first = self.states.first().ok_or(FixtureError::NoStates)?;
        let Some(name) = name else {
            return Ok(first);
        };
        self.states
            .iter()
            .find(|state| state.name == name)
            .ok_or_else(|| FixtureError::UnknownState {
                name: name.to_owned(),
                known: self.names().map(str::to_owned).collect(),
            })
    }

    /// One line per state, for `--list-states`: the name, a tab, what it shows.
    pub fn listing(&self) -> String {
        self.states
            .iter()
            .map(|state| format!("{}\t{}\n", state.name, state.description))
            .collect()
    }

    /// Opens the app with `open` in a fresh [`FixtureEnv`], then puts it into
    /// the state `name`.
    pub fn launch(
        &self,
        name: &str,
        open: impl FnOnce(&FixtureEnv) -> Result<A, String>,
    ) -> Result<Launched<A>, FixtureError> {
        let state = self.find(Some(name))?;
        let failed = |reason: String| FixtureError::Launch {
            state: name.to_owned(),
            reason,
        };
        let env = FixtureEnv {
            dir: TempDir::new().map_err(|error| failed(error.to_string()))?,
            now: self.now,
            seed: self.seed,
        };
        let app = open(&env).map_err(failed)?;
        (state.apply)(&app, &env).map_err(failed)?;
        Ok(Launched {
            app,
            env,
            state: name.to_owned(),
        })
    }
}

/// An application running in a fixture state. Dropping it closes the app's
/// hold on its data directory and removes the directory.
#[derive(Debug)]
pub struct Launched<A> {
    // Dropped before `env`, so the directory goes last.
    pub app: A,
    pub env: FixtureEnv,
    pub state: String,
}

/// What the command line asks of fixture mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixtureCommand {
    /// No fixture flag: an ordinary launch.
    None,
    /// `--list-states`: print [`FixtureRegistry::listing`] and quit.
    List,
    /// `--fixture [--state <name>]`: the named state, or the default for `None`.
    Launch(Option<String>),
}

impl FixtureCommand {
    /// Takes `--fixture`, `--state <name>` (or `--state=<name>`) and
    /// `--list-states` out of `args` (without the program name) and returns
    /// the arguments that are the app's own.
    pub fn parse(
        args: impl IntoIterator<Item = String>,
    ) -> Result<(Self, Vec<String>), FixtureError> {
        let (mut fixture, mut list, mut state) = (false, false, None);
        let mut rest = Vec::new();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--fixture" => fixture = true,
                "--list-states" => list = true,
                "--state" => {
                    state = Some(
                        args.next()
                            .filter(|name| !name.starts_with('-'))
                            .ok_or_else(|| {
                                FixtureError::Usage("--state needs the name of a state".to_owned())
                            })?,
                    );
                }
                other => match other.strip_prefix("--state=") {
                    Some(name) => state = Some(name.to_owned()),
                    None => rest.push(arg),
                },
            }
        }
        let command = if list {
            Self::List
        } else if fixture {
            Self::Launch(state)
        } else if state.is_some() {
            return Err(FixtureError::Usage(
                "--state only works together with --fixture".to_owned(),
            ));
        } else {
            Self::None
        };
        Ok((command, rest))
    }
}

/// What tests, captures and unattended tours need to reach in a launched app.
pub trait FixtureApp {
    type Window: crate::ShellWindow;

    /// The open windows and their ids, the main one first.
    fn windows(&self) -> Vec<(String, Self::Window)>;

    fn guide(&self) -> Option<GuideController> {
        None
    }

    /// The main window's action catalogue.
    fn commands(&self) -> Option<Rc<Commands>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Debug, Default)]
    struct App {
        rows: RefCell<Vec<usize>>,
    }

    fn registry() -> FixtureRegistry<App> {
        FixtureRegistry::new()
            .state("fresh", "Nothing yet", |_, _| Ok(()))
            .state("list/dense", "Many rows", |app: &App, env| {
                let mut rng = env.rng();
                app.rows
                    .borrow_mut()
                    .extend((0..20).map(|_| rng.below(100)));
                Ok(())
            })
            .state("broken", "Fails", |_, _| Err("no such row".to_owned()))
    }

    fn parse(args: &[&str]) -> Result<(FixtureCommand, Vec<String>), FixtureError> {
        FixtureCommand::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn a_launch_gets_its_own_empty_directory_and_removes_it() {
        let registry = registry();
        let open = |env: &FixtureEnv| {
            assert_eq!(std::fs::read_dir(env.data_dir()).unwrap().count(), 0);
            std::fs::write(env.data_dir().join("settings.json"), "{}").unwrap();
            Ok(App::default())
        };
        let first = registry.launch("fresh", open).unwrap();
        let second = registry.launch("fresh", open).unwrap();
        assert_ne!(first.env.data_dir(), second.env.data_dir());
        let dir = first.env.data_dir().to_owned();
        drop(first);
        assert!(!dir.exists());
        assert!(second.env.data_dir().exists());
    }

    #[test]
    fn two_launches_of_a_state_see_the_same_data_and_time() {
        let registry = registry();
        let launch = || {
            registry
                .launch("list/dense", |_| Ok(App::default()))
                .unwrap()
        };
        let (a, b) = (launch(), launch());
        assert_eq!(a.app.rows, b.app.rows);
        let rows = a.app.rows.borrow();
        assert!(rows.iter().all(|row| *row < 100) && rows.iter().any(|row| *row != rows[0]));
        assert_eq!(a.env.clock().now(), b.env.clock().now());
        assert_eq!(a.env.now(), SystemTime::UNIX_EPOCH + FIXTURE_TIME);
        assert_eq!(FIXTURE_TIME.as_secs() % 86_400, 9 * 3600 + 41 * 60);
    }

    #[test]
    fn failures_name_the_state() {
        let registry = registry();
        let open = |_: &FixtureEnv| Ok(App::default());
        let unknown = registry.launch("list/desne", open).unwrap_err().to_string();
        assert!(unknown.contains("list/desne") && unknown.contains("list/dense"));
        let broken = registry.launch("broken", open).unwrap_err().to_string();
        assert_eq!(broken, "fixture state 'broken': no such row");
        let closed = registry
            .launch("fresh", |_| Err("no window".to_owned()))
            .unwrap_err();
        assert!(closed.to_string().contains("no window"));
        assert_eq!(registry.resolve(None), Ok("fresh"));
        assert_eq!(
            FixtureRegistry::<App>::new().resolve(None),
            Err(FixtureError::NoStates)
        );
    }

    #[test]
    fn the_command_line_convention() {
        assert_eq!(
            parse(&["--dark"]).unwrap(),
            (FixtureCommand::None, vec!["--dark".to_owned()])
        );
        assert_eq!(
            parse(&["--fixture"]).unwrap().0,
            FixtureCommand::Launch(None)
        );
        for args in [
            &["--fixture", "--state", "list/dense"][..],
            &["--state=list/dense", "--fixture"],
        ] {
            assert_eq!(
                parse(args).unwrap().0,
                FixtureCommand::Launch(Some("list/dense".to_owned()))
            );
        }
        assert_eq!(parse(&["--list-states"]).unwrap().0, FixtureCommand::List);
        assert!(parse(&["--fixture", "--state"]).is_err());
        assert!(parse(&["--state", "--fixture"]).is_err());
        assert!(parse(&["--state", "list/dense"]).is_err());
        assert_eq!(
            registry().listing().lines().nth(1),
            Some("list/dense\tMany rows")
        );
    }

    #[test]
    #[should_panic(expected = "already registered")]
    fn names_that_would_share_a_capture_file_are_refused() {
        let _ = registry().state("list-dense", "", |_, _| Ok(()));
    }
}
