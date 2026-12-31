//! Launches the real example without a display and drives it with input events.

#![allow(dead_code)]

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use i_slint_backend_testing::{
    AccessibleRole, ElementHandle, TestingBackend, TestingBackendOptions, mock_elapsed_time,
};
use jethac_forge_slint::guide::{GuideController, Rect};
use jethac_forge_slint::windows::WindowHost;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use slint_shell_example::{App, AppWindow, ShellGuide};

pub struct Running {
    pub app: Rc<App>,
    pub host: WindowHost,
    pub guide: GuideController,
    pub dir: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A fresh launch: an empty data directory and a window of this size.
pub fn launch(width: f32, height: f32) -> Running {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    // Skia in software: real fonts and layout, no display or GPU.
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("skia".into()),
    })))
    .expect("one launch per test thread");
    let dir = std::env::temp_dir().join(format!(
        "slint-shell-example-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let app = App::new(None, dir.clone(), false);
    let host = app.open().expect("the example opens");
    let guide = app.guide.borrow().clone().expect("the example has a guide");
    let running = Running {
        app,
        host,
        guide,
        dir,
    };
    running
        .window("main")
        .window()
        .set_size(LogicalSize::new(width, height));
    running.settle();
    running
}

/// Like [`launch`], past the welcome dialog and the checklist it opens.
pub fn launch_ready(width: f32, height: f32) -> Running {
    let running = launch(width, height);
    running.click("Skip");
    running.click("Close checklist");
    running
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

    /// Lets layout, change handlers and short timers finish in every window.
    pub fn settle(&self) {
        for _ in 0..12 {
            let windows: Vec<AppWindow> = self
                .app
                .windows
                .borrow()
                .iter()
                .map(|open| open.hosted.window.clone_strong())
                .collect();
            for window in windows {
                // Visiting the tree creates conditional elements, as drawing does.
                let _ = ElementHandle::find_by_accessible_label(&window, "\u{0}").count();
            }
            mock_elapsed_time(20);
        }
    }

    pub fn find_in(&self, window: &str, label: &str) -> Option<ElementHandle> {
        let window = self.window(window);
        let mut found: Vec<ElementHandle> =
            ElementHandle::find_by_accessible_label(&window, label).collect();
        // Prefer the control over a text or region with the same name.
        found.sort_by_key(|element| match element.accessible_role() {
            Some(AccessibleRole::Button | AccessibleRole::Tab | AccessibleRole::TextInput) => 0,
            _ => 1,
        });
        found
            .into_iter()
            .find(|e| e.size().width > 0.0 && e.size().height > 0.0)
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

    /// The tour card: controls and regions can carry the same name.
    pub fn card(&self, window: &str, title: &str) -> Rect {
        let window = self.window(window);
        let card = ElementHandle::find_by_accessible_label(&window, title)
            .find(|element| element.accessible_description().as_deref() == Some("dialog"))
            .unwrap_or_else(|| panic!("no card titled {title:?}"));
        let (at, size) = (card.absolute_position(), card.size());
        Rect {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        }
    }

    pub fn click_in(&self, window: &str, label: &str) {
        let element = self
            .find_in(window, label)
            .unwrap_or_else(|| panic!("nothing labelled {label:?} in {window}"));
        element.mock_single_click(PointerEventButton::Left);
        self.settle();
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
        let window = self.window(window);
        let window = window.window();
        for modifier in modifiers {
            window.dispatch_event(WindowEvent::KeyPressed {
                text: (*modifier).into(),
            });
        }
        for key in text.chars() {
            let text = SharedString::from(key);
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(WindowEvent::KeyReleased { text });
        }
        for modifier in modifiers.iter().rev() {
            window.dispatch_event(WindowEvent::KeyReleased {
                text: (*modifier).into(),
            });
        }
        self.settle();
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
