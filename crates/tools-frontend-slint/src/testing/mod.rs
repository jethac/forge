//! Running an application without a display (feature `testing`).
//!
//! [`Headless`] launches a state of a [`FixtureRegistry`] in Slint's testing
//! backend, which draws in software with real fonts and layout, and drives it
//! with input events. [`run_tour`] runs a guide tour in it unattended, and
//! [`capture`] writes every state to PNG files.
//!
//! Slint allows one platform per thread. Everything here can launch several
//! apps one after another on the same thread; to run them side by side, or to
//! start each with its mocked time at zero, give each its own thread.

mod capture;

use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::{
    AccessibleRole, ElementHandle, TestingBackend, TestingBackendOptions, mock_elapsed_time,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Rgba8Pixel, SharedPixelBuffer, SharedString,
};

use crate::ShellWindow;
use crate::commands::Commands;
use crate::fixture::{FixtureApp, FixtureEnv, FixtureError, FixtureRegistry, Launched};
use crate::guide::{
    GuideController, GuideManifest, LiveTourReport, Rect, TourCardButton, TourDriver,
    TourInputKind, TourInputSpec, run_tour_live,
};
use crate::shortcuts::KeyChord;
use crate::viewport::controller::{FrameTransfer, set_default_frame_transfer};

pub use capture::{
    CaptureError, CaptureOptions, CaptureReport, CaptureSetup, CapturedFile, DEFAULT_SIZES,
    ViewportMode, ViewportPath, capture,
};

/// What a viewport without a GPU says in place of a picture.
pub const NO_GPU: &str = "drawn without a GPU, so there is no picture here";

/// Makes the testing backend this thread's Slint platform: windows without a
/// display, drawn by Skia in software, with a clock that only moves when told.
/// Viewports hand their pixels over instead of a texture. Calling it again on
/// the same thread does nothing.
pub fn install_backend() -> Result<(), String> {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
    }
    if INSTALLED.get() {
        return Ok(());
    }
    slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
        mock_time: true,
        threading: false,
        renderer_name: Some("skia".into()),
    })))
    .map_err(|error| format!("this thread already has a Slint platform: {error}"))?;
    set_default_frame_transfer(FrameTransfer::Pixels);
    INSTALLED.set(true);
    Ok(())
}

/// An application running without a display. Dropping it closes the app and
/// removes its data directory.
#[derive(Debug)]
pub struct Headless<A: FixtureApp> {
    launched: Launched<A>,
    placeholder: String,
}

impl<A: FixtureApp> Headless<A> {
    /// Launches the state `name` (`None`: the registry's first) with a main
    /// window of `size` logical pixels at scale factor 1.
    ///
    /// `open` starts the app as its `main` does, keeping its files in
    /// [`FixtureEnv::data_dir`].
    pub fn launch(
        registry: &FixtureRegistry<A>,
        name: Option<&str>,
        size: (f32, f32),
        open: impl FnOnce(&FixtureEnv) -> Result<A, String>,
    ) -> Result<Self, FixtureError> {
        Self::launch_scaled(registry, name, size, 1.0, NO_GPU, open)
    }

