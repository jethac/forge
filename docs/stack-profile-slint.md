# Stack profile: Forge (Rust + Slint fork + `jethac-forge-slint`)

A filled-in stack profile for desktop apps built on the Forge Slint shell and component library,
including its in-app Guide Kit. Written for people and coding agents starting an app on Forge: copy it into the
app's own docs and correct it once the app's fixture and capture commands exist. The React side
has its own profile, [stack-profile-react.md](stack-profile-react.md).

Derived from `github.com/jethac/forge` at commit `5b685c38ce1d761b8d6339ce84906b6e3d58c927`
(2026-12-31). Every name, path, flag and pin below was copied from that commit. Re-check against
the repo when Forge changes: the pins, the root export list and the manifest schema move together.
Items marked **unverified** could not be confirmed from the repo. Paths are relative to the repo
root; "the crate" is `crates/tools-frontend-slint` (package `jethac-forge-slint`).

## Stack

| Item | Value |
|---|---|
| Language | Rust, edition 2024. `rust-version`: crate `1.96`, the examples `1.95` (root non-Slint workspace `1.85`). CI builds the Slint workspace with `stable` |
| UI framework | Slint 1.20 fork: `https://github.com/jethac/slint.git`, rev `c71810beba575bad15db040268a73f45c2323c57` |
| Slint features | `default-features = false`; `std`, `compat-1-2`, `backend-winit`, `renderer-skia`, `accessibility`, `unstable-wgpu-30`, `unstable-winit-031` |
| Component library | `jethac-forge-slint` 0.1.0, `crates/tools-frontend-slint`, taken by git rev. Slint library alias `@forge` (`SLINT_LIBRARY_NAME = "forge"`), entry `ui/index.slint` |
| Build link | `links = "jethac_forge_slint"`; dependents' `build.rs` read `DEP_JETHAC_FORGE_SLINT_UI` |
| GPU | `wgpu = "30"` (`default-features = false`, `features = ["wgsl"]`), the same wgpu Slint links. Also `glam = "0.32"` |
| Slint style | `fluent` (`with_style("fluent".into())` in the crate's and the example's `build.rs`) |
| Targets | Desktop only (no browser or wasm). CI runs Linux (ubuntu-24.04); the IME/NVDA harness is Windows only |
| Licence | Forge is MIT; Slint stays under its own terms (GPLv3 / Royalty-free). Keep the `AboutSlint` credit reachable (`AboutDialog` shows it) |

Reference app: `examples/slint-shell` (every component, docking, multi-window, Guide Kit, tests).
Others: `examples/slint-text-tools` (editor + 50,000-row grid), `examples/slint-thread-map`,
`examples/slint-design-gallery` (visual showcase of all components).

## Starting a new app

Give the app **its own Cargo workspace** (`resolver = "3"`), not one shared with Tauri (Traps 1).

`Cargo.toml` (root README quickstart; dev-dependency from `examples/slint-shell/Cargo.toml`):

```toml
[dependencies]
jethac-forge-slint = { git = "https://github.com/jethac/forge", rev = "<commit>" }
slint = { git = "https://github.com/jethac/slint.git", rev = "c71810beba575bad15db040268a73f45c2323c57", default-features = false, features = ["std", "compat-1-2", "backend-winit", "renderer-skia", "accessibility", "unstable-wgpu-30", "unstable-winit-031"] }
png = "0.18"   # only for writing screenshots

[build-dependencies]
slint-build = { git = "https://github.com/jethac/slint.git", rev = "c71810beba575bad15db040268a73f45c2323c57" }

[dev-dependencies]
# Launches the real windows without a display, and renders them in software.
i-slint-backend-testing = { git = "https://github.com/jethac/slint.git", rev = "c71810beba575bad15db040268a73f45c2323c57", features = ["internal", "renderer-skia"] }
```

`build.rs` (`examples/slint-shell/build.rs`):

```rust
fn main() {
    let ui = std::path::PathBuf::from(
        std::env::var_os("DEP_JETHAC_FORGE_SLINT_UI").expect("jethac-forge-slint exports its Slint library"),
    );
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(std::collections::HashMap::from([("forge".to_string(), ui)]))
        .with_style("fluent".into())
        .with_debug_info(true); // the tests find controls by their accessible names
    slint_build::compile_with_config("ui/app.slint", config).expect("compile the UI");
}
```

`ui/app.slint`: import what you use, and export **exactly this list** from the root file (the
globals and structs Rust drives; list from `examples/slint-shell/ui/app.slint`). Not `export *`.

