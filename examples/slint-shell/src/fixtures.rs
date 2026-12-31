//! The states the example can be launched into: `--fixture --state <name>`, the
//! tests, `examples/capture.rs` and the guide's tours all use this list. The
//! content is synthetic.

use std::rc::Rc;

use jethac_forge_slint::Commands;
use jethac_forge_slint::fixture::{FixtureApp, FixtureEnv, FixtureRegistry};
use jethac_forge_slint::gpu::GpuContext;
use jethac_forge_slint::guide::GuideController;
use jethac_forge_slint::windows::WindowHost;
use slint::ComponentHandle;

use crate::{App, AppWindow};

/// The application with its main window open.
pub struct Shell {
    pub app: Rc<App>,
    pub host: WindowHost,
}

impl FixtureApp for Shell {
    type Window = AppWindow;

    fn windows(&self) -> Vec<(String, AppWindow)> {
        let windows = self.app.windows.borrow();
        windows
            .iter()
            .map(|open| (open.id.clone(), open.hosted.window.clone_strong()))
            .collect()
    }

    fn guide(&self) -> Option<GuideController> {
        self.app.guide.borrow().clone()
    }

    fn commands(&self) -> Option<Rc<Commands>> {
        let windows = self.app.windows.borrow();
        windows.first().map(|open| open.commands.clone())
    }
}

impl Shell {
    /// Runs a catalogue action, as a person's follow-up to the loaded data.
    fn run(&self, action: &str) -> Result<(), String> {
        let ran = self.commands().is_some_and(|all| all.invoke(action));
        ran.then_some(())
            .ok_or_else(|| format!("action '{action}' did not run"))
    }

    /// Past the welcome dialog and the checklist it opens.
    fn past_welcome(&self) {
        if let Some(guide) = self.guide() {
            guide.handle_event("dismiss-first-run", "");
            guide.handle_event("close-checklist", "");
        }
    }
}

/// Opens the example in a fixture's data directory, at its time of day.
pub fn open(env: &FixtureEnv, gpu: Option<GpuContext>, dark: bool) -> Result<Shell, String> {
    let app = App::with_clock(gpu, env.data_dir().to_path_buf(), dark, env.clock());
    let host = app.open().map_err(|error| error.to_string())?;
    Ok(Shell { app, host })
}

const DENSE_PIECES: usize = 60;

pub fn registry() -> FixtureRegistry<Shell> {
    /// A state that starts from the starter pieces and runs one action.
    fn after(action: &'static str) -> impl Fn(&Shell, &FixtureEnv) -> Result<(), String> {
        move |shell, _| {
            shell.past_welcome();
            shell.run(action)
        }
    }
    FixtureRegistry::new()
        .state(
            "fresh",
            "The first launch, with the welcome dialog",
            |_, _| Ok(()),
        )
        .state(
            "library/populated",
            "The starter pieces, ready to work",
            |shell: &Shell, _| {
                shell.past_welcome();
                Ok(())
            },
        )
        .state(
            "library/empty-not-configured",
            "Objects: the piece library is not connected",
            after("library.disconnect"),
        )
        .state(
            "library/empty-no-data",
            "Objects: a new project without pieces",
            after("file.new"),
        )
        .state(
            "library/empty-filtered",
            "Objects: no piece matches the filter",
            |shell, _| {
                shell.past_welcome();
                for (_, window) in shell.windows() {
                    window.set_object_filter("zzz".into());
                }
                Ok(())
            },
        )
        .state(
            "inspector/empty-view-only",
            "Inspector: opened without edit access",
            after("access.view-only"),
        )
        .state(
            "library/dense",
            "Sixty pieces and long names",
            |shell, env| {
                shell.past_welcome();
                let mut rng = env.rng();
                let parts = ["Front panel", "Back panel", "Sleeve", "Collar", "Pocket"];
                let details = [
                    "left",
                    "right",
                    "lining",
                    "interfacing, cut on the bias with an extra-wide hem",
                ];
                let mut pick = |from: &[&'static str]| *rng.pick(from).unwrap_or(&"");
                let pieces = (1..=DENSE_PIECES)
                    .map(|n| format!("{n:02} {} ({})", pick(&parts), pick(&details)))
                    .collect();
                shell.app.edit_project(|project| project.pieces = pieces);
                for (_, window) in shell.windows() {
                    window.set_project_name(
                        "Autumn collection, second fitting, size run 34 to 52".into(),
                    );
                    window.set_selection("cube".into());
                }
                Ok(())
            },
        )
}
