//! Every registered fixture state launches, looks like itself, and can be
//! captured.

use jethac_forge_slint::ThemeName;
use jethac_forge_slint::fixture::FixtureApp;
use jethac_forge_slint::guide::Rect;
use jethac_forge_slint::testing::{
    CaptureError, CaptureOptions, CaptureSetup, Headless, ViewportMode, ViewportPath, capture,
};
use slint_shell_example::fixtures::{self, Shell};

const SIZE: (f32, f32) = (1280.0, 800.0);

fn launch(state: &str) -> Headless<Shell> {
    Headless::launch(&fixtures::registry(), Some(state), SIZE, |env| {
        fixtures::open(env, None, false)
    })
    .unwrap_or_else(|error| panic!("{error}"))
}

/// Runs `check` for every state, each on its own thread.
fn for_every_state(check: fn(&str)) {
    std::thread::scope(|scope| {
        for state in fixtures::registry().names() {
            let state = state.to_owned();
            scope.spawn(move || check(&state));
        }
    });
}

#[test]
fn every_state_mounts() {
    for_every_state(|state| {
        let app = launch(state);
        assert_eq!(app.app().windows().len(), 1, "{state}");
        for panel in ["Library", "Objects", "Inspector", "Activity"] {
            assert!(app.find("main", panel).is_some(), "{state}: no {panel}");
        }
        assert!(app.find("main", "Opened 09:41 UTC").is_some(), "{state}");
        let guide = app.app().guide().expect("the example has a guide");
        assert_eq!(guide.view().first_run_open, state == "fresh", "{state}");
    });
}

#[test]
fn two_launches_of_a_state_draw_the_same_pixels() {
    for_every_state(|state| {
        // A thread each: mocked time (the beacon's pulse) goes on from one
        // launch to the next on the same thread.
        let draw = || {
            let image = || launch(state).snapshot("main").unwrap().as_bytes().to_vec();
            std::thread::scope(|scope| scope.spawn(image).join().unwrap())
        };
        assert!(draw() == draw(), "{state} differs");
    });
}

fn options(name: &str, viewports: ViewportMode) -> CaptureOptions {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    CaptureOptions {
        states: vec!["library/populated".to_owned()],
        viewports,
        ..CaptureOptions::new(dir)
    }
}

fn open(
    env: &jethac_forge_slint::fixture::FixtureEnv,
    setup: &CaptureSetup,
) -> Result<Shell, String> {
    fixtures::open(env, setup.gpu.clone(), setup.theme == ThemeName::Dark)
}

fn read_png(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    (info.width, info.height, pixels)
}

/// How many colours show in the middle of a viewport, clear of its buttons and
/// help line.
fn colours(path: &std::path::Path, viewport: Rect) -> usize {
    let (width, _, pixels) = read_png(path);
    let mut seen = std::collections::BTreeSet::new();
    for y in (viewport.y + 50.0) as usize..(viewport.bottom() - 40.0) as usize {
        for x in (viewport.x + 10.0) as usize..(viewport.right() - 10.0) as usize {
            let at = (y * width as usize + x) * 4;
            seen.insert(<[u8; 3]>::try_from(&pixels[at..at + 3]).unwrap());
        }
    }
    seen.len()
}

#[test]
fn a_capture_writes_both_themes_at_every_size() {
    let options = options("capture-sizes", ViewportMode::Placeholder);
    let report = capture(fixtures::registry, open, &options).unwrap();
    assert!(matches!(report.viewports, ViewportPath::Placeholder(_)));
    let mut found: Vec<String> = std::fs::read_dir(&options.out_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            "library-populated-dark-840x540.png",
            "library-populated-dark.png",
            "library-populated-light-840x540.png",
            "library-populated-light.png",
        ]
    );
    for file in &report.files {
        let (width, height, _) = read_png(&file.path);
        assert_eq!((width, height), file.size, "{}", file.path.display());
    }

    let doubled = CaptureOptions {
        scale_factor: 2.0,
        themes: vec![ThemeName::Light],
        sizes: vec![(840, 540)],
        ..options
    };
    let report = capture(fixtures::registry, open, &doubled).unwrap();
    let (width, height, _) = read_png(&report.files[0].path);
    assert_eq!((width, height), (1680, 1080));
}

#[test]
fn viewports_are_rendered_or_say_that_they_are_not() {
    let (model, plan) = std::thread::spawn(|| {
        let app = launch("library/populated");
        for viewport in ["2D viewport", "3D viewport"] {
            let label = format!(
                "{viewport} placeholder: {}",
                jethac_forge_slint::testing::NO_GPU
            );
            assert!(app.find("main", &label).is_some(), "no {label:?}");
        }
        let anchors = app.app().guide().unwrap().anchors();
        let rect = |anchor| anchors.get("main", anchor).unwrap().rect();
        (rect("panel-view-3d"), rect("panel-view-2d"))
    })
    .join()
    .unwrap();

    let rendered = options("capture-software", ViewportMode::Software);
    let report = match capture(fixtures::registry, open, &rendered) {
        Err(CaptureError::NoSoftwareAdapter(error)) => {
            // CI sets this where it has installed a software adapter.
            assert!(std::env::var_os("SLINT_WGPU_CPU").is_none(), "{error}");
            return eprintln!("skipping the software renders: {error}");
        }
        report => report.unwrap(),
    };
    assert!(matches!(report.viewports, ViewportPath::Software(_)));
    let blank = options("capture-placeholder", ViewportMode::Placeholder);
    let blank = capture(fixtures::registry, open, &blank).unwrap();
    for (rendered, blank) in report.files.iter().zip(&blank.files) {
        if rendered.size != (SIZE.0 as u32, SIZE.1 as u32) {
            continue;
        }
        for (name, viewport) in [("3D", model), ("2D", plan)] {
            let (drawn, label) = (
                colours(&rendered.path, viewport),
                colours(&blank.path, viewport),
            );
            assert!(drawn > 100, "{name}: only {drawn} colours rendered");
            assert!(label > 1, "{name}: the placeholder is blank");
        }
    }
}