```slint
import { WorkspaceShell, Panel, Label, GuideAnchor } from "@forge";
export { EditorMark, MarkStyle, Theme, ShellRuntime, ShellCommands, ShellToasts, ShellSettings, ShellAction, MenuItemKind, MenuEntry, MenuNode, MenuDefinition, ToastEntry, ToastKind, SettingFieldView, SettingKind, SettingsSection, SelectOption, ShellDock, DockPanelView, DockTab, DockSeparatorView, ShellViewports, ViewportFrame, GuideEmptyKind, GuideEmptyStateView, GuideStepKind, GuideCardSide, GuideShortcut, GuideRoleOption, GuideChecklistItem, GuideTourSummary, GuideTopicItem, GuideHelpTask, GuideBeaconView, GuideSpotlightView, ShellGuide } from "@forge";

export component AppWindow inherits WorkspaceShell {
    title-text: "My tool";
    status: ["Ready"];
    Panel { panel-title: "Objects"; GuideAnchor { anchor-id: "btn-add"; label: "Add piece"; Label { text: "Hello"; } } }
}
```

Extra root exports when used: `SegmentStatus` (text-tools example); for `ThreadMap`: `MapRuntime,
MapThread, MapSpan, MapBeat, MapSharedScene, MapStroke, MapPlace, MapLayout, MapMove, MapGridCell,
MapSpanStyle, MapBeatKind` (+ `MapTone` in the example), with `thread_map!(AppWindow)` and
`window.install_thread_map()`.

Rust wiring, single window (calls from the crate README and `examples/slint-shell/src/lib.rs`
`factory`). Put the app in `src/lib.rs` so `tests/` can launch it, as the example does.

```rust
use std::{rc::Rc, sync::Arc};
use jethac_forge_slint::{Action, Commands, Menu, MenuItem, ShellWindow, ThemeName};
use jethac_forge_slint::guide::GuideManifest;
use jethac_forge_slint::preferences::JsonFilePreferenceStore;
use slint::ComponentHandle;

slint::include_modules!();
jethac_forge_slint::shell_window!(AppWindow);
jethac_forge_slint::guide_window!(AppWindow);

let window = AppWindow::new()?;
window.install_runtime();
window.set_theme(ThemeName::Dark);
let commands = Rc::new(
    Commands::new(
        vec![Action::new("file.new", "New project").shortcut("Ctrl N").on_invoke(|| {})],
        vec![Menu::new("file", "File", vec![MenuItem::of("file.new")])],
    )
    .with_settings_action("Settings…", Some("Ctrl ,")),
);
window.set_commands(commands.clone());
let toasts = jethac_forge_slint::install_toasts(&window);          // toasts.success("Saved")
let store = Arc::new(JsonFilePreferenceStore::new(data_dir.clone()));
let manifest = GuideManifest::from_json_str(include_str!("../guide-manifest.json")).expect("valid manifest");
let guide = jethac_forge_slint::install_guide(&window, "main", manifest, Some(store));
window.run()?;
```

Optional installs: `install_settings(&window, registration, SettingsDraft::new())`;
`install_dock(&window, panels, layout, Some(registration), hooks)` then `guide.attach_dock("main", &dock)`;
viewports need `GpuContext::new(&GpuOptions::default())?` and `gpu.select_slint_backend()?`
**before any window exists**, then `install_viewports(&window, gpu.clone())`. Multi-window:
`windows::WindowHost` + `WindowFactory` + `ShellHostedWindow`, `attach_guide_window(&w, id, &guide)`.

## 1. Components

All from `import { ... } from "@forge";`. Custom widgets are anything not listed here.

