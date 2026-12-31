//! The jethac-forge-slint example: every shell component, a docking
//! workspace whose panels can be dragged out into new native windows, and
//! both viewports drawn with wgpu 30 on the device the host created and
//! shared with Slint (and with the app: the example uploads its own vertex
//! buffers and the viewports draw them without a CPU copy).
//!
//! `cargo run -p slint-shell-example` opens it. Options:
//! - `--dark`: start in the dark theme.
//! - `--screenshot <file.png>`: render the main window once, save it, quit.
//! - `--monitors`: print the displays `windows::monitors` reports, and where a
//!   panel sent to another monitor would go, then quit.
//! - `--list-states`: print the fixture states, then quit.
//! - `--fixture --state <name>`: open one of them (`src/fixtures.rs`) in a fresh
//!   temporary data directory, at a fixed time. Without `--state`: the first.
//! - `--data-dir <dir>`: keep settings, layouts and guide progress there
//!   (an empty directory is a fresh launch).
//! - `--guide-mode <mode>`: open a guide surface (`spotlight`, `practice`,
//!   `help`, `hub`, `welcome`, `checklist`), for screenshots.
//! - `--bench <frames>`: orbit the 3D viewport for that many frames and print
//!   frame timings (the texture path; see the crate README).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use jethac_forge_slint::fixture::{FixtureCommand, Launched};
use jethac_forge_slint::gpu::{GpuContext, GpuOptions};
use jethac_forge_slint::settings::{DraftValue, load_draft};
use jethac_forge_slint::viewport::controller::ViewportEvent;
use slint::ComponentHandle;
use slint_shell_example::fixtures::{self, Shell};
use slint_shell_example::{App, PANELS, settings_registration};

struct Options {
    dark: bool,
    screenshot: Option<String>,
    guide_mode: Option<String>,
    data_dir: Option<PathBuf>,
    bench: Option<u32>,
    monitors: bool,
}

fn options(args: Vec<String>) -> Options {
    let mut args = args.into_iter();
    let mut options = Options {
        dark: false,
        screenshot: None,
        guide_mode: None,
        data_dir: None,
        bench: None,
        monitors: false,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dark" => options.dark = true,
            "--screenshot" => options.screenshot = args.next(),
            "--data-dir" => options.data_dir = args.next().map(PathBuf::from),
            "--guide-mode" => options.guide_mode = args.next(),
            "--monitors" => options.monitors = true,
            "--bench" => options.bench = args.next().and_then(|frames| frames.parse().ok()),
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    options
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        // The readable message: returning the error from `main` prints its `Debug` form.
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (fixture, args) = FixtureCommand::parse(std::env::args().skip(1))?;
    let states = fixtures::registry();
    if fixture == FixtureCommand::List {
        print!("{}", states.listing());
        return Ok(());
    }
    let options = options(args);
    let state = match &fixture {
        FixtureCommand::Launch(state) => Some(states.resolve(state.as_deref())?),
        _ => None,
    };
    if state.is_some() && options.data_dir.is_some() {
        return Err("--fixture always uses a fresh data directory; drop --data-dir".into());
    }
    // The host owns the device and gives Slint the same one.
    let gpu = GpuContext::new(&GpuOptions::default())?;
    eprintln!("GPU: {}", gpu.describe());
    gpu.select_slint_backend()?;

    // Kept to the end of `main`: dropping it removes the fixture's data directory.
    let mut launched: Option<Launched<Shell>> = None;
    let (app, host) = if let Some(state) = state {
        let running = states.launch(state, |env| fixtures::open(env, Some(gpu), options.dark))?;
        eprintln!("fixture: {state}");
        let Shell { app, host } = &launched.insert(running).app;
        (app.clone(), host.clone())
    } else {
        // `--dark` wins; otherwise start in the theme saved in Settings.
        let data_dir = options
            .data_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("slint-shell-example"));
        let (saved, _) = load_draft(&settings_registration(&data_dir, Rc::new(|_: &str| {})));
        let dark = options.dark
            || matches!(saved.get("theme"), Some(DraftValue::Text(theme)) if theme == "dark");
        let app = App::new(Some(gpu), data_dir, dark);
        let host = app.open()?;
        (app, host)
    };

    if let Some(mode) = options.guide_mode.clone() {
        let app = app.clone();
        slint::Timer::single_shot(Duration::from_millis(600), move || {
            if let Some(guide) = app.guide.borrow().clone() {
                guide.handle_event("dismiss-first-run", "");
                match mode.as_str() {
                    "spotlight" => {
                        guide.handle_event("start-tour", "library-tour");
                    }
                    "practice" => {
                        guide.handle_event("start-practice", "inspector-tour");
                    }
                    "help" => {
                        guide.handle_event("open-help", "view-3d");
                    }
                    "hub" => {
                        guide.handle_event("open-hub", "");
                    }
                    "welcome" => {
                        guide.handle_event("open-first-run", "");
                    }
                    "checklist" => {
                        guide.handle_event("open-checklist", "");
                    }
                    _ => {}
                }
            }
        });
    }
    if let Some(path) = options.screenshot.clone() {
        let app = app.clone();
        slint::Timer::single_shot(Duration::from_millis(1500), move || {
            let window = app.windows.borrow()[0].hosted.clone();
            match window.window.window().take_snapshot() {
                Ok(snapshot) => match write_png(
                    &path,
                    snapshot.width(),
                    snapshot.height(),
                    snapshot.as_bytes(),
                ) {
                    Ok(()) => eprintln!("wrote {path}"),
                    Err(error) => eprintln!("could not write {path}: {error}"),
                },
                Err(error) => eprintln!("snapshot failed: {error}"),
            }
            let _ = slint::quit_event_loop();
        });
    }
    if options.monitors {
        let (app, host) = (app.clone(), host.clone());
        slint::Timer::single_shot(Duration::from_millis(500), move || {
            let window = app.windows.borrow()[0].hosted.clone();
            let monitors = jethac_forge_slint::windows::monitors(window.window.window());
            for monitor in &monitors {
                println!(
                    "monitor {:?} at {},{} size {}x{} scale {} primary {}",
                    monitor.name,
                    monitor.x,
                    monitor.y,
                    monitor.width,
                    monitor.height,
                    monitor.scale_factor,
                    monitor.primary
                );
            }
            let at = jethac_forge_slint::windows::HostedWindow::position(&*window);
            let other = jethac_forge_slint::windows::point_on_other_monitor(&monitors, at, 40.0);
            println!(
                "main window at {},{}; another monitor: {:?}",
                at.0, at.1, other
            );
            let Some(point) = other else {
                let _ = slint::quit_event_loop();
                return;
            };
            // Send the first panel there, as "Map on the other monitor" would.
            let panel = PANELS[0].0;
            match host.detach_to("main", panel, point) {
                Ok(id) => {
                    let (app, monitors, host) = (app.clone(), monitors.clone(), host.clone());
                    slint::Timer::single_shot(Duration::from_millis(800), move || {
                        let opened =
                            app.windows
                                .borrow()
                                .iter()
                                .find(|open| open.id == id)
                                .map(|open| {
                                    jethac_forge_slint::windows::HostedWindow::position(
                                        &*open.hosted,
                                    )
                                });
                        match opened {
                            Some(at) => {
                                let on = monitors
                                    .iter()
                                    .find(|monitor| monitor.contains(at.0, at.1))
                                    .and_then(|monitor| monitor.name.clone());
                                println!(
                                    "detached '{panel}' to window {id} at {},{} on {:?}",
                                    at.0, at.1, on
                                );
                            }
                            None => println!(
                                "detached '{panel}' to window {id}, but it is not among the open windows"
                            ),
                        }
                        // Leave the example's saved layout as it was.
                        if let Err(error) = host.return_to_main(&id) {
                            println!("could not return the panel: {error}");
                        }
                        let _ = slint::quit_event_loop();
                    });
                }
                Err(error) => {
                    println!("detach failed: {error}");
                    let _ = slint::quit_event_loop();
                }
            }
        });
    }
    if let Some(frames) = options.bench {
        bench(app.clone(), frames);
    }
    slint::run_event_loop_until_quit()?;
    drop(launched);
    Ok(())
}

