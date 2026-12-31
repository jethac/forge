//! Every fixture state as a PNG file, without a display or a GPU.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use slint::{Rgba8Pixel, SharedPixelBuffer};

use super::Headless;
use crate::ThemeName;
use crate::fixture::{FixtureApp, FixtureEnv, FixtureRegistry};
use crate::gpu::{GpuContext, GpuOptions};
use crate::guide::{MIN_SHELL_HEIGHT, MIN_SHELL_WIDTH};

/// The sizes a capture covers unless told otherwise: a desktop window and the
/// smallest one the shell supports.
pub const DEFAULT_SIZES: [(u32, u32); 2] = [
    (1280, 800),
    (MIN_SHELL_WIDTH as u32, MIN_SHELL_HEIGHT as u32),
];

/// How to fill the viewports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewportMode {
    /// Render them on a software adapter; without one, draw placeholders.
    #[default]
    Auto,
    /// Render them on a software adapter; without one, fail.
    Software,
    /// Draw labelled placeholders.
    Placeholder,
}

/// How the viewports of a capture were filled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewportPath {
    /// Rendered by this software adapter.
    Software(String),
    /// Labelled placeholders, and why.
    Placeholder(String),
}

impl fmt::Display for ViewportPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Software(adapter) => write!(f, "rendered by a software adapter, {adapter}"),
            Self::Placeholder(reason) => write!(f, "labelled placeholders ({reason})"),
        }
    }
}

/// What to capture and where to.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureOptions {
    pub out_dir: PathBuf,
    /// Empty captures every registered state.
    pub states: Vec<String>,
    pub themes: Vec<ThemeName>,
    /// Logical window sizes. The first one's files are `<state>-<theme>.png`,
    /// the others' end in `-<width>x<height>.png`.
    pub sizes: Vec<(u32, u32)>,
    /// Physical pixels per logical pixel, whatever the machine's display has.
    pub scale_factor: f32,
    pub viewports: ViewportMode,
}

impl CaptureOptions {
    pub fn new(out_dir: impl Into<PathBuf>) -> Self {
        Self {
            out_dir: out_dir.into(),
            states: Vec::new(),
            themes: ThemeName::ALL.to_vec(),
            sizes: DEFAULT_SIZES.to_vec(),
            scale_factor: 1.0,
            viewports: ViewportMode::Auto,
        }
    }

    /// The options in words, for a capture command's `--help`.
    pub const USAGE: &str = "\
--out <dir>              where to write the PNG files (required)
--state <name>           a state to capture (repeatable; default: all)
--theme <light|dark>     a theme (repeatable; default: both)
--size <width>x<height>  a window size (repeatable; default: 1280x800, 840x540)
--scale <factor>         physical pixels per logical pixel (default: 1)
--viewports <mode>       auto, software or placeholder (default: auto)";

    /// Reads the flags in [`CaptureOptions::USAGE`] (without the program name).
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::new("");
        let (mut themes, mut sizes) = (Vec::new(), Vec::new());
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let mut value = || args.next().ok_or(format!("{flag} needs a value"));
            match flag.as_str() {
                "--out" => options.out_dir = value()?.into(),
                "--state" => options.states.push(value()?),
                "--theme" => themes.push(match value()?.as_str() {
                    "light" => ThemeName::Light,
                    "dark" => ThemeName::Dark,
                    other => return Err(format!("unknown theme '{other}'")),
                }),
                "--size" => {
                    let size = value()?;
                    let parsed = size
                        .split_once('x')
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                    sizes.push(parsed.ok_or(format!("'{size}' is not <width>x<height>"))?);
                }
                "--scale" => {
                    options.scale_factor = value()?
                        .parse()
                        .map_err(|error| format!("--scale: {error}"))?;
                }
                "--viewports" => {
                    options.viewports = match value()?.as_str() {
                        "auto" => ViewportMode::Auto,
                        "software" => ViewportMode::Software,
                        "placeholder" => ViewportMode::Placeholder,
                        other => return Err(format!("unknown viewport mode '{other}'")),
                    }
                }
                other => return Err(format!("unknown argument '{other}'")),
            }
        }
        if options.out_dir.as_os_str().is_empty() {
            return Err("--out <dir> is required".to_owned());
        }
        if !themes.is_empty() {
            options.themes = themes;
        }
        if !sizes.is_empty() {
            options.sizes = sizes;
        }
        Ok(options)
    }
}