| Group | Component | Purpose |
|---|---|---|
| Shell | `WorkspaceShell` | The `Window` to inherit: header, body (`@children`), status bar, palette, settings, toasts, context menu and every guide surface. Props `title-text`, `subtitle-text`, `nav-items`, `active-nav`, `context-badge`, `header-tools`, `status` |
| | `ShellHeader`, `StatusBar` | Header and footer, usable alone |
| | `MenuBar`, `ContextMenu` | Menus from `ShellCommands.menus` (submenus nest one level); `ContextMenu.show(x, y)` |
| | `CommandPalette`, `SearchInput` | Palette on Ctrl+K or `ShellCommands.palette-open`; its search field |
| | `SettingsScreen` | Settings from `install_settings`; values persist in a `PreferenceStore` |
| | `ActionButton` | Toolbar button for an `action-id`; disabled reason in tooltip and `accessible-description` |
| Navigation | `NavBar`, `NavTab` | Top-level view switcher (tab-list semantics, arrow keys) |
| | `SegmentedControl`, `PositionScrubber` | Sunken segmented switcher (`Map / Grid`); timeline scrubber with slider semantics |
| Layout | `DockWorkspace`, `DockSlot` | Docking: drag-to-dock, floating, saved layouts, tap-Space maximise, hold-Space hotbox, drag-out to native windows. One `DockSlot { panel-id: "..." }` per panel |
| | `Panel`, `PanelHeader`, `PaneHeader`, `SectionHeader` | Titled panel and headers (30px pane header, uppercase section heading with count) |
| | `HorizontalSplitPane`, `VerticalSplitPane`, `SplitHandle` | Two-pane splits with a draggable, keyboard-accessible splitter |
| | `ScrollArea`, `FitScrollArea` | Vertical scrolling; the second grows with content up to a cap |
| | `Card`, `CollapsibleSection`, `Toolbar` | Raised surface (selection ring, `left-bar`); disclosure section; 4px-gap button row |
| Lists and grids | `KeyList` | Keyboard-driven list with dots, badges, row tones and a built-in empty state. **Virtualisation unverified** |
| | std-widgets `ListView` | The only virtualised list: a `for` directly inside it plus a lazy `slint::Model` (50,000 rows in `examples/slint-text-tools`) |
| | `ThreadMap`, `ThreadGrid` | Threads as lines across columns with beats; the same records as a table |
| | `DiffBlock`, `InlineDiff` | Before/after block diff; word-level inline diff |
| Inputs | `Button`, `ButtonGroup`, `IconButton`, `ToolbarButton` | Buttons. `ButtonVariant`: primary, secondary, outline, ghost, danger, success; `ControlSize`: xs, sm, md, lg, xl |
| | `TextField`, `TextArea`, `Select`, `Checkbox`, `Switch`, `PathField` | Labelled fields. `TextArea` clips and does not scroll; `Select` has `searchable`; `PathField` has a native Browse button |
| | `ProseEditor` | Scrolling multi-line editor: wrap, undo/redo, find and replace (Ctrl+F / Ctrl+H), context menu, IME state, `decorations`, atomic marks, spell checking |
| | `MarkedText`, `TagChip`, `StatusBadge`, `Chip` | Read-only marked text, inline tag chip, status dot, filter/tag chip |
| Overlays | `Modal`, `ConfirmModal`, `AboutDialog`, `ModalMessage` | Dialogs; footer buttons are data (`DialogAction`). `ModalSize` sm..full, `ModalPlacement` center/right |
| | `ToastLayer` | Toasts via `install_toasts` (`ToastKind`: info, success, warning, error; optional action) |
| | `Popover`, `InlineOffer` | Anchored floating card clamped inside the window; accent-bordered offer |
| Status and callouts | `Badge`, `StatusPill`, `Banner`, `CalloutCard` | Semantic badge; tinted callout with title, body, actions (`BadgeTone`, `BannerTone`) |
| | `EmptyState`, `HonestEmptyState` | Plain empty state; the guide's four honest kinds with text and button from the manifest |
| | `Spinner`, `Announcement`, `FocusRing`, `ButtonFocus` | Spinner; screen-reader live region; focus-visible ring and scope |
| Canvases | `Viewport2D`, `Viewport3D` | wgpu viewports (pan/zoom/pick; orbit/pick/gizmo) rendered to a texture, registered with `add_2d` / `add_3d` |
| Text and icons | `Label`, `Paragraph`, `Icon`, `Icons` | One-line text (can elide); wrapping text; lucide icons |
| Guide | `GuideAnchor`, `HonestEmptyState`, `RoleFocusPicker` | Placed by the app (section 7) |
| | `GuideSpotlightOverlay`, `GuideBeaconsLayer`, `GuidePracticeBanner`, `GuideChecklistCard`, `GuideHelpDrawer`, `GuideHubPanel`, `FirstRunDialog` | Guide surfaces; `WorkspaceShell` already mounts all of them |

Rust-side helpers: `Commands`/`Action`/`Menu`/`MenuItem`, `toasts`, `settings`, `preferences`
(`JsonFilePreferenceStore`, `MemoryPreferenceStore`), `docking`, `windows`, `gpu`, `viewport`,
`find`, `marks`, `spell`, `shortcuts`, `threadmap`, `guide`, `sync_model`.

## 2. Tokens

- Global `Theme` (`ui/theme/theme.slint`): `Theme.color.<name>`, `Theme.space-1..6` (4, 8, 12, 16,
  20, 24 px), `Theme.radius` / `radius-sm` (4px), `radius-md` (6px), `radius-lg` (8px),
  `Theme.header-height` (38px), `Theme.font-sans` ("Inter"), `Theme.font-mono`, `Theme.font-size`
  (12px), `Theme.line-height` (1.35), `Theme.backdrop`, `Theme.hover-transition` (120ms).