fn write_png(
    path: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(path)?),
        width,
        height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// Orbits the 3D viewport every frame and reports frame-to-frame times (from
/// Slint's rendering notifier) and the viewport's render submission time.
fn bench(app: Rc<App>, frames: u32) {
    let window = app.windows.borrow()[0].hosted.window.as_weak();
    let stamps: Rc<RefCell<Vec<Instant>>> = Rc::default();
    let record = stamps.clone();
    if let Some(window) = window.upgrade() {
        let _ = window.window().set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) {
                record.borrow_mut().push(Instant::now());
            }
        });
    }
    let viewports = app.windows.borrow()[0]
        .viewports
        .clone()
        .expect("the example runs with a GPU");
    let renders: Rc<RefCell<Vec<Duration>>> = Rc::default();
    let tick = Rc::new(Cell::new(0u32));
    let timer = Rc::new(slint::Timer::default());
    let keep = timer.clone();
    let renders_in = renders.clone();
    let started = Rc::new(Cell::new(false));
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(1),
        move || {
            let _ = &keep;
            if !started.get() {
                // Let the first layout and fit happen; an idle window only
                // renders when asked.
                if stamps.borrow().len() < 5 {
                    if let Some(window) = window.upgrade() {
                        window.window().request_redraw();
                    }
                    return;
                }
                started.set(true);
                stamps.borrow_mut().clear();
                viewports.handle(ViewportEvent::pointer("model", 0, 0, 300.0, 200.0, 0));
            }
            let n = tick.get();
            if n >= frames {
                viewports.handle(ViewportEvent::pointer("model", 2, 0, 300.0, 200.0, 0));
                report(&stamps.borrow(), &renders_in.borrow());
                let _ = slint::quit_event_loop();
                return;
            }
            // Only advance when the previous frame was presented.
            if stamps.borrow().len() as u32 >= n {
                tick.set(n + 1);
                viewports.handle(ViewportEvent::pointer(
                    "model",
                    1,
                    0,
                    300.0 + (n % 200) as f64,
                    200.0,
                    0,
                ));
                viewports.flush();
                if let Some(time) = viewports.last_render_time("model") {
                    renders_in.borrow_mut().push(time);
                }
                if let Some(window) = window.upgrade() {
                    window.window().request_redraw();
                }
            }
        },
    );
}

fn report(stamps: &[Instant], renders: &[Duration]) {
    let mut intervals: Vec<f64> = stamps
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
        .collect();
    intervals.sort_by(f64::total_cmp);
    let mut submits: Vec<f64> = renders
        .iter()
        .map(|time| time.as_secs_f64() * 1000.0)
        .collect();
    submits.sort_by(f64::total_cmp);
    let percentile = |values: &[f64], p: f64| {
        values
            .get(((values.len() as f64 - 1.0) * p).round() as usize)
            .copied()
            .unwrap_or(f64::NAN)
    };
    println!(
        "frames {} | frame interval ms: median {:.2}, p95 {:.2}, max {:.2} | viewport render submit ms: median {:.3}, p95 {:.3}",
        intervals.len(),
        percentile(&intervals, 0.5),
        percentile(&intervals, 0.95),
        intervals.last().copied().unwrap_or(f64::NAN),
        percentile(&submits, 0.5),
        percentile(&submits, 0.95),
    );
}