    fn launch_scaled(
        registry: &FixtureRegistry<A>,
        name: Option<&str>,
        (width, height): (f32, f32),
        scale: f32,
        placeholder: &str,
        open: impl FnOnce(&FixtureEnv) -> Result<A, String>,
    ) -> Result<Self, FixtureError> {
        let name = registry.resolve(name)?;
        let failed = |reason| FixtureError::Launch {
            state: name.to_owned(),
            reason,
        };
        install_backend().map_err(failed)?;
        let app = Self {
            launched: registry.launch(name, open)?,
            placeholder: placeholder.to_owned(),
        };
        let window = app
            .main_window()
            .ok_or_else(|| failed("the app opened no window".to_owned()))?;
        // The backend takes sizes at scale 1: set the physical size, then what
        // it means in logical pixels.
        let window = window.window();
        window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: scale,
        });
        window.set_size(slint::PhysicalSize::new(
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        ));
        window.dispatch_event(WindowEvent::Resized {
            size: LogicalSize::new(width, height),
        });
        app.settle();
        Ok(app)
    }

    /// What `open` returned.
    pub fn app(&self) -> &A {
        &self.launched.app
    }

    pub fn env(&self) -> &FixtureEnv {
        &self.launched.env
    }

    /// The state it was launched in.
    pub fn state(&self) -> &str {
        &self.launched.state
    }

    pub fn window(&self, id: &str) -> Option<A::Window> {
        self.app()
            .windows()
            .into_iter()
            .find_map(|(window_id, window)| (window_id == id).then_some(window))
    }

    pub fn main_window(&self) -> Option<A::Window> {
        self.app()
            .windows()
            .into_iter()
            .next()
            .map(|(_, window)| window)
    }

    /// Lets `time` pass for timers and animations.
    pub fn wait(&self, time: std::time::Duration) {
        mock_elapsed_time(time.as_millis() as u64);
        self.settle();
    }

    /// Lets layout, change handlers and short timers finish in every window
    /// (240 ms pass).
    pub fn settle(&self) {
        for _ in 0..12 {
            for (_, window) in self.app().windows() {
                window.set_viewport_placeholder(&self.placeholder);
                // Visiting the tree creates conditional elements, as drawing does.
                let _ = ElementHandle::find_by_accessible_label(&window, "\u{0}").count();
            }
            mock_elapsed_time(20);
        }
    }

    /// The control labelled `label` in a window, or else the text or region.
    pub fn find(&self, window: &str, label: &str) -> Option<ElementHandle> {
        let window = self.window(window)?;
        let mut found: Vec<ElementHandle> =
            ElementHandle::find_by_accessible_label(&window, label).collect();
        found.sort_by_key(|element| match element.accessible_role() {
            Some(
                AccessibleRole::Button
                | AccessibleRole::Checkbox
                | AccessibleRole::Combobox
                | AccessibleRole::Switch
                | AccessibleRole::Tab
                | AccessibleRole::TextInput,
            ) => 0,
            _ => 1,
        });
        found
            .into_iter()
            .find(|element| element.size().width > 0.0 && element.size().height > 0.0)
    }

    fn need(&self, window: &str, label: &str) -> Result<ElementHandle, String> {
        self.find(window, label)
            .ok_or_else(|| format!("nothing labelled '{label}' shows in window '{window}'"))
    }

    /// Clicks the control labelled `label` with the pointer, in the middle of
    /// the part of it that shows. It is an error when none of it does.
    pub fn click(&self, window: &str, label: &str) -> Result<(), String> {
        let element = self.need(window, label)?;
        if element.accessible_enabled() == Some(false) {
            return Err(format!("'{label}' is disabled"));
        }
        let (size, (at, shown)) = (element.size(), element.visible_bounds());
        if shown.width <= 0.0 || shown.height <= 0.0 {
            return Err(format!("'{label}' is scrolled or clipped out of view"));
        }
        let button = PointerEventButton::Left;
        if shown.width + 0.5 >= size.width && shown.height + 0.5 >= size.height {
            element.mock_single_click(button);
        } else if let Some(window) = self.window(window) {
            let window = window.window();
            let position =
                LogicalPosition::new(at.x + shown.width / 2.0, at.y + shown.height / 2.0);
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            mock_elapsed_time(50);
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
        }
        self.settle();
        Ok(())
    }

    /// Clicks the field labelled `label`, and types `text` over what it holds.
    pub fn type_text(&self, window: &str, label: &str, text: &str) -> Result<(), String> {
        self.click(window, label)?;
        self.keys(window, &[Key::Control], "a")?;
        if text.is_empty() {
            return self.keys(window, &[], &String::from(char::from(Key::Delete)));
        }
        self.keys(window, &[], text)
    }

    /// Opens the select labelled `label` and clicks its option `option`.
    pub fn select(&self, window: &str, label: &str, option: &str) -> Result<(), String> {
        self.click(window, label)?;
        self.click(window, option)
    }

    /// Presses a shortcut as menus write it: `"Ctrl K"`, `"Escape"`, `"?"`.
    pub fn press(&self, window: &str, shortcut: &str) -> Result<(), String> {
        let chord = KeyChord::parse(shortcut)
            .ok_or_else(|| format!("'{shortcut}' is not a key or shortcut"))?;
        let modifiers: Vec<Key> = [
            (chord.control, Key::Control),
            (chord.alt, Key::Alt),
            (chord.shift, Key::Shift),
            (chord.meta, Key::Meta),
        ]
        .into_iter()
        .filter_map(|(held, key)| held.then_some(key))
        .collect();
        self.keys(window, &modifiers, &chord.key)
    }

    /// Types `text` a key at a time while `modifiers` are held.
    pub fn keys(&self, window: &str, modifiers: &[Key], text: &str) -> Result<(), String> {
        let window = self
            .window(window)
            .ok_or_else(|| format!("there is no window '{window}'"))?;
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
        Ok(())
    }

    /// Draws a window as it is now.
    pub fn snapshot(&self, window: &str) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
        self.settle();
        self.window(window)
            .ok_or_else(|| format!("there is no window '{window}'"))?
            .window()
            .take_snapshot()
            .map_err(|error| error.to_string())
    }

    /// The window a tour is in now, or else the main one.
    fn tour_window(&self) -> String {
        let shown = self.app().guide().map(|guide| guide.view().spotlight);
        shown
            .filter(|spotlight| spotlight.active && self.window(&spotlight.window_id).is_some())
            .map(|spotlight| spotlight.window_id)
            .or_else(|| self.app().windows().into_iter().next().map(|(id, _)| id))
            .unwrap_or_default()
    }

    /// The tour card's element: controls and regions can carry the same name.
    fn card(&self) -> Option<Rect> {
        let title = self.app().guide()?.view().spotlight.title;
        let window = self.window(&self.tour_window())?;
        let card = ElementHandle::find_by_accessible_label(&window, &title)
            .find(|element| element.accessible_description().as_deref() == Some("dialog"))?;
        let (at, size) = (card.absolute_position(), card.size());
        Some(Rect {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        })
    }
}