- `Palette` fields: `canvas, surface, surface-raised, surface-hover, surface-sunken, text,
  text-muted, border, border-strong, border-subtle, accent, on-accent, accent-subtle, danger,
  success, warning, shadow, danger-subtle, warning-subtle, success-subtle, info-subtle, purple,
  purple-subtle, thread-1..thread-8`. Rust: `ThemeName::Light.palette().surface` (`Rgba8`).
- Light/dark: `window.set_theme(ThemeName::Dark)` (sets `Theme.dark`, per window);
  `ThemeName::toggled()`. Settings can bind a field through `settings::AppearanceBinding`.
- Motion: gate animation on `!Theme.reduced-motion`.
- Font: Inter 4.1 static instances at weights 400, 500, 600, 650, 700 only.
- **What can't be themed:** the palette is generated into the library from
  `packages/ui/src/tokens.ts` (`UPDATE_TOKENS=1 cargo test --test tokens`, inside the Forge repo)
  and `Theme.color` is an `out` property. An app-specific palette is **not provided**; it means a
  Forge change or a fork. The repo's own rule is no colour literals in `.slint`, only `Theme.*`.
  Whether an app may add its own colour global beside `Theme`: **unverified**.

## 3. Fixture mode

**Not provided - app builds it.** The library has no `--fixture` flag or state registry. Closest:

- `examples/slint-shell/src/main.rs`: hand-rolled flags `--dark`, `--data-dir <dir>` (an empty
  directory is a fresh launch: settings, layouts and guide progress live there), `--guide-mode
  <spotlight|practice|help|hub|welcome|checklist>`, `--screenshot <file.png>`.
- `examples/slint-shell/src/lib.rs`: `App::new(gpu: Option<GpuContext>, data_dir, dark)` holds a
  synthetic `Project`; states are reached by running catalogue actions (`library.disconnect`,
  `file.new`, `access.view-only`) or setting window properties, as `tests/guide_render.rs` does
  for the four empty states.

Build `--fixture --state <name>` on that shape: parse it in `main.rs`, load the synthetic cast
into the app struct, use a fresh temp `--data-dir`, apply the named state.

## 4. Capture

**No one-command capture of all states is provided - app builds it.** The pieces that exist:

| Piece | Where | Notes |
|---|---|---|
| `window.window().take_snapshot()` then `png` encode | `examples/slint-shell/src/main.rs` (`--screenshot`, fired from a 1500 ms `slint::Timer`) | Real window: `GpuContext::new` picks a hardware adapter, so it needs a GPU and a display |
| The same call under the testing backend with `renderer_name: Some("skia")` | `examples/slint-shell/tests/guide_render.rs` + `tests/support/mod.rs` | No display or GPU. Launch with `App::new(None, ..)`: viewports are not drawn |
| Size and themes | `launch(width, height)` sets a `LogicalSize`; the renders use 1280x800, light and dark | Smallest supported shell window: `MIN_SHELL_WIDTH` x `MIN_SHELL_HEIGHT` = 840x540. Scale factor under the testing backend: **unverified** (the parity harness forces `SLINT_SCALE_FACTOR=1`) |
| Output | `env!("CARGO_TARGET_TMPDIR")/guide-renders/<name>-<light|dark>.png` | i.e. `target/tmp/guide-renders` of the Slint workspace |

Commands that exist in the repo:

```sh
cargo run --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example -- --dark --screenshot out.png
cargo test --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example --test guide_render
```

For an app: write a `tests/capture.rs` copied from `guide_render.rs` that loops over the fixture
states and themes, so `cargo test --test capture` is the capture command.

## 5. Driving and testing

Driver: Slint's testing backend (`i-slint-backend-testing`, features `internal`, `renderer-skia`),
finding controls by accessible label. Copy `examples/slint-shell/tests/support/mod.rs`.

```rust
slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
    mock_time: true, threading: false, renderer_name: Some("skia".into()),
}))).expect("one launch per test thread");
```

