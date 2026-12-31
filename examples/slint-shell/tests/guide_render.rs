//! Draws the guide in light and dark with Slint's software Skia renderer (no
//! display) and checks what matters in the pixels. The images are kept in
//! `target/tmp/guide-renders` for a person to look at.

mod support;

use jethac_forge_slint::guide::EmptyStateKind;
use jethac_forge_slint::{Rgba8, ShellWindow, ThemeName};
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use slint_shell_example::guide_manifest;
use support::{Running, launch, launch_ready, launch_state};

const SIZE: (f32, f32) = (1280.0, 800.0);

fn draw(running: &Running, name: &str, theme: ThemeName) -> SharedPixelBuffer<Rgba8Pixel> {
    running.settle();
    let image = running
        .window("main")
        .window()
        .take_snapshot()
        .expect("a software render");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("guide-renders");
    std::fs::create_dir_all(&dir).unwrap();
    let suffix = if theme == ThemeName::Dark {
        "dark"
    } else {
        "light"
    };
    let file = std::fs::File::create(dir.join(format!("{name}-{suffix}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(image.as_bytes())
        .unwrap();
    image
}

fn pixel(image: &SharedPixelBuffer<Rgba8Pixel>, x: f32, y: f32) -> [u8; 3] {
    let p = image.as_slice()[y as usize * image.width() as usize + x as usize];
    [p.r, p.g, p.b]
}

fn is(color: Rgba8, pixel: [u8; 3]) -> bool {
    let c = color.to_slint();
    [c.red(), c.green(), c.blue()]
        .iter()
        .zip(pixel)
        .all(|(a, b)| a.abs_diff(b) <= 3)
}

/// Runs `check` once per theme, each on its own thread (one platform each).
fn in_both_themes(check: fn(ThemeName)) {
    for theme in [ThemeName::Light, ThemeName::Dark] {
        std::thread::spawn(move || check(theme)).join().unwrap();
    }
}

#[test]
fn spotlight_dims_all_but_its_target() {
    in_both_themes(|theme| {
        let running = launch_ready(SIZE.0, SIZE.1);
        running.app.set_theme(theme == ThemeName::Dark);
        let before = draw(&running, "plain", theme);
        running.guide_event("start-tour", "library-tour");
        let after = draw(&running, "spotlight", theme);
        let view = running.guide.view().spotlight;

        // The target looks as it did; the far corner of the window is dimmed.
        let (x, y) = (view.target_x + 6.0, view.target_y + view.target_h / 2.0);
        assert_eq!(
            pixel(&before, x, y),
            pixel(&after, x, y),
            "the target is dimmed"
        );
        let corner = (SIZE.0 - 20.0, SIZE.1 / 2.0);
        assert_ne!(
            pixel(&before, corner.0, corner.1),
            pixel(&after, corner.0, corner.1)
        );

        // The card is a solid theme surface with text on it.
        let card = running.rect_in("main", &view.title);
        let surface = theme.palette().surface;
        assert!(is(
            surface,
            pixel(&after, card.x + 6.0, card.y + card.h / 2.0)
        ));
        let inked = (0..card.w as usize)
            .flat_map(|dx| (0..card.h as usize).map(move |dy| (dx, dy)))
            .filter(|(dx, dy)| {
                !is(
                    surface,
                    pixel(&after, card.x + *dx as f32, card.y + *dy as f32),
                )
            })
            .count();
        assert!(inked > 500, "only {inked} pixels drawn on the card");
    });
}

#[test]
fn help_hub_checklist_and_welcome_draw_in_theme_colours() {
    in_both_themes(|theme| {
        let running = launch(SIZE.0, SIZE.1);
        running.app.set_theme(theme == ThemeName::Dark);
        assert_eq!(running.window("main").theme(), theme);
        let surface = theme.palette().surface;
        let share = |image: &SharedPixelBuffer<Rgba8Pixel>,
                     rect: jethac_forge_slint::guide::Rect| {
            let mut hits = 0;
            let mut all = 0;
            for y in (rect.y as usize + 2..rect.bottom() as usize - 2).step_by(3) {
                for x in (rect.x as usize + 2..rect.right() as usize - 2).step_by(3) {
                    all += 1;
                    hits += usize::from(is(surface, pixel(image, x as f32, y as f32)));
                }
            }
            hits as f32 / all as f32
        };
        draw(&running, "welcome", theme);
        assert!(running.shows("Reviewer"));
        running.click("Skip");

        let image = draw(&running, "checklist", theme);
        let rect = running.rect_in("main", "Getting started checklist");
        assert!(
            share(&image, rect) > 0.3,
            "checklist: {}",
            share(&image, rect)
        );
        running.click("Close checklist");

        running.work_in("main", "panel-inspector");
        running.keys(&[], "?");
        let image = draw(&running, "help", theme);
        let rect = running.rect_in("main", "Help: Inspector");
        assert!(share(&image, rect) > 0.3, "help: {}", share(&image, rect));
        running.keys(&[], "?");

        running.guide_event("open-hub", "");
        draw(&running, "hub", theme);
        running.guide_event("close-hub", "");
    });
}

#[test]
fn every_empty_state_draws_its_reason() {
    in_both_themes(|theme| {
        let manifest = guide_manifest();
        for (state, panel, kind) in [
            (
                "library/empty-filtered",
                "objects",
                EmptyStateKind::FilteredEmpty,
            ),
            (
                "inspector/empty-view-only",
                "inspector",
                EmptyStateKind::PermissionLimited,
            ),
            (
                "library/empty-no-data",
                "objects",
                EmptyStateKind::NoDataYet,
            ),
            (
                "library/empty-not-configured",
                "objects",
                EmptyStateKind::NotConfigured,
            ),
        ] {
            let running = launch_state(state, SIZE.0, SIZE.1);
            running.app.set_theme(theme == ThemeName::Dark);
            draw(&running, &state.replace('/', "-"), theme);
            let title = &manifest.empty_state(kind, Some(panel)).title;
            assert!(running.shows(title.resolve("en")), "{state}");
        }
    });
}