impl<A: FixtureApp> TourDriver for Headless<A> {
    fn guide(&self) -> GuideController {
        // `run_tour` checked that there is one.
        self.app().guide().expect("the app has a guide")
    }

    fn commands(&self) -> Rc<Commands> {
        self.app().commands().unwrap_or_default()
    }

    fn settle(&mut self) {
        Headless::settle(self);
    }

    fn apply_input(&mut self, input: &TourInputSpec) -> Result<(), String> {
        let window = self.tour_window();
        let target = input.target.as_deref().unwrap_or_default();
        let value = input.value.as_deref().unwrap_or_default();
        match input.kind {
            TourInputKind::Click => self.click(&window, target),
            TourInputKind::Type => self.type_text(&window, target, value),
            TourInputKind::Select => self.select(&window, target, value),
            TourInputKind::Press => self.press(&window, value),
        }
    }

    fn press_card(&mut self, button: TourCardButton) -> Result<(), String> {
        let spotlight = self.guide().view().spotlight;
        let label = match button {
            TourCardButton::Confirm => "Checked & continue",
            TourCardButton::Next if spotlight.step_index + 1 >= spotlight.step_count => "Done",
            TourCardButton::Next => "Next",
        };
        self.click(&self.tour_window(), label)
    }

    fn card_rect(&self) -> Option<Rect> {
        self.card()
    }

    fn window_size(&self) -> Option<(f32, f32)> {
        let window = self.window(&self.tour_window())?;
        let window = window.window();
        let size = window.size().to_logical(window.scale_factor());
        Some((size.width, size.height))
    }
}

/// Runs a tour unattended with real input, in its `start_state` (or the
/// registry's first state) and a window of `size`. See
/// [`run_tour_live`](crate::guide::run_tour_live).
pub fn run_tour<A: FixtureApp>(
    registry: &FixtureRegistry<A>,
    manifest: &GuideManifest,
    tour_id: &str,
    size: (f32, f32),
    open: impl FnOnce(&FixtureEnv) -> Result<A, String>,
) -> LiveTourReport {
    run_tour_live(manifest, tour_id, |state| {
        let app = Headless::launch(registry, state, size, open).map_err(|e| e.to_string())?;
        if app.app().guide().is_none() {
            return Err("the app has no guide".to_owned());
        }
        Ok(app)
    })
}