| Need | Call (from `tests/support/mod.rs`) |
|---|---|
| Find | `ElementHandle::find_by_accessible_label(&window, label)`; prefer roles `Button`, `Tab`, `TextInput`; skip zero-sized |
| Click | `element.mock_single_click(PointerEventButton::Left)` |
| Keys | `window.window().dispatch_event(WindowEvent::KeyPressed { text })` / `KeyReleased`; modifiers as `Key::Control` |
| Pointer | `WindowEvent::PointerMoved` / `PointerPressed` / `PointerReleased` with a `LogicalPosition` |
| Time and settle | `mock_elapsed_time(ms)`; `settle()` loops 12 times: visit the tree (`find_by_accessible_label(&window, "\u{0}").count()`), then `mock_elapsed_time(20)` |
| Default action | `element.invoke_accessible_default_action()` (crate `src/tests.rs`, with `i_slint_backend_testing::init_no_event_loop()`) |
| Guide events | `window.global::<ShellGuide>().invoke_event(kind.into(), arg.into())` |
| Run an action | `commands.invoke("action.id")` |

Suite and lint commands (what CI runs, `working-directory: crates/tools-frontend-slint`):

```sh
cargo +stable fmt --all -- --check
xvfb-run -a cargo +stable test --workspace --locked        # env SLINT_WGPU_CPU=1
cargo +stable clippy --workspace --all-targets --locked -- -D warnings
```

CI installs `libfontconfig-dev libfreetype-dev libxkbcommon-dev mesa-vulkan-drivers xvfb`. The
effect of `SLINT_WGPU_CPU` is **unverified** (set only in CI; no source reference in Forge).
For an app in its own repo: `cargo test --locked` in the app's workspace.

Real-input checks, Windows only, interactive unlocked desktop: `tools/ui-harness`
(`UiHarness.psm1`, `Test-Ime.ps1`, `Test-ImeKorean.ps1`, `Test-Clusters.ps1`, `Test-Nvda.ps1`).
It drives any app with a UI Automation tree; nothing in it is Forge-specific.

## 6. Accessibility

Conventions the library follows and the tests rely on:

- Every control has `accessible-role` and `accessible-label`; disabled controls set
  `accessible-enabled: false` with the reason in `accessible-description`; toggles report
  `accessible-checked`; close buttons are labelled `"Close"`.
- Slint has no `dialog`, `alert`, `status` or `menu` roles. Dialogs (Modal, ConfirmModal,
  AboutDialog, palette, settings, move dialog, hotbox, tour card) are groupboxes labelled with
  their title and description `"dialog"`; errors carry description `"alert"`; toasts are live
  regions; menu items are buttons.
- Focus: modals, palette, settings and menus are popups; Slint traps focus in the topmost and
  restores it to the opener on close. `ShellRuntime.modal-depth` counts open modal layers.
- Where a highlight moves but focus stays (a grid driven from one `FocusScope`, a popup list),
  bind `Announcement { text; assertive; }` to the current row's description, or NVDA is silent.

| Check | How |
|---|---|
| Names, roles, values | Testing-backend tests (section 5): `accessible_role()`, `accessible_value()`, `accessible_description()` |
| Screen reader | `powershell -NoProfile -ExecutionPolicy Bypass -File tools\ui-harness\Test-Nvda.ps1 -Exe path\to\app.exe -Steps my-steps.psd1 -WorkDirectory out\nvda -ReportPath nvda.txt` (step fields `Name`, `Focus`, `Press`, `Times`, `Type`, `Expect`, `Absent`, `KnownGap`) |
| IME | `tools\ui-harness\Test-Ime.ps1 -Exe path\to\app.exe -EditName '<accessible name>' -ReportPath ime.txt` |
| UIA tree | `examples/slint-text-tools/tools/uia-dump.ps1 -ProcessId <pid>` |
| Contrast, keyboard-only walk | **Not provided - app builds it** (no contrast check in the repo; keyboard paths can be driven with key events in section 5) |

## 7. Guide mechanism

The library has a guide kit: **Guide Kit** (`src/guide/`, `ui/guide.slint`, JSON Schema 2020-12 at
`schemas/guide/guide-manifest.schema.json`, `schema_version: 1`).

**Anchors.** Wrap the control; the wrapper is layout-transparent and reports its window rect:

```slint
GuideAnchor { anchor-id: "btn-export"; label: "Export button";
    Button { text: "Export…"; clicked => { ShellCommands.invoke("file.export"); } } }
```

Props: `anchor-id`, `label` (`named` defaults to `label != ""`), `fill: true` for stretching
content such as viewports, `anchor-visible`. Built-in anchors from the shell: `command-palette`,
`help-trigger`, `settings` (header) and `dock-layouts` (`DockWorkspace`).

**Events reaching the guide.**