/// What the app must open with for one capture.
#[derive(Clone, Debug)]
pub struct CaptureSetup {
    pub theme: ThemeName,
    /// The device for the app's viewports. `None` draws none; the capture then
    /// writes a placeholder across them.
    pub gpu: Option<GpuContext>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CapturedFile {
    pub path: PathBuf,
    pub state: String,
    pub theme: ThemeName,
    /// In logical pixels.
    pub size: (u32, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureReport {
    pub viewports: ViewportPath,
    pub files: Vec<CapturedFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CaptureError {
    /// The options can't be met.
    Options(String),
    /// [`ViewportMode::Software`] on a machine without a software adapter.
    NoSoftwareAdapter(String),
    /// One capture failed.
    Capture { path: PathBuf, reason: String },
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Options(message) => f.write_str(message),
            Self::NoSoftwareAdapter(reason) => {
                write!(f, "no software adapter for the viewports: {reason}")
            }
            Self::Capture { path, reason } => write!(f, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for CaptureError {}

/// Draws every state in every theme and size of `options` and writes the PNG
/// files. Stops at the first failure.
///
/// Each capture is a launch of its own, on its own thread, so `registry` builds
/// the registry there. `open` starts the app as its `main` does, with the
/// theme and device it is handed.
pub fn capture<A: FixtureApp>(
    registry: impl Fn() -> FixtureRegistry<A> + Sync,
    open: impl Fn(&FixtureEnv, &CaptureSetup) -> Result<A, String> + Sync,
    options: &CaptureOptions,
) -> Result<CaptureReport, CaptureError> {
    let states = {
        let registry = registry();
        for state in &options.states {
            registry
                .resolve(Some(state))
                .map_err(|error| CaptureError::Options(error.to_string()))?;
        }
        if options.states.is_empty() {
            registry.names().map(str::to_owned).collect()
        } else {
            options.states.clone()
        }
    };
    check(options, &states)?;
    std::fs::create_dir_all(&options.out_dir).map_err(|error| CaptureError::Capture {
        path: options.out_dir.clone(),
        reason: error.to_string(),
    })?;

    let (viewports, gpu) = viewport_path(options.viewports)?;
    let placeholder = match &viewports {
        ViewportPath::Software(_) => "the app draws nothing here".to_owned(),
        ViewportPath::Placeholder(reason) => reason.clone(),
    };
    let mut files = Vec::new();
    for state in &states {
        for theme in &options.themes {
            for (index, size) in options.sizes.iter().enumerate() {
                let path =
                    options
                        .out_dir
                        .join(file_name(state, *theme, (index > 0).then_some(*size)));
                let setup = CaptureSetup {
                    theme: *theme,
                    gpu: gpu.clone(),
                };
                let shot = || {
                    let app = Headless::launch_scaled(
                        &registry(),
                        Some(state),
                        (size.0 as f32, size.1 as f32),
                        options.scale_factor,
                        &placeholder,
                        |env| open(env, &setup),
                    )
                    .map_err(|error| error.to_string())?;
                    draw(&app, *size, options.scale_factor, &path)
                };
                std::thread::scope(|scope| scope.spawn(shot).join())
                    .unwrap_or_else(|panic| Err(panic_message(&*panic)))
                    .map_err(|reason| CaptureError::Capture {
                        path: path.clone(),
                        reason,
                    })?;
                files.push(CapturedFile {
                    path,
                    state: state.clone(),
                    theme: *theme,
                    size: *size,
                });
            }
        }
    }
    Ok(CaptureReport { viewports, files })
}

fn check(options: &CaptureOptions, states: &[String]) -> Result<(), CaptureError> {
    let refuse = |message: String| Err(CaptureError::Options(message));
    if states.is_empty() || options.themes.is_empty() || options.sizes.is_empty() {
        return refuse("nothing to capture: no states, themes or sizes".to_owned());
    }
    if let Some((width, height)) = options
        .sizes
        .iter()
        .find(|(width, height)| !(1..=16_384).contains(width) || !(1..=16_384).contains(height))
    {
        return refuse(format!("can't draw a {width}x{height} window"));
    }
    if !(0.25..=8.0).contains(&options.scale_factor) {
        return refuse(format!("can't draw at scale {}", options.scale_factor));
    }
    Ok(())
}

fn viewport_path(mode: ViewportMode) -> Result<(ViewportPath, Option<GpuContext>), CaptureError> {
    if mode == ViewportMode::Placeholder {
        let reason = "captured without a GPU, as asked".to_owned();
        return Ok((ViewportPath::Placeholder(reason), None));
    }
    match GpuContext::software(&GpuOptions::default()) {
        Ok(gpu) => Ok((ViewportPath::Software(gpu.describe()), Some(gpu))),
        Err(error) if mode == ViewportMode::Software => {
            Err(CaptureError::NoSoftwareAdapter(error.to_string()))
        }
        Err(_) => {
            let reason = "captured on a machine without a software adapter".to_owned();
            Ok((ViewportPath::Placeholder(reason), None))
        }
    }
}

fn file_name(state: &str, theme: ThemeName, size: Option<(u32, u32)>) -> String {
    let theme = theme.as_str();
    let size = size.map_or(String::new(), |(width, height)| {
        format!("-{width}x{height}")
    });
    format!("{}-{theme}{size}.png", state.replace('/', "-"))
}

fn draw<A: FixtureApp>(
    app: &Headless<A>,
    size: (u32, u32),
    scale: f32,
    path: &Path,
) -> Result<(), String> {
    // Past the fades and delayed hints of the launch.
    app.wait(Duration::from_secs(1));
    let window = app.app().windows().into_iter().next();
    let (main, _) = window.ok_or("the app has no window")?;
    let image = app.snapshot(&main)?;
    let wanted = [size.0, size.1].map(|side| (side as f32 * scale).round() as u32);
    if [image.width(), image.height()] != wanted {
        return Err(format!(
            "drew {}x{} pixels instead of {}x{}",
            image.width(),
            image.height(),
            wanted[0],
            wanted[1]
        ));
    }
    let pixels = image.as_slice();
    if pixels.iter().all(|pixel| *pixel == pixels[0]) {
        return Err("the window came out blank".to_owned());
    }
    write_png(path, &image).map_err(|error| error.to_string())
}

fn write_png(path: &Path, image: &SharedPixelBuffer<Rgba8Pixel>) -> Result<(), png::EncodingError> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(image.as_bytes())?;
    writer.finish()
}

fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied());
    format!("panicked: {}", message.unwrap_or("no message"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<CaptureOptions, String> {
        CaptureOptions::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn flags_and_defaults() {
        let all = parse(&["--out", "shots"]).unwrap();
        assert_eq!(all, CaptureOptions::new("shots"));
        assert_eq!(all.sizes, [(1280, 800), (840, 540)]);
        assert_eq!(all.scale_factor, 1.0);
        let some = parse(&[
            "--out",
            "shots",
            "--state",
            "a",
            "--state",
            "b",
            "--theme",
            "dark",
            "--size",
            "640x480",
            "--scale",
            "2",
            "--viewports",
            "placeholder",
        ])
        .unwrap();
        assert_eq!(some.states, ["a", "b"]);
        assert_eq!(some.themes, [ThemeName::Dark]);
        assert_eq!(some.sizes, [(640, 480)]);
        assert_eq!(some.scale_factor, 2.0);
        assert_eq!(some.viewports, ViewportMode::Placeholder);
        for bad in [
            &[][..],
            &["--out"],
            &["--out", "x", "--size", "640"],
            &["--out", "x", "--theme", "blue"],
            &["--out", "x", "--fast"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn files_are_named_after_the_state_theme_and_further_sizes() {
        assert_eq!(
            file_name("library/dense", ThemeName::Light, None),
            "library-dense-light.png"
        );
        assert_eq!(
            file_name("fresh", ThemeName::Dark, Some((840, 540))),
            "fresh-dark-840x540.png"
        );
    }
}
