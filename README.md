<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/forge-logo-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/forge-logo-light.svg">
  <img alt="Forge" src="assets/forge-logo-light.svg" height="76">
</picture>

**A studio workbench for game-development and authoring tools.**<br>
Docking shell, viewports and durable storage for React and Slint, with an in-app Guide for Slint apps.

[![npm: install by git commit](https://img.shields.io/badge/npm-install%20by%20git%20commit-171714?style=flat-square)](docs/adoption.md#pin-the-dependency)
[![React 19](https://img.shields.io/badge/React-19-171714?style=flat-square)](packages/ui)
[![Slint](https://img.shields.io/badge/Slint-desktop-171714?style=flat-square)](crates/tools-frontend-slint/README.md)
[![FlatBuffers](https://img.shields.io/badge/wire-FlatBuffers-171714?style=flat-square)](docs/protocol.md)
[![Guide Kit](https://img.shields.io/badge/Guide%20Kit-Slint-E84E14?style=flat-square)](#guide-kit)

[Packages](#packages) · [Guide Kit](#guide-kit) · [Quickstart](#quickstart) · [Agent guide](#for-ai-coding-agents) · [Docs](#docs-map) · [Migrating from jethaforge](docs/migration-from-jethaforge.md)

</div>

---

Forge owns everything in a tool that is **not application-specific**: workspace interaction, rendering infrastructure, protocol portability, geometry and durable storage. Applications supply their domain records, semantic handlers, editor tools and engines. [Atelier](docs/ownership.md) is the first consumer; Housecat, Game QA and Megumi are prospective consumers with separate migration work.

- **Two shells, one look.** React 19 + TypeScript (Vite, hosted on desktop by Tauri 2) and a desktop **Slint** shell generated from the same design tokens.
- **FlatBuffers is the sole schema and binary serialization system** across TypeScript, Rust and Python.
- **Node runs build tooling only**, never the desktop application runtime.
- Previously `jethaforge` / `tools-frontend-stack`. See the [migration guide](docs/migration-from-jethaforge.md).

## Architecture

```mermaid
flowchart TB
  Person["Person"] --> UI["Shared shell (React or Slint) + application editors"]
  Agent["Agent / CLI"] --> Adapter["Application semantic adapter"]
  UI --> Transport["Binary transport / native IPC"]
  Transport --> Adapter
  Adapter --> Domain["Application Rust / Python authority"]
  Domain --> Store["Shared durable store"]
  Domain --> Workers["Application engines and workers"]
  Workers --> Viewport["Shared viewports + application scene descriptors"]
  Viewport --> UI
  Guide["Guide Kit (Slint shell: manifest + anchors)"] -.-> UI
```

React and Slint present committed state and controls. Viewports own generic rendering, camera and picking lifecycle outside the UI framework's render cycle; applications publish domain-derived geometry. The store receives validated opaque snapshot bytes and typed semantic identities and never interprets application documents. The shared/application boundary is in [ownership](docs/ownership.md); implemented scope and evidence are in [status](docs/status.md).

## Packages

> **Crate directories keep their old names.** Rust packages are `jethac-forge-*`, but the directories stay `crates/tools-frontend-*` because the frozen release manifests in `schemas/releases/*/manifest.json` pin those paths and SHA-256 digests. See [retained legacy identifiers](docs/migration-from-jethaforge.md).

| Surface | Name | Responsibility |
| --- | --- | --- |
| npm `@jethac/forge/ui` (+ `/ui/styles.css`) | React shell | Workspace shell; docked, tabbed and floating panels; saved layouts; Space maximize/hotbox; Cmd/Ctrl+K palette; menus; settings; toolbars; theme tokens. Import the CSS explicitly |
| npm `@jethac/forge/viewports` | React | SVG 2D and Three.js 3D viewports, camera, picking, selection, resource lifecycle, polygon triangulation |
| npm `@jethac/forge/contracts`, `/runtime-contracts` | Contracts | Generated records and descriptor-driven FlatBuffers/JSON projection; artifact, job and worker records with bounded Rust/TS/Python facades |
| npm `@jethac/forge/client`, `/host` | Transport, host | Bounded binary HTTP transport and pending-operation journal; browser/Tauri window sessions with acknowledged panel transfers |
| npm `@jethac/forge/workers/python` | Python SDK | Bounded FlatBuffer pipes, registered engine callbacks, input grants, progress, cooperative cancellation |
| Rust `jethac-forge-slint` · `crates/tools-frontend-slint` | **Slint shell** | Desktop shell with the same look as `ui`: docking, native windows, wgpu viewports, **Guide Kit**. Slint library alias **`@forge`**. Own Cargo workspace. [README](crates/tools-frontend-slint/README.md), [example](examples/slint-shell/README.md) |
| Rust `jethac-forge-contracts`, `-runtime-contracts`, `-artifact-contracts`, `-geometry-contracts` | Contracts | Generated records, validation and projection |
| Rust `jethac-forge-host-tauri` | Tauri plugin | Real additional native windows; owns the panel registry |
| Rust `jethac-forge-geometry`, `-mesh` | Geometry | Finite curves, offsets, boundary validation; surface validation, BVH queries, plane sections, skinning |
| Rust `jethac-forge-store`, `-workers` | Runtime | Idempotent operation receipts, snapshots, artifact blobs, durable job/attempt transitions; worker supervision |

## Guide Kit

An in-app guide for desktop tools built on `jethac-forge-slint`: onboarding, learn-by-doing tours and contextual help, all **declared in one manifest** and checked by tests. It lives in [`src/guide/`](crates/tools-frontend-slint/src/guide) (engine), [`ui/guide.slint`](crates/tools-frontend-slint/ui/guide.slint) (components) and [`schemas/guide/guide-manifest.schema.json`](schemas/guide/guide-manifest.schema.json) (format, JSON Schema 2020-12).

The Guide Kit in this repository is **Slint only**; `@jethac/forge` has no guide components for React. The React port is a separate MIT package, [`@jethac/onboarding`](https://github.com/jethac/onboarding), which reads the same manifest format.

| Capability | What it does |
| --- | --- |
| **Declarative manifest** | Roles, welcome, checklist, tours, per-panel help, topics, beacons, shortcuts and empty states as data, with localized text and a locale fallback chain |
| **`GuideAnchor`** | Layout-transparent wrapper that reports a control's geometry per window, so tours and "Show me" can target it, including in secondary native windows |
| **Spotlight tours** | Learn by doing: action steps advance when the user does the thing. Follow-along and *teach-checking* steps. The card **never covers the subject** and never traps focus |
| **Practice mode** | A discardable sandbox: the actions your `PracticeHook` names are blocked in every window, and leaving restores the dock layout and whatever your `PracticeHook` snapshotted |
| **Event-driven checklist** | Items complete from real app events, actions or panel visits, not manual ticking (manual items exist as a fallback) |
| **`?` help drawer** | Per-panel purpose, common tasks with *Show me*, panel and global shortcuts, related tours |
| **Guide Hub** | Offline search over tour/topic `terms`, Topics ("how do I...?") with *Show me*, Tours, Tasks, Shortcuts |
| **First run and roles** | Skippable welcome dialog; role focus can switch the dock layout; *Show everything* escape hatch |
| **Beacons** | Dismissable pulsing markers shown on a condition. The permanent docking hint migrated out of the chrome into a beacon (the inline hint hides when the Guide is available) |
| **Honest empty states** | `not_configured`, `no_data_yet`, `filtered_empty`, `permission_limited`: each says what is true and offers a next step via `HonestEmptyState` |
| **Private progress** | Persisted in a private `forge.guide` namespace of the app's `PreferenceStore`, separate from user settings. Reset leaves unrelated prefs alone |
| **Tours are tests** | `CoverageEnv::from_live` reads the anchors, actions, panels and layouts from your launched app, so renaming a control fails `check_coverage`. `run_tour_headless` checks a tour's logic without a window |

```mermaid
flowchart LR
  Manifest["guide-manifest.json"] --> Controller["GuideController (pure Rust)"]
  Anchors["GuideAnchor geometry"] --> Controller
  Actions["Command catalogue: actions"] --> Controller
  Events["App: record_event"] --> Controller
  Controller -- "publish(GuideView)" --> Shell["ShellGuide global (Slint)"]
  Shell -- "event(kind, arg)" --> Controller
  Controller --> Prefs["PreferenceStore: forge.guide"]
  Manifest --> Gate["check_coverage"]
  App["Launched app"] -- "CoverageEnv::from_live" --> Gate
```

Wiring it up is one call per window. The shell then feeds the guide by itself: every action run from a menu, the palette, a shortcut or a button that calls `ShellCommands.invoke`, the panel in use, the window's size and its anchors.

```rust
jethac_forge_slint::guide_window!(AppWindow);

// Before or after set_commands; attach_dock needs the dock from install_dock:
let guide = jethac_forge_slint::install_guide(&window, "main", manifest, Some(store));
guide.attach_dock("main", &dock);                 // role layouts, hidden tabs, practice restore
guide.add_role_layout("review", review_layout()); // a role's layout_id
guide.set_practice_hook(hook);                    // snapshot and restore your own state

// When something the manifest waits for has happened:
guide.record_event("app.exported");

// Each further native window:
jethac_forge_slint::attach_guide_window(&other, "second", &guide);
guide.attach_dock("second", &other_dock);
```

A tour with `practice_allowed` always runs in practice mode, whichever button starts it. The actions your `PracticeHook` blocks are stopped wherever they are run from, as long as they go through the command catalogue. A button that does its work directly in a `clicked` handler bypasses the catalogue, so call `ShellCommands.invoke("your.action")` there instead. [`examples/slint-shell`](examples/slint-shell/README.md) is a complete working app.

## Quickstart

### Slint (desktop)

Slint apps need **Rust 1.96 or newer**, the `rust-version` of `jethac-forge-slint` and of the Slint fork it uses. The examples declare 1.95 but depend on that crate, so they need 1.96 too; the root workspace's 1.85 covers only the crates that don't use Slint.

`Cargo.toml` of your app. Give it **its own Cargo workspace** (see [traps](#for-ai-coding-agents)):

```toml
[dependencies]
jethac-forge-slint = { git = "https://github.com/jethac/forge", rev = "<commit>" }
slint = { git = "https://github.com/jethac/slint.git", rev = "c71810beba575bad15db040268a73f45c2323c57", default-features = false, features = ["std", "compat-1-2", "backend-winit", "renderer-skia", "accessibility", "unstable-wgpu-30", "unstable-winit-031"] }

[build-dependencies]
slint-build = { git = "https://github.com/jethac/slint.git", rev = "c71810beba575bad15db040268a73f45c2323c57" }
```

`build.rs` (the same file as [`examples/slint-shell/build.rs`](examples/slint-shell/build.rs)):

```rust
fn main() {
    // Registered by jethac-forge-slint's build script (`links`).
    let ui = std::path::PathBuf::from(
        std::env::var_os("DEP_JETHAC_FORGE_SLINT_UI")
            .expect("jethac-forge-slint exports its Slint library"),
    );
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(std::collections::HashMap::from([("forge".to_string(), ui)]))
        .with_style("fluent".into())
        // The tests find controls by their accessible names.
        .with_debug_info(true);
    slint_build::compile_with_config("ui/app.slint", config).expect("compile the example UI");
}
```

The debug info is what lets tests find controls by their accessible names (`ElementHandle`); without it those lookups find nothing.

`ui/app.slint` (export the globals, structs and enums the Rust side drives by name, with this list. `export * from "@forge"` builds, but it warns about every component that isn't a window and generates `WorkspaceShell` as a second window type, which adds about 70% to this app's generated code):

```slint
import { WorkspaceShell, Panel, Label, GuideAnchor } from "@forge";
export { EditorMark, MarkStyle, Theme, ShellRuntime, ShellCommands, ShellToasts, ShellSettings, ShellAction, MenuItemKind, MenuEntry, MenuNode, MenuDefinition, ToastEntry, ToastKind, SettingFieldView, SettingKind, SettingsSection, SelectOption, ShellDock, DockPanelView, DockTab, DockSeparatorView, ShellViewports, ViewportFrame, GuideEmptyKind, GuideEmptyStateView, GuideStepKind, GuideCardSide, GuideShortcut, GuideRoleOption, GuideChecklistItem, GuideTourSummary, GuideTopicItem, GuideHelpTask, GuideBeaconView, GuideSpotlightView, ShellGuide } from "@forge";

export component AppWindow inherits WorkspaceShell {
    title-text: "My tool";
    status: ["Ready"];
    Panel { panel-title: "Objects"; GuideAnchor { anchor-id: "btn-add"; label: "Add piece"; Label { text: "Hello"; } } }
}
```

`main.rs`:

```rust
use jethac_forge_slint::{ShellWindow, ThemeName};
use slint::ComponentHandle as _;

slint::include_modules!();
jethac_forge_slint::shell_window!(AppWindow);

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    window.install_runtime();
    window.set_theme(ThemeName::Dark);
    window.run()
}
```

Menus, palette, toasts, settings and docking are covered in the [crate README](crates/tools-frontend-slint/README.md); everything in one app is [`examples/slint-shell`](examples/slint-shell/README.md).

### React

```tsx
import { WorkspaceShell } from '@jethac/forge/ui';
import '@jethac/forge/ui/styles.css';

export function Workbench() {
  return (
    <WorkspaceShell
      title="My application"
      panels={applicationPanels}
      actions={applicationActions}
      menus={applicationMenus}
      settings={applicationSettings}
      docking={{ appId: 'my-app', preferenceAdapter, windowHost }}
    />
  );
}
```

Give the shell a definite size in the page's CSS, as in [`examples/workbench/index.html`](examples/workbench/index.html). The dock measures its surface and fills it, so in a page sized by its content it stays at 1200×720:

```css
html, body, #root { height: 100%; margin: 0; }
```

Registrations and adapters come from the consuming application. Register each editor as a stable panel ID; mark viewports `viewport: true` for tap-Space maximize and hold-Space hotbox. Menus, palette and hotbox resolve the same action callbacks. Wrap apps with auth screens or body-portaled dialogs in `ThemeProvider` and pass the same `theme` (and CSP `nonce`) to it and `WorkspaceShell`. A runnable composition is [`examples/workbench`](examples/workbench/README.md). Consume an immutable Git commit in both npm and Cargo, per [adoption](docs/adoption.md).

## For AI coding agents

Facts below are checked against the tree; trust them over memory, and run the commands before and after a change.

### Repository shape

| Path | Role |
| --- | --- |
| `packages/*` | Sources of the one npm package, `@jethac/forge`. Private npm workspaces: `ui`, `host`, `contracts`, `runtime-contracts`, `artifact-contracts`, `geometry-contracts`. Directories without a `package.json`: `viewports` and `client` (TypeScript, built into `/viewports` and `/client`), `workers` and `documents` (Python packages, shipped as source files) |
| `crates/tools-frontend-*` | Rust crates (packages named `jethac-forge-*`). **Directory names are frozen**; do not rename |
| `crates/tools-frontend-slint` | **Separate Cargo workspace** (Slint, Skia, wgpu). Not a member of the root `Cargo.toml` |
| `examples/slint-*` | Built inside the Slint workspace, not the root one |
| `schemas/` | FlatBuffers sources, frozen `releases/*/manifest.json`, and `guide/guide-manifest.schema.json` |
| `tools/ui-harness` | Windows-only PowerShell real-input checks (IME, NVDA) |

### Commands

```sh
# Root: TypeScript + root Rust workspace (Node >= 24.15 is the baseline)
npm ci
RUSTUP_TOOLCHAIN=stable npm test        # cross-language tests spawn cargo; pin the toolchain
npm run typecheck
npm run build
cargo test --workspace --locked

# Slint workspace (a different lockfile and workspace root)
cargo +stable test --manifest-path crates/tools-frontend-slint/Cargo.toml --workspace --locked
cargo +stable test --manifest-path crates/tools-frontend-slint/Cargo.toml --test guide    # Guide Kit engine + schema
cargo +stable test --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example    # Guide Kit in the running example: coverage, real input, light and dark renders

# Run the example / take a screenshot (add --dark for the dark theme)
cargo run --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example
cargo run --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example -- --dark --screenshot out.png

# Regenerate Slint theme tokens after editing packages/ui/src/tokens.ts
UPDATE_TOKENS=1 cargo test --manifest-path crates/tools-frontend-slint/Cargo.toml --test tokens
```

Real-input IME/NVDA checks run on Windows only; see [`tools/ui-harness/README.md`](tools/ui-harness/README.md). CI is [`.github/workflows/ci.yml`](.github/workflows/ci.yml); the Slint job runs with `working-directory: crates/tools-frontend-slint`.

### Identifier map

| Thing | Value |
| --- | --- |
| Repo | `github.com/jethac/forge` |
| npm | `@jethac/forge` (subpaths `/ui`, `/viewports`, `/contracts`, ...) |
| Rust packages | `jethac-forge-*` (library names `jethac_forge_*`) |
| Slint library alias / path name | `@forge` / `"forge"` in `with_library_paths` |
| Build-script env var | `DEP_JETHAC_FORGE_SLINT_UI` (from `links = "jethac_forge_slint"`) |
| **Retained legacy names (do not rename)** | `crates/tools-frontend-*` dirs; FlatBuffers namespaces `tools-frontend/*/v1`; Python packages `tools_frontend_*`; Tauri plugin `tools-frontend-host`, its permission `tools-frontend-host:default` and its storage prefix `tools-frontend-host:`; React CSS classes `atelier-*` and variables `--atelier-*`; browser storage keys `tools-frontend:settings:<appId>:v<version>` and `tools-frontend:operation-journal:v1:*`; env vars `TOOLS_FRONTEND_WORKER_PACKAGE`, `TOOLS_FRONTEND_PYTHON`, `TOOLS_FRONTEND_FIXTURE_TRACE`; private workspaces `@tools-frontend/*` and `@jethac/tools-frontend-host` (never import them) |

Renaming a retained name breaks binary compatibility, SHA-256-pinned release manifests, what users have saved in the browser, or the styles and capabilities of consuming apps. Full mapping with upgrade diffs: [`docs/migration-from-jethaforge.md`](docs/migration-from-jethaforge.md).

### Invariants and traps

- **Slint workspace lockfile.** The app needs its own Cargo workspace (`resolver = "3"`). A lockfile shared with Tauri can pair `bindgen` 0.73 with `syn` 3 and `prettyplease` 0.2 (`ParseQuote is not satisfied`), or split `wgpu-hal` 30 / `gpu-allocator` 0.28 over different `windows` versions. Starting from this crate's `Cargo.lock` gives the tested versions. Details in the [crate README](crates/tools-frontend-slint/README.md#depending-on-the-crate-from-another-repository).
- **Theme tokens only.** Colours, spacing, radius and fonts come from `Theme.*`, generated from `packages/ui/src/tokens.ts`. **No colour literals** (`#...`, `rgb(...)`) in `.slint` files; `guide.slint` has none (`grep -nE '#[0-9a-fA-F]{3,8}|rgba?\(' crates/tools-frontend-slint/ui/guide.slint` must print nothing).
- **`Modal` focus.** Modals, the palette, settings and menus are popups; Slint traps focus inside the topmost one and restores it on close. A `Modal` closes on Escape from any control. To open with focus in a field, set `content-takes-focus: true` and make the content **its own component** that calls `field.focus-input()` in `init`; code at the use site cannot reach elements inside the popup and won't compile. Close a modal before unmounting what it belongs to.
- **Anchors are the tour contract.** Every tour step that points at a control needs a `GuideAnchor` with a stable `anchor-id` and a `label`. **The first step of every tour must target a visible, named anchor on a fresh launch**; `check_coverage` fails with `FirstStepNotVisibleOnFreshLaunch` otherwise. Steps may set `skip_if_unmounted`.
- **Tour cards must not cover the subject** and must not trap focus: keep `placement` behaviour and the learn-by-doing path (the target stays clickable).
- **Guide persistence is private.** Progress lives only in the `forge.guide` namespace (`GUIDE_PREF_KEYS`) through `PreferenceStore`; never mix it with user settings, and keep reset scoped to those keys.
- **Accessibility.** Give new controls `accessible-role` / `accessible-label`, keep keyboard paths (Enter, Escape, arrows, Tab), announce changes through `Announcement`, and gate animation on `!Theme.reduced-motion`.
- **Honest empty states.** Use `HonestEmptyState` with the correct `GuideEmptyKind`; never show "no data" when the real cause is configuration or permissions.
- **Wire compatibility.** Don't edit generated FlatBuffers accessors or `schemas/releases/*` by hand; regenerate through `scripts/contracts`.
- Node on the PATH may be older than the baseline (`engines` warns). Prepend a Node >= 24.15 before `npm ci`.

### Authoring a guide

1. Write a manifest matching [`guide-manifest.schema.json`](schemas/guide/guide-manifest.schema.json) (`schema_version: 1`; see `sample_manifest()` in [`tests/guide.rs`](crates/tools-frontend-slint/tests/guide.rs) for a complete one).
2. Wrap each targetable control in `GuideAnchor { anchor-id: "..."; label: "..."; }`.
3. Wire it with `install_guide`, `attach_dock`, `add_role_layout`, `set_practice_hook` and `record_event`, as shown under [Guide Kit](#guide-kit). Actions in the command catalogue are recorded for you; don't call `record_action` for them.
4. In a test, launch the app on the headless backend, build the inventory with `CoverageEnv::from_live(&guide, &commands, APP_EVENTS)` and assert `check_coverage(&manifest, &env).is_ok()`. **Don't type anchor lists by hand**: a hand-written list still passes after a control is renamed. Then carry out each tour with input events. Copy [`examples/slint-shell/tests`](examples/slint-shell/tests).

## Docs map

| Start here | For |
| --- | --- |
| [`docs/status.md`](docs/status.md), [`docs/goal-status.md`](docs/goal-status.md) | Implemented scope, evidence, gates |
| [`docs/ownership.md`](docs/ownership.md) | Library vs application boundary (the Atelier line) |
| [`docs/adoption.md`](docs/adoption.md) | Consuming Forge from another repository |
| [`docs/stack-profile-slint.md`](docs/stack-profile-slint.md), [`docs/stack-profile-react.md`](docs/stack-profile-react.md) | Starting an app on Forge: components, tokens, test and capture commands, guide wiring, traps, and what the app must build itself |
| [`docs/migration-from-jethaforge.md`](docs/migration-from-jethaforge.md) | Rename map and retained legacy identifiers |
| [`docs/protocol.md`](docs/protocol.md), [`docs/runtime-stack.md`](docs/runtime-stack.md) | Wire contracts, runtime and workers |
| [`docs/docking-status.md`](docs/docking-status.md), [`docs/window-host-status.md`](docs/window-host-status.md), [`docs/owner-session.md`](docs/owner-session.md) | Docking, native windows, cross-window editing |
| [`docs/viewports-status.md`](docs/viewports-status.md), [`docs/geometry-status.md`](docs/geometry-status.md), [`docs/store-status.md`](docs/store-status.md) | Viewports, geometry/mesh, durable store |
| [`docs/slint-text-tools.md`](docs/slint-text-tools.md) | Slint text editing, IME, spell checking, accessibility |
| [`docs/implementation/reports/`](docs/implementation/reports) | Per-feature design and review reports |

## License

Forge's own code is [MIT](LICENSE), copyright 2026 jethac. That covers the npm packages, the Rust crates, the Python packages and the examples.

**MIT on Forge does not relicense Slint.** `jethac-forge-slint`, and every application built with it, links the Slint toolkit from the [jethac/slint](https://github.com/jethac/slint) fork, which stays under Slint's own terms: GPLv3, the Slint Royalty-free licence 2.0, or a commercial licence, at your choice. This repository uses the Royalty-free licence. If your application does too:

- keep the `AboutSlint` credit reachable from a top-level menu (the shell's About dialog shows it);
- ship desktop, mobile or web applications only; embedded systems are excluded;
- don't expose Slint's API to your users.

Under GPLv3 the application as a whole has to meet the GPL's terms when you distribute it. The packages that don't use Slint have no such condition.

Bundled files keep their own licences: Inter (SIL OFL 1.1), Lucide icons (ISC, with parts from Feather under MIT) and the FlatBuffers reflection schema (Apache 2.0). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