| Source | How |
|---|---|
| Actions | Automatic for anything run through the catalogue: menus, palette, shortcuts, context menu, `ShellCommands.invoke(id)` in Slint, `Commands::invoke` in Rust. Don't call `record_action` for them |
| App events | `guide.record_event("app.exported")` when the thing has happened (not when its dialog opens). List the ids in a const (`APP_EVENTS`) for the coverage check |
| Shell events | Recorded by the shell: `shell.help_opened`, `shell.layouts_opened`, `shell.palette_opened` (`SHELL_EVENTS`) |
| Panel in use | Automatic from `DockSlot`; feeds `?` help and `complete_on_panel` |
| Practice | `guide.set_practice_hook(Rc<dyn PracticeHook>)`: `enter_sandbox(tour_id) -> Result<(), String>`, `exit_sandbox_discard(tour_id)`, `is_action_blocked(action_id) -> bool` |
| Roles | `guide.add_role_layout(layout_id, DockLayout)`; `guide.attach_dock(window_id, &dock)` |
| Drive from code | `guide.handle_event(kind, arg)`: `start-tour`, `start-practice`, `exit-practice`, `tour-next`, `tour-back`, `tour-skip`, `tour-cancel`, `tour-check-confirm`, `open-help`, `close-help`, `toggle-help`, `open-hub`, `close-hub`, `open-checklist`, `close-checklist`, `open-first-run`, `dismiss-first-run`, `open-topic`, `show-me`, `select-role`, `show-everything`, `dismiss-beacon`, `reset-guide` |

**Manifest** (JSON; every struct is `deny_unknown_fields`; all 13 top-level keys required; text
is `{ "<locale>": "..." }` with fallback exact -> base language -> `en` -> first entry):

```json
{
  "schema_version": 1, "app_id": "my-tool", "app_name": { "en": "My Tool" }, "default_locale": "en",
  "welcome": { "title": { "en": "Welcome" }, "body": { "en": "Pick a focus." }, "default_role_id": "designer" },
  "roles": [{ "id": "designer", "label": { "en": "Designer" }, "description": { "en": "..." },
              "layout_id": "design", "primary_panels": ["bottom"], "welcome_tour_id": "bottom-tour" }],
  "global_shortcuts": [{ "keys": "Ctrl K", "description": { "en": "Open command palette" } }],
  "panels": [{ "id": "bottom", "title": { "en": "Activity" }, "purpose": { "en": "..." },
               "common_tasks": [{ "label": { "en": "Export SVG" }, "action_id": "file.export", "anchor_id": "btn-export", "terms": ["export"] }],
               "shortcuts": [], "tour_ids": ["bottom-tour"], "empty_states": {} }],
  "checklist": [{ "id": "run-export", "role_ids": ["designer"], "kind": "try", "title": { "en": "Export" },
                  "summary": { "en": "..." }, "tour_id": "bottom-tour", "complete_on_event": "app.exported" }],
  "tours": [{ "id": "bottom-tour", "role_ids": ["designer"], "title": { "en": "Export" }, "description": { "en": "..." },
              "practice_allowed": false,
              "steps": [{ "id": "bot-export", "kind": "action", "anchor_id": "btn-export", "panel_id": "bottom",
                          "title": { "en": "Export SVG" }, "body": { "en": "The dialog asks first." },
                          "action_prompt": { "en": "Click Export…, then Export." }, "terms": ["export"],
                          "skip_if_unmounted": true, "advance_on_event": "app.exported" }] }],
  "topics": [{ "id": "export-empty", "question": { "en": "Why is my export empty?" }, "answer": { "en": "..." },
               "terms": ["blank svg"], "tour_id": "bottom-tour", "anchor_id": "btn-export", "action_id": "file.export",
               "panel_ids": ["bottom"], "role_ids": ["designer"] }],
  "beacons": [{ "id": "layouts", "anchor_id": "dock-layouts", "title": { "en": "..." }, "body": { "en": "..." },
                "show_when_event_missing": "shell.layouts_opened", "show_on_first_run": true, "role_ids": ["designer"] }],
  "empty_states": {
    "not_configured":     { "title": { "en": "..." }, "description": { "en": "..." }, "primary_label": { "en": "Connect" }, "primary_action_id": "library.connect", "guide_topic_id": "export-empty" },
    "no_data_yet":        { "title": { "en": "..." }, "description": { "en": "..." } },
    "filtered_empty":     { "title": { "en": "..." }, "description": { "en": "..." } },
    "permission_limited": { "title": { "en": "..." }, "description": { "en": "..." } }
  }
}
```

