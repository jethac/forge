//! Writes every fixture state of the example to PNG files, in both themes, at
//! 1280x800 and at the shell's smallest size. Needs no display and no GPU:
//!
//! `cargo run -p slint-shell-example --example capture -- --out target/capture`

use jethac_forge_slint::ThemeName;
use jethac_forge_slint::testing::{CaptureOptions, capture};
use slint_shell_example::fixtures;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help") {
        println!("{}", CaptureOptions::USAGE);
        return Ok(());
    }
    let options = CaptureOptions::parse(args)
        .map_err(|error| format!("{error}\n\n{}", CaptureOptions::USAGE))?;
    let report = capture(
        fixtures::registry,
        |env, setup| fixtures::open(env, setup.gpu.clone(), setup.theme == ThemeName::Dark),
        &options,
    )
    .map_err(|error| error.to_string())?;
    for file in &report.files {
        println!("{}", file.path.display());
    }
    println!("viewports: {}", report.viewports);
    println!("wrote {} files", report.files.len());
    Ok(())
}
