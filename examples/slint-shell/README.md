# slint-shell example

Every `jethac-forge-slint` component in one Slint app.

- **Shell:** `WorkspaceShell` with menus (including "Move to new window" for
  every panel), the command palette (Ctrl+K), settings (theme preview,
  persisted to a JSON file), toasts, context menus, `Modal`, `ConfirmModal`
  and an About dialog with the `AboutSlint` credit.
- **Docking:** six panels in WorkspaceShell's default layout. Drag a tab to
  dock it, float it, or drop it outside the window to open it in a new
  native window for the same project. Close that window to give the panel
  back. Tap Space over a viewport to maximise it; hold Space for the hotbox.
- **Viewports:** a 3D viewport (a cube and a sphere, picking, orbit) and a 2D
  plan (fills with holes, strokes, control points, picking), drawn with wgpu
  30 on the device the app created and shared with Slint. Each one also
  draws a buffer the app uploaded itself: a ring of triangles in 3D and a
  dimension line in 2D, `vec4<f32>` positions drawn straight from the GPU
  buffer.

- **Guide Kit:** welcome dialog with roles and layouts, tours of every panel,
  a practice tour, the checklist, `?` help, the Guide Hub, a beacon and all
  four empty states, declared in [`guide-manifest.json`](guide-manifest.json).
  "Disconnect the piece library" and "Switch to view-only" in the palette show
  the empty states that a fresh launch doesn't.

Build and run it from the Slint crate's workspace:

```sh
cargo run --manifest-path crates/tools-frontend-slint/Cargo.toml -p slint-shell-example
```

Options:
- `--dark`: start in the dark theme.
- `--screenshot <file.png>`: save the main window once and quit.
- `--data-dir <dir>`: keep settings, layouts and guide progress there; an empty
  directory is a fresh launch.
- `--guide-mode <mode>`: open `spotlight`, `practice`, `help`, `hub`, `welcome`
  or `checklist`, for screenshots.
- `--list-states`: print the fixture states, then quit.
- `--fixture --state <name>`: open one fixture state (`src/fixtures.rs`) in a
  fresh data directory; not with `--data-dir`. `--fixture` alone opens the first.
- `--monitors`: print the displays, and where a panel would go on another one.
- `--bench <frames>`: orbit the 3D viewport and print frame timings.

To write a PNG of every fixture state, in both themes and two sizes, with no
display or GPU (from `crates/tools-frontend-slint`):

```sh
cargo run -p slint-shell-example --example capture -- --out target/capture
```

The tests launch the same app without a display or GPU:
- `tests/guide_coverage.rs` checks the manifest against the running app's
  controls and completes every tour with input events.
- `tests/guide_live.rs` covers the checklist, practice, roles, empty states and
  further windows.
- `tests/guide_render.rs` draws each guide surface in the light and dark themes
  and saves the images in `target/tmp/guide-renders`.