Field rules: step `kind` is `info` | `action` | `check`; an `action` step needs `advance_on_action`
or `advance_on_event`; a `check` step needs `check_prompt`; `expected_event` is optional;
`skip_if_unmounted` defaults to `true`; checklist `kind` is `try` | `learn` | `check` with
`complete_on_action` | `complete_on_event` | `complete_on_panel`; a beacon with `action_id` needs
`action_label`; `panels[].empty_states` overrides a kind per panel. Full examples:
`examples/slint-shell/guide-manifest.json`, `sample_manifest()` in the crate's `tests/guide.rs`.

**Empty states.** `HonestEmptyState { panel-id: "objects"; kind: GuideEmptyKind.not-configured;
compact: true; }` (kinds `not-configured`, `no-data-yet`, `filtered-empty`, `permission-limited`)
takes text and button from the manifest.

**Progress.** `PreferenceStore` namespace `forge.guide`, version 1, keys `first_run_seen,
active_role_id, show_everything, completed_tours, completed_checklist, dismissed_beacons,
seen_events` only. With `JsonFilePreferenceStore::new(dir)` that is one JSON file per namespace
and version in `dir`. `reset_guide` removes only those keys.

**Coverage check and tour runner** (copy `examples/slint-shell/tests/guide_coverage.rs`):

```rust
let env = CoverageEnv::from_live(&running.guide, &commands, APP_EVENTS);   // on a fresh launch
let report = check_coverage(&guide_manifest(), &env);                       // assert report.errors is empty
```

`check_coverage` fails on: invalid manifest, `MissingAnchor`, `MissingAction`, `MissingPanel`,
`MissingLayout`, `MissingEvent` (nothing records it), `MissingRef`, and
`FirstStepNotVisibleOnFreshLaunch`. Run it at 1280x800 and 840x540. Two tour runners exist:

- `run_tour_headless(&manifest, tour_id, &mut sim)`: pure logic, no window; you implement
  `TourSimEnv` (`ensure_anchor`, `perform_action`, optional `window_size`, `check_confirm`,
  `trigger_event`). Reports card-covers-target at 840x540 and missing `expected_event`.
- Live, with real input: the test `every_tour_completes_with_real_input_and_never_covers_its_subject`
  launches the app at 840x540, starts each tour, checks the laid-out card against the target and
  the window, clicks `Next` / `Done` / `Checked & continue`, and performs action steps.

```sh
cargo test --manifest-path crates/tools-frontend-slint/Cargo.toml --test guide              # engine + schema
cargo test --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example    # coverage, real input, renders
```

