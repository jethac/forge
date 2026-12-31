//! Launches the real example without a display and drives it with input events.

#![allow(dead_code)]

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use jethac_forge_slint::fixture::FixtureApp;
use jethac_forge_slint::guide::{GuideController, Rect};
use jethac_forge_slint::testing::Headless;
use jethac_forge_slint::windows::WindowHost;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use slint_shell_example::fixtures::{self, Shell};
use slint_shell_example::{App, AppWindow, ShellGuide};

pub struct Running {
    pub app: Rc<App>,
    pub host: WindowHost,
    pub guide: GuideController,
    pub dir: PathBuf,
    headless: Headless<Shell>,
}

/// Launches a registered state (`src/fixtures.rs`) in a window of this size.
pub fn launch_state(state: &str, width: f32, height: f32) -> Running {
    // Skia in software: real fonts and layout, no display or GPU.
    let headless = Headless::launch(&fixtures::registry(), Some(state), (width, height), |env| {
        fixtures::open(env, None, false)
    })
    .unwrap_or_else(|error| panic!("{error}"));
    let Shell { app, host } = headless.app();
    let (app, host) = (app.clone(), host.clone());
    Running {
        guide: headless.app().guide().expect("the example has a guide"),
        dir: headless.env().data_dir().to_path_buf(),
        app,
        host,
        headless,
    }
}

/// A fresh launch: an empty data directory and a window of this size.
pub fn launch(width: f32, height: f32) -> Running {
    launch_state("fresh", width, height)
}

/// Past the welcome dialog and the checklist it opens.
pub fn launch_ready(width: f32, height: f32) -> Running {
    launch_state("library/populated", width, height)
}

impl Running {
    pub fn window(&self, id: &str) -> AppWindow {
        self.app
            .windows
            .borrow()
            .iter()
            .find(|open| open.id == id)
            .unwrap_or_else(|| panic!("no window {id}"))
            .hosted
            .window
            .clone_strong()
    }

    pub fn settle(&self) {
        self.headless.settle();
    }

    pub fn find_in(&self, window: &str, label: &str) -> Option<ElementHandle> {
        self.headless.find(window, label)
    }

    pub fn shows(&self, label: &str) -> bool {
        self.find_in("main", label).is_some()
    }

    pub fn rect_in(&self, window: &str, label: &str) -> Rect {
        let element = self
            .find_in(window, label)
            .unwrap_or_else(|| panic!("nothing labelled {label:?} in {window}"));
        let (at, size) = (element.absolute_position(), element.size());
        Rect {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        }
    }

    pub fn click_in(&self, window: &str, label: &str) {
        self.headless
            .click(window, label)
            .unwrap_or_else(|error| panic!("{error}"));
    }

    pub fn click(&self, label: &str) {
        self.click_in("main", label);
    }

    pub fn point_at(&self, window: &str, x: f32, y: f32) {
        self.window(window)
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
        self.settle();
        mock_elapsed_time(400);
        self.settle();
    }

    /// Rests the pointer in the middle of a panel's content.
    pub fn work_in(&self, window: &str, anchor: &str) {
        let rect = self.anchor(window, anchor);
        self.point_at(window, rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    }

    /// Clicks in the middle of a panel's content.
    pub fn press_in(&self, window: &str, anchor: &str) {
        let rect = self.anchor(window, anchor);
        let position = LogicalPosition::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let button = PointerEventButton::Left;
        let target = self.window(window);
        target
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        target
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        self.settle();
    }

    pub fn anchor(&self, window: &str, anchor: &str) -> Rect {
        self.guide
            .anchors()
            .get(window, anchor)
            .unwrap_or_else(|| panic!("no anchor {anchor} in {window}"))
            .rect()
    }

    pub fn keys_in(&self, window: &str, modifiers: &[Key], text: &str) {
        self.headless
            .keys(window, modifiers, text)
            .unwrap_or_else(|error| panic!("{error}"));
    }

    pub fn keys(&self, modifiers: &[Key], text: &str) {
        self.keys_in("main", modifiers, text);
    }

    pub fn escape(&self) {
        self.keys(&[], &String::from(char::from(Key::Escape)));
    }

    /// Raises a guide event the way the window's own components do.
    pub fn guide_event(&self, kind: &str, arg: &str) {
        self.window("main")
            .global::<ShellGuide>()
            .invoke_event(kind.into(), arg.into());
        self.settle();
    }

    pub fn step(&self) -> Option<String> {
        self.guide.active_tour_step().map(|(_, step, _)| step)
    }

    pub fn wait(&self, time: Duration) {
        mock_elapsed_time(time.as_millis() as u64);
        self.settle();
    }
}