**Gaps for running tours as unattended journey tests - app builds them** (tracked in issues #3, #4 and #5):

| A build pipeline wants | Guide Kit has | Do this |
|---|---|---|
| `cuj:` per tour; "every CUJ has a tour" check | No field (`deny_unknown_fields` rejects extras) | Keep a CUJ -> tour id table in the test and assert both ways. The example only checks `every_panel_has_help_and_a_tour` |
| `start_state:` per tour | None; live tests always start from a fresh `--data-dir` | Map tour id -> fixture state in the test harness |
| `input:` per step | None | A `perform(waits_for)` match in the test, as in `guide_coverage.rs` (it panics on an action it was not taught) |
| "every surface has an empty state" check | Global four kinds are required; no per-surface check | Assert it in the app's test |
| Commands table == manifest | `check_coverage` checks manifest ids against the live catalogue | Generate the app's command reference from `Commands`, or test it |

## 8. Traps

| # | Trap | Fix |
|---|---|---|
| 1 | A Cargo workspace/lockfile shared with Tauri: `bindgen` 0.73 gets `prettyplease` 0.2 with `syn` 3 (`syn::file::File: syn::parse_quote::ParseQuote is not satisfied`), or `wgpu-hal` 30 and `gpu-allocator` 0.28 split on `windows` versions ("expected `ID3D12Device`") | Own workspace, `resolver = "3"`. Copying the crate's `Cargo.lock` as the starting lockfile gives the CI-tested versions. Shared workspace only: `cargo update -p syn@<3.x> --precise <2.x>`; no tested fix for the `windows` split |
| 2 | `export * from "@forge";` in the root file (the crate's `src/lib.rs` and `ui/index.slint` comments still say to) also exports components such as `MenuBar` that this Slint revision can't generate as roots | Export the explicit list above |
| 3 | Missing root exports: `ShellRuntime` names `EditorMark` and `MarkStyle`, `guide_window!` needs `ShellGuide` and the `Guide*` types | Export them whether or not the app uses them |
| 4 | `slint`/`slint-build` rev or features differ from the crate's | Copy the pin and feature list exactly |
| 5 | Slint's `Automatic` wgpu configuration asks for WebGL2-level limits | `GpuContext::new` + `gpu.select_slint_backend()` before any window exists |
| 6 | Viewport as an underlay: `GraphicsAPI::WGPU30` gives no surface texture in this revision. `ExternalMesh` buffers have their own rules | Use `Viewport2D`/`Viewport3D` (texture path; they composite like any element). Buffers: `STORAGE` usage (not `VERTEX`), `vec4<f32>` positions, byte `offset` a multiple of 16 |
| 7 | Blocking the UI thread | Viewports never wait on the device (only test read-back does). A threading model for long app jobs is **unverified** in the Slint crate; keep work off the event loop and return with `slint::Timer` / event-loop callbacks |
| 8 | Code at the `Modal` use site cannot reach elements inside the popup; it won't compile | `content-takes-focus: true` and make the content its own component that calls `field.focus-input()` in `init` |
| 9 | A `Modal` removed from the tree while open leaves `modal-depth` raised (no destruction hook), so Ctrl+K and action toasts stay blocked | Set `open: false` before removing it (for example before an `if` goes false) |
| 10 | A button doing its work in `clicked` bypasses the catalogue: the guide never sees it and practice mode can't block it | `clicked => { ShellCommands.invoke("my.action"); }` |
| 11 | A tour with `practice_allowed` always runs in practice, whichever button starts it | Name blocked jobs in `is_action_blocked`; snapshot and restore app state in the hook |
| 12 | A tour's first step without a visible, named anchor on a fresh launch | Point step one at an always-visible `GuideAnchor` with a `label`; `check_coverage` enforces it |
| 13 | A hand-typed anchor list in the coverage test still passes after a rename | Always `CoverageEnv::from_live` on a fresh launch |
| 14 | Slint has no callback for an element going away, and conditional elements don't exist until the tree is visited or drawn | The guide re-polls anchors (`refresh_anchors`); in tests call the `settle()` pattern from `tests/support/mod.rs` after anything that mounts or unmounts |
| 15 | One Slint platform per thread in tests | One launch per test thread; run variants (themes, sizes) on `std::thread::spawn(..).join()` |
| 16 | Key events sent one at a time through `Window::dispatch_event` lose modifiers when the window deactivates | Dispatch the whole chord in one call |
| 17 | Shortcuts: only chords with Ctrl, Alt or Meta, and function keys, are dispatched; nothing while a dialog or palette is open; the shell sees keys before the focused editor | Don't bind Ctrl+Z, Y, X, C, V or A. Avoid Ctrl+Alt+letter (AltGr). One global catalogue: a key can't differ by focus |
| 18 | `TextArea` clips and can't scroll; assigning `ProseEditor.text` clears undo | `ProseEditor` wherever text can outgrow its box; change text with `replace-selection(text)` / `replace-range(start, end, text)` |
| 19 | `ProseEditor` offsets are UTF-8 bytes (UI Automation gives UTF-16); while `composing`, `preedit-text` is not in `text` | Convert; update `decorations` in `edited` |
| 20 | Slint only virtualises a `for` written directly inside a std-widgets `ListView` | Don't wrap the grid in a component; fixed row height; lazy `slint::Model` (`SegmentModel`, `examples/slint-text-tools/src/main.rs`) |
| 21 | Off-screen list rows are not exposed to assistive tech; a moving highlight is silent | Keyboard navigation plus `Announcement` |
| 22 | One very long paragraph is reshaped on every key (5,000 Japanese characters: about 10 ms per key) | Break text into paragraphs, or debounce marks |
| 23 | This Slint revision ignores the `wght` axis of an embedded variable font and doesn't resolve CSS generic families; no `backdrop-filter`; toasts fade without sliding; `MenuBar` submenus nest one level | Use the shipped weights (400, 500, 600, 650, 700); `install_runtime` sets `Theme.font-mono`; don't design plates that need blur or deep menus |
| 24 | `windows::monitors` is empty before the window is shown and under the testing backend | Don't test monitor placement headlessly |
| 25 | ui-harness from Git Bash: PowerShell 7's `PSModulePath` breaks 5.1; `-Arguments '--a','b'` arrives as one argument | `env -u PSModulePath powershell -NoProfile ...`; use `-Command "& '...' -Arguments @('--a','b')"`. Needs an unlocked interactive desktop; one run at a time (lock `UI_HARNESS_LOCK`) |
| 26 | Crate directories keep legacy names (`crates/tools-frontend-*`) while packages are `jethac-forge-*`; the old alias `@jethaforge` and `DEP_TOOLS_FRONTEND_SLINT_UI` are gone | Use the new names; see `docs/migration-from-jethaforge.md` |
