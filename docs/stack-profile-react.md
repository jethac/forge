# Stack profile: Forge (React 19 + TypeScript + `@jethac/forge`, hosted by Vite and Tauri 2)

A filled-in stack profile for browser and desktop apps built on the Forge React shell
(`WorkspaceShell`, docking, menus, palette, settings, toasts, 2D/3D viewports). Written for people
and coding agents starting an app on Forge: copy it into the app's own docs and correct it once
the app's fixture and capture commands exist. The Slint side has its own profile,
[stack-profile-slint.md](stack-profile-slint.md); the two share tokens and little else.

Derived from `github.com/jethac/forge` at commit `5b685c38ce1d761b8d6339ce84906b6e3d58c927`
(2026-12-31). Every name, path, flag and pin below was copied from that commit. **No command was
run while writing this** (the clone was read-only), so each command is copied, not executed: run it
before the profile is trusted. Sections 3, 4 and 5 are the exception: they were rewritten later on
2026-12-31, when fixture mode, capture and the browser suite were added, and their commands were run
on Linux unless marked otherwise. Items marked **unverified** could not be confirmed from the repo.
Paths are relative to the repo root.

**Fixture mode and app-level capture are provided** (sections 3 and 4); the app supplies its states.
**The guide comes from a separate package, `@jethac/onboarding`** (section 7): plan to wire it into
the shell.

## Stack

| Item | Value |
|---|---|
| Package | One npm package, `@jethac/forge` 0.1.0 (MIT, `"type": "module"`, ESM only). Not on the npm registry (`docs/status.md`: "no npm registry release is claimed"); taken by git commit |
| Entry points used by a UI | `@jethac/forge/ui`, `@jethac/forge/ui/styles.css`, `@jethac/forge/viewports`, `@jethac/forge/host`, `@jethac/forge/client`, `@jethac/forge/contracts` |
| Peer dependencies | `react ^19.2.0`, `react-dom ^19.2.0` (repo and example pin `19.2.8`) |
| Runtime dependencies | `lucide-react 1.41.0`, `three 0.185.1`, `flatbuffers 25.9.23` (all external to the bundle) |
| Language and build | TypeScript `7.0.2` (`target` ES2022, `moduleResolution: Bundler`, `jsx: react-jsx`, `strict`), Vite `8.2.2`, `@vitejs/plugin-react 6.1.1` |
| Node | `engines.node >= 24.15.0` (CI uses 24.15.0). Node runs build tooling only |
| Tests | Vitest `5.0.0`, jsdom `30.0.1`, `@testing-library/react 16.3.3`, `@testing-library/user-event 14.6.7`, `@testing-library/jest-dom 7.0.1`; in a real browser `@playwright/test 1.63.0` |
| Desktop host | Tauri 2: `@tauri-apps/api 2.11.1`, `@tauri-apps/cli 2.11.4`, crates `tauri 2.11.0`, `tauri-build 2.6.0`, plus `jethac-forge-host-tauri` (dir `crates/tools-frontend-host-tauri`) |
| Targets | Browser (Vite dev server) and Tauri desktop webview. CI runs Linux (ubuntu-24.04) only |
| Source layout | `packages/ui/src`, `packages/viewports/src`, `packages/host/src`, `packages/client/src`. The `@tools-frontend/*` names in `packages/*/package.json` are private workspaces; never import them |

Pin one reviewed 40-character commit in both ecosystems and commit both lockfiles
(`docs/adoption.md`). The npm git dependency runs `prepare` (`node scripts/build.mjs`: Vite library
build, then `tsc -p tsconfig.build.json`) on install, so the installing machine needs Node >= 24.15.

Reference app: `examples/workbench` (shell, docking, menus, palette, settings, toasts, window
host). Its six panels show one small synthetic project: a filtered parts list, `Viewport3D`,
`Viewport2D`, a scene outline, an inspector and an activity log.

## Starting a new app

`package.json` (dependency form from `docs/adoption.md`; the rest from `examples/workbench/package.json`):

```json
{
  "type": "module",
  "scripts": { "dev": "vite --host 127.0.0.1", "build": "npm run typecheck && vite build", "typecheck": "tsc --noEmit", "desktop": "tauri dev", "desktop:build": "tauri build" },
  "dependencies": { "@jethac/forge": "git+https://github.com/jethac/forge.git#FULL_COMMIT_SHA", "@tauri-apps/api": "2.11.1", "react": "19.2.8", "react-dom": "19.2.8" },
  "devDependencies": { "@tauri-apps/cli": "2.11.4", "@types/react": "19.2.18", "@types/react-dom": "19.2.7", "@vitejs/plugin-react": "6.1.1", "typescript": "7.0.2", "vite": "8.2.2" },
  "engines": { "node": ">=24.15.0" }
}
```

`vite.config.ts` (from the example): `plugins: [react()]`, `resolve: { dedupe: ['react',
'react-dom'] }`, `server: { port: 1420, strictPort: true }` (the `devUrl` in `tauri.conf.json` is
`http://127.0.0.1:1420`), `envPrefix: ['VITE_', 'TAURI_ENV_']`, `build: { outDir: 'dist',
emptyOutDir: true, target: 'es2022' }`. `index.html` needs this rule (Traps 1):

```html
<style>html, body, #root { height: 100%; margin: 0; }</style>
<div id="root"></div><script type="module" src="/src/main.tsx"></script>
```

`src/App.tsx`, cut down from `examples/workbench/src/App.tsx` (same names and prop shapes):

```tsx
import { ThemeProvider, ToastProvider, WorkspaceShell, createBrowserPreferenceAdapter, createNamedSlotLayout, useToast,
  type ActionPresentation, type DockCommand, type DockPanel, type MenuDefinition, type SettingsRegistration, type ThemeName } from "@jethac/forge/ui";
import "@jethac/forge/ui/styles.css";

const APP_ID = "my-app";
const preferenceAdapter = createBrowserPreferenceAdapter();
const panels: DockPanel[] = [
  { id: "library", title: "Library", content: <Library /> },
  { id: "view-3d", title: "3D", viewport: true, content: <Scene /> },   // viewport: true enables Space
  { id: "inspector", title: "Inspector", content: <Inspector /> },
];

export function App() { return <ToastProvider><Workbench /></ToastProvider>; }

function Workbench() {
  const { addToast } = useToast();
  const [theme, setTheme] = useState<ThemeName>("light");
  const [dockCommand, setDockCommand] = useState<DockCommand>();
  const actions: ActionPresentation[] = [
    { id: "view.layout.reset", label: "Reset Layout", group: "View",
      onInvoke: () => setDockCommand({ requestId: nextRequestId("reset"), kind: "reset" }) },
    { id: "view.theme.toggle", label: "Toggle Dark Mode", aliases: ["theme", "appearance"], group: "View",
      onInvoke: () => setTheme(theme === "dark" ? "light" : "dark") },
  ];
  const menus: MenuDefinition[] = [{ id: "view", label: "View", items: [
    { id: "view.reset", actionId: "view.layout.reset" }, { id: "view.sep", kind: "separator" },
    { id: "view.theme", actionId: "view.theme.toggle" } ] }];
  const settings: SettingsRegistration = { appId: APP_ID, version: 1, preferenceAdapter,
    categories: [{ id: "appearance", label: "Appearance", fields: [{ id: "theme", type: "enum", label: "Theme",
      scope: "device", defaultValue: "light", choices: [{ value: "light", label: "Light" }, { value: "dark", label: "Dark" }] }] }],
    appearance: { fieldId: "theme", onValueChange: (v) => { if (v === "light" || v === "dark") setTheme(v); } } };
  return (
    <ThemeProvider theme={theme}>
      <WorkspaceShell title="My app" theme={theme} panels={panels} actions={actions} menus={menus} settings={settings}
        docking={{ appId: APP_ID, preferenceAdapter, defaultLayout: createNamedSlotLayout(), windowHost: host }}
        dockCommand={dockCommand}
        onDockCommandResult={(r) => { if (r.status === "rejected") addToast(r.error ?? "Rejected", { type: "error" }); }}
        status="Ready" />
    </ThemeProvider>
  );
}
```

`createNamedSlotLayout()` arranges the six slot ids `library`, `view-3d`, `view-2d`, `objects`,
`inspector`, `bottom`; with other ids omit `defaultLayout` (all panels start as one tab group) or
pass your own `DockLayout`. `nextRequestId` and `host` are the app's (the example has both).

Desktop (optional). Create the window host **once, before React mounts** (`src/main.tsx`,
`src/host.ts` in the example): `createTauriWindowHost({ invoke, appId, projectId, panelIds,
captureLayout, onError })` when `"__TAURI_INTERNALS__" in window`, else `createBrowserWindowHost`
with the same options minus `invoke` (both from `@jethac/forge/host`); `host.dispose()` on
`beforeunload`. Rust side: dependency `jethac-forge-host-tauri = { git =
"https://github.com/jethac/forge.git", rev = "FULL_COMMIT_SHA" }` and
`tauri::Builder::default().plugin(jethac_forge_host_tauri::init())`
(`examples/workbench/src-tauri/src/lib.rs`). Capabilities, both over `"windows": ["main", "host-*"]`: `core:default` and
`tools-frontend-host:default`. A secondary window calls `await host.acceptPanels()` once its shell
is mounted (`host.identity.secondary`); `host.returnToMain()` is the explicit way back.

## 1. Components

From `@jethac/forge/ui` unless noted. Anything not listed is a custom widget.

| Group | Export | Purpose |
|---|---|---|
| Shell | `WorkspaceShell` | `<main class="atelier-shell">`: header (title, menu bar, `headerTools`, "Search commands" trigger, settings button), dock, status footer, palette, settings. Props `title`, `theme`, `nonce`, `actions` (required), `menus`, `settings`, `settingsAction`, `settingsOpen`/`onSettingsOpenChange`, `panels`, `docking`, `dockingHints`, `dockCommand`/`onDockCommandResult`, `onDockLayoutChange`, `headerTools`, `status`; legacy slots `library`, `view3d`, `view2d`, `objects`, `inspector`, `bottom` with `panelLabels`, `viewLabels`, `viewToolbars`, `initialLayout`, `onLayoutChange` |
| | `ThemeProvider` | Root tokens for auth/setup pages and body portals (`theme`, `nonce`) |
| Commands | `ActionPresentation` | The one action catalogue: `id`, `label`, `aliases`, `shortcut` (display only), `group`, `disabled`, `disabledReason`, `onInvoke` |
| | `MenuBar`, `MenuDefinition`, `MenuItem` | Menus resolving `actionId` against the catalogue; items `action`, `separator`, `submenu` (nested) |
| | `CommandPalette` | Cmd/Ctrl+K dialog; filters on `label` and `aliases`. The shell mounts it |
| | `ContextMenu` | Controlled flat menu at `position: {x, y} \| null`; no submenus; body portal |
| Layout | `DockWorkspace`, `DockPanel` | Drag-to-dock (tabs, splits, floating groups inside the workspace), keyboard resize, Move dialog, saved named layouts, tap-Space maximise and hold-Space hotbox on `viewport: true` panels, detach to a window through `windowHost`. `DockPanel`: `id`, `title`, `content`, `toolbar`, `viewport`, `minWidth`, `minHeight`. Per-panel error boundary ("Panel unavailable" / "Retry panel") |
| | Dock model helpers | `createNamedSlotLayout`, `normalizeLayout`, `activatePanel`, `movePanel`, `swapPanels`, `removePanel`, `resizeSplit`, `updateFloat`, `computeGeometry`, `clampRect`, `panelIds`, `tabs`; `loadLayoutLibrary`, `saveLayoutLibrary`; types `DockLayout`, `DockNode`, `DockTabs`, `DockSplit`, `DockFloat`, `DockingRegistration`, `DockPanelActivationRequest`, `DockWindowHost`, `DockCommand`, `DockCommandResult` |
| | `Panel`, `Toolbar` | Titled `<section>` with 30px header, `toolbar`, scrolling body; `role="toolbar"` row with a required `label` |
| Inputs | `Button`, `ButtonGroup` | `variant` primary, secondary, outline, ghost, danger, success; `size` xs..xl; `leftIcon`, `rightIcon`, `loading`, `fullWidth`, `iconOnly` |
| | `Input`, `Textarea`, `Select`, `Checkbox`, `Switch` | Labelled fields with `label`, `helperText`, `errorMessage`, `state`, `variant`, `size`. `Select` wraps a native `<select>` (`options`, `searchable`, `multiple`) |
| Overlays | `Modal`, `ConfirmModal` | Body-portal dialog: `isOpen`, `onClose`, `title`, `size` sm..4xl/full, `placement` center/right (drawer), `footer`, `closeOnEscape`, `closeOnOverlayClick`. Stacks; traps and restores focus. `ConfirmModal` adds `message`, `confirmText`, `cancelText`, `variant` default/danger, `loading` |
| | `ToastProvider`, `useToast`, `toast` | `addToast(message, { type, title, duration, dismissible, action, dedupeKey })`; `toast.success/error/warning/info`. Default 5000 ms; `duration: 0` stays until dismissed; timers pause on hover or focus |
| Settings | `SettingsScreen`, `SettingsRegistration` | Categories of `boolean`, `text`, `number`, `enum` fields with `scope` device/operator/project/document; search, defaults, reset, cancel; `extensionSections` for app-owned editors. Helpers `createBrowserPreferenceAdapter`, `createMemoryPreferenceAdapter`, `defaultSettingsDraft`, `loadSettingsDraft`, `loadSettingsDraftResult`, `saveSettingsDraft`, `validateSettingsDraft` |
| Canvases | `Viewport2D` (`/viewports`) | SVG paths: pan, zoom, pick, `tool` select/pan/draw, `renderOverlay`; controller `fitAll`, `fitBounds`, `setCamera`, `getCamera`, `screenToWorld`, `worldToScreen` |
| | `Viewport3D`, `ThreeViewportController` (`/viewports`) | Three.js `WebGLRenderer` + OrbitControls: `meshes`, `selectedIds`, `camera`, `grid`, `axes`, `gizmo`, `onPick`, `onTransform`; controller `updateMeshes`, `setSelection`, `fitAll`, `fitSelection`, `setCamera`, `setGizmo`, `dispose` |
| | Helpers (`/viewports`) | `triangulatePath`, `MeshScene`, `validateMesh`, `fitBounds2D`, `pathBounds`, `pickPath`, `zoomAt`, `validateCamera2D`, `validatePaths` |
| Windows | `createTauriWindowHost`, `createBrowserWindowHost` (`/host`) | `WindowHostSession`: `identity`, `ownedPanelIds`, `detachPanel`, `acceptPanels`, `returnToMain`, `endSession`, `dispose` |
| Transport | `createHttpBinaryTransport`, `OperationJournal` (`/client`) | Bounded binary HTTP; pending-operation journal |
| Fixtures | `defineFixtures`, `createFixtureSession`, `readFixtureRequest` | Launch into a named synthetic state from the URL (section 3) |
| Icons | `lucide-react` | Direct dependency; no Forge icon wrapper |

**Not provided - app builds it:** lists, tables, trees and any virtualised list; app-level tabs
outside the dock; popover and tooltip; empty-state, banner, callout and badge components; a
standalone spinner (only `Button loading`); a rich text or code editor; a nav bar or view
switcher. The Slint library has most of these (`KeyList`, `EmptyState`, `Banner`, `Popover`,
`ProseEditor`, `NavBar`); React does not.

## 2. Tokens

- Source: `packages/ui/src/tokens.ts`, `semanticTokens.light`, `.dark` and `.shared`, exported
  with `tokenCssText`, `rootTokenCssText(theme)` and type `ThemeName = "light" | "dark"`.
- Expressed as CSS variables named `--atelier-<token>` (the prefix is legacy; it is not
  `--forge-`). Colours `--atelier-color-<name>` for `canvas, surface, surface-raised,
  surface-hover, surface-sunken, text, text-muted, border, border-strong, border-subtle, accent,
  on-accent, accent-subtle, danger, success, warning, shadow, danger-subtle, warning-subtle,
  success-subtle, info-subtle, purple, purple-subtle, thread-1..thread-8`. Shared:
  `--atelier-space-1..6` (4, 8, 12, 16, 20, 24 px), `--atelier-radius` / `-radius-sm` (4px),
  `-radius-md` (6px), `-radius-lg` (8px), `--atelier-header-height` (38px), `--atelier-font-sans`
  (Inter, then system fonts), `--atelier-font-mono`.
- Where they apply: `WorkspaceShell` injects `tokenCssText`, scoped to `.atelier-shell` and
  `.atelier-shell[data-theme="dark"]`. `ThemeProvider` adds a `:root` block so `Modal`, toasts and
  `ContextMenu` (portals under `document.body`) get them too.
- Light/dark: the `theme` prop on **both** `ThemeProvider` and `WorkspaceShell`. No built-in
  system-theme detection; the example's `useSystemDark` reads `prefers-color-scheme`.
- Type: no size or weight tokens. The shell sets `font: 12px/1.35 var(--atelier-font-sans)`;
  dialogs and toasts use 14px/1.5.
- Motion: no tokens. Stylesheets disable transitions under `prefers-reduced-motion: reduce`.
- **What can't be themed:** `semanticTokens` is `as const` with no override prop; an app palette
  means redeclaring `--atelier-*` after the injected styles (**unverified**, no example does it)
  or a Forge change. The Inter font file is not bundled for React (no `@font-face` in
  `packages/`): load Inter yourself or get the system fallback. `Viewport2D`, `Viewport3D` and
  their buttons use hard-coded dark colours (`#161c23` background) and ignore the theme. The
  palette and settings backdrops are a literal `rgba(9,30,66,.28)` in both themes.

## 3. Fixture mode

`?fixture=1&state=<name>&theme=<light|dark>` launches an app into a named synthetic state. The
library reads the URL and signals when the page has settled; the app registers its states. Without
`state` the registry's `defaultState` opens (else the first one); without `theme`, light. An unknown
state or theme is an error, not a fallback.

```ts
// src/fixtures.ts
import { createFixtureSession, defineFixtures } from "@jethac/forge/ui";

export const fixtures = defineFixtures<AppState>({
  states: {
    fresh: { data: () => EMPTY },
    populated: { data: ({ now, random }) => sampleState(now(), random) },
    palette: {
      data: ({ now, random }) => sampleState(now(), random),
      steps: [   // optional; run in order after the first render has settled
        () => document.querySelector<HTMLButtonElement>('[aria-label="Search commands"]')!.click(),
        async ({ waitFor }) => { await waitFor(() => document.querySelector('[role="dialog"]')); },
      ],
    },
  },
});
export const openFixture = () => createFixtureSession(fixtures);

// src/main.tsx
const fixture = import.meta.env.MODE === "production" ? null : (await import("./fixtures")).openFixture();
createRoot(container).render(<App initialState={fixture?.data} initialTheme={fixture?.theme}
  preferenceAdapter={fixture?.preferenceAdapter} now={fixture?.now} random={fixture?.random}
  onViewportReady={fixture?.hold("3D viewport")} />);
void fixture?.settle({ root: container });
```

| Part of the session | Use |
|---|---|
| `data`, `theme`, `name` | Initial state. `createFixtureSession` returns null when the URL has no `fixture=1`, so every use is optional |
| `preferenceAdapter` | A new `createMemoryPreferenceAdapter()`: no saved layout, setting or dismissed hint. Pass it to both `docking` and `settings` |
| `now`, `random` | Fixed clock (2026-01-15T09:00:00Z) and seeded generator with the shapes of `Date.now` and `Math.random`; set `now` and `seed` on the registry to change them. Nothing global is patched, so the app must take its time and randomness from these |
| `hold(label)` | Delays the ready signal until the returned function is called. Take it before rendering; release it from a viewport's `onReady` or when async data has arrived |
| `settle({ root, timeoutMs })` | Call once, after `render`. Waits for content in `root`, for the holds and for 3 animation frames without a DOM change; runs the steps, settling after each; waits for fonts. Each wait is limited to 10 s by default |

The page reports on `<html>`: `data-ready` is `pending`, `true` or `error` (with the reason in
`data-ready-error`), and `data-fixture-states` is a JSON array of the registered names, which is how
the capture script finds them. State names are lower-case words joined by hyphens.

Give a fixture no window host. Keep fixtures out of the shipped bundle with the `MODE` check above:
Vite replaces it at build time and drops the import. Dev servers and `vite build --mode fixture`
have them. `examples/workbench` registers `fresh`, `empty`, `populated`, `dense` and `palette`
(`src/fixtures.ts`).

```sh
npm ci && npm run example:install            # at the repo root; the example has its own lockfile
cd examples/workbench
npm run preview:fixture -- --port 4190       # then /?fixture=1&state=populated&theme=dark
```

`npm run dev` serves the same URLs at `http://127.0.0.1:1420`.

## 4. Capture

`scripts/capture-app.mjs` builds an app with `--mode fixture` into a temporary directory, serves it,
and writes one PNG per state x theme x size with headless Chromium. It needs no display and no GPU.
CI runs it and uploads the PNGs as the `workbench-captures` artifact.

```sh
npm ci && npm run example:install
npm run browser:install                      # once per Playwright version; see below
npm run capture:workbench                    # captures/workbench/<state>-<theme>-<width>x<height>.png
```

`capture:workbench` covers 5 states, 2 themes and 3 sizes: 800x520 (the smallest window
`tauri.conf.json` allows), 1280x800 (its default) and 1920x1080. For another app, install
`playwright-core` 1.63.0 next to its Vite; the script ships in the package:

```sh
npm install -D -E playwright-core@1.63.0
npx playwright-core install chromium         # not run in this form; the root script is the same installer
node node_modules/@jethac/forge/scripts/capture-app.mjs --sizes 800x520,1280x800
```

| Option | Default |
|---|---|
| `--root <dir>` / `--url <url>` | Build and serve the Vite app in the current directory / capture an app that is already served |
| `--mode`, `--out` | `fixture`, `captures` |
| `--states`, `--themes`, `--sizes` | Every registered state, `light,dark`, `1280x800` |
| `--jobs` | Half the CPUs, at most 4. Each job is its own browser |

It exits non-zero when a state reports an error, throws, or never becomes ready.

**The browser.** `npm run browser:install` runs `playwright install chromium` from the pinned
`@playwright/test 1.63.0`, so the revision always matches. Extra flags follow `--`: `--only-shell`
leaves out the full browser that `--headed` needs, and `--with-deps` also installs system libraries
(Linux, needs root; CI uses both, `--with-deps` was only run there). The download goes to `~/.cache/ms-playwright` on Linux, or to
`PLAYWRIGHT_BROWSERS_PATH`. `tests/parity` pins the same version and uses the same browser.

**WebGL.** `scripts/browser-options.mjs` launches Chromium with `--disable-gpu
--enable-unsafe-swiftshader`, so `Viewport3D` is drawn by SwiftShader on the CPU everywhere. It also
fixes the scale, locale, time zone and reduced motion. Fonts still come from the machine: Inter is
not bundled for React, so compare captures only between machines with the same fonts.

Capture of the real Tauri window is **not provided**; the Vite build in Chromium stands in for it.

The component harness, `tests/parity`, is separate: 21 component scenarios
(`tests/parity/scenarios.json`) in Chromium and in Slint, compared with `pixelmatch`. CI does not
run it, and `compare.mjs` always exits 0.

```sh
# in tests/parity, after `npm ci` at the root and `npm ci` here
node capture.mjs --out renders/react --only modal
tests/parity/run.sh            # not run here: Slint under xvfb + React + compare
```

## 5. Driving and testing

Two suites. Vitest + jsdom + Testing Library covers components and logic; Playwright covers what
needs layout, a pointer or WebGL, against the fixture build of `examples/workbench`.

`vitest.config.ts` to copy: `environment: 'jsdom'`, `setupFiles: ['./tests/setup.ts']` (imports
`@testing-library/jest-dom/vitest`, `afterEach(cleanup)`), `restoreMocks: true`, plugin `react()`.

| Need | Call (from `packages/ui/src/*.test.tsx`) |
|---|---|
| Find | `screen.getByRole("button", { name: "Layouts" })`, `getByRole("separator", { name: "Resize columns" })`, `getByLabelText("Layout name")`, `within(dialog)` |
| Find a dock panel | `container.querySelector('[data-dock-panel="<panel id>"]')` (also `data-viewport`, `data-floating`, `data-maximized`) |
| Click and type | `userEvent` from `@testing-library/user-event`; `fireEvent.click`, `fireEvent.change` |
| Keys and pointer | `fireEvent.keyDown(el, { key: "ArrowRight" })`, `fireEvent.pointerMove(el, { clientX, clientY })` |
| Settle | `await act(async () => {})`, `waitFor(...)`; `vi.useFakeTimers()` for the hotbox delay and toast timers |
| Fresh state | `createMemoryPreferenceAdapter()` |
| Run an action | Call the `onInvoke` of the catalogue entry, or click its menu item / palette option |
| Dock from code | `dockCommand={{ requestId, kind: "activate", panelId }}` and read `onDockCommandResult` |

Stable accessible names to drive: `Search commands`, `Workspace settings`, `Command palette`,
`Commands` (listbox), `Settings`, `Search settings`, `Application menus`, `Docking workspace`,
`Layouts`, `Saved layout`, `Layout name`, `Move <panel title>`, `Maximize <panel title>`,
`Hotbox`, `Close modal`, `Dismiss`, `Application status` (find this one by label: a `<footer>` inside
`<main>` has no `contentinfo` role).

The browser suite is `tests/browser/*.spec.ts` with `playwright.config.ts`. It covers dropping a dock
tab into another group and on a panel's edge, tap-Space maximise and hold-Space hotbox, `Viewport3D`
mounting, drawing and resizing, `Viewport2D` fitting and picking, the command palette, theming, a
clean relaunch, and the 800x520 window in every content state. Patterns to copy:

| Need | How (`tests/browser`) |
|---|---|
| Open a state | `openFixture(page, { state, theme })`: `goto`, then `expect(html).toHaveAttribute('data-ready', 'true')`. No sleeps; everything after that is a retrying assertion |
| Page errors | The `test` in `fixture.ts` fails any test whose page threw |
| Drag a dock tab | `page.mouse` down on `getByRole('tab')`, `move(x, y, { steps: 5 })`, assert the drop label (`Add as tab`, `Dock left`), `up`. Within 24% of an edge splits; the middle adds a tab |
| Tap or hold Space | `page.clock.install()` and `pauseAt()` after the page is ready, hover the viewport, then `runFor(250)` between key down and up |
| Is the canvas blank? | Copy it with `drawImage` inside `requestAnimationFrame`, right after the viewport drew; later the buffer is gone (`preserveDrawingBuffer` is off) |

```sh
npm ci
RUSTUP_TOOLCHAIN=stable npm test     # vitest run; packages/host/src/cross-language.test.ts spawns cargo
npm run typecheck                    # tsc --noEmit
npm run build
npm test -- packages/ui              # one package

npm run example:install              # once: the example's own dependencies
npm run browser:install              # once: section 4
npm run test:browser                 # builds the library, then the fixture build, then playwright test
npx playwright test -g "hotbox"      # some tests, without rebuilding the library
```

The example imports the library from `dist/`, so after a change in `packages/` rebuild before
`npx playwright test`. The suite serves on port 4187 (`FORGE_BROWSER_PORT` to change it). A failure
leaves a screenshot and a trace in `test-results/`.

CI (`.github/workflows/ci.yml`): job `frontend` runs `npm ci`, `cargo +stable build --locked -p
jethac-forge-host-tauri --example host_codec_roundtrip`, `npm test`, `npm run typecheck`, `npm run
build`; job `frontend-browser` installs the example and Chromium, runs `npm run test:browser` and
`npm run capture:workbench`, and uploads the captures. There is no lint or format step for
TypeScript. An app needs its own `vitest run`, `tsc --noEmit` and browser suite.

## 6. Accessibility

What the library sets (read from source):

- Roles: menu bar `menubar` / `menu` / `menuitem`; palette `dialog` + `aria-modal` with a
  `searchbox` and a `listbox` of `option`s driven by `aria-activedescendant`; settings `dialog` +
  `aria-modal`; `Modal` `dialog` + `aria-modal`; dock tabs `tablist` / `tab` with `aria-selected`;
  split handles and the floating resize handle `separator` with `aria-valuenow/min/max`, focusable
  and arrow-key driven; each dock panel an `<article tabIndex=0 aria-label={title}>`; `Switch`
  `role="switch"`; `Toolbar` `role="toolbar"`; `Viewport2D` `role="application"`.
- Disabled actions use `aria-disabled` (not `disabled`), stay visible, show `disabledReason` and
  cannot be invoked.
- Announcements: dock notices in `role="status" aria-live="polite"`; layout errors `role="alert"`;
  toasts `role="alert"` + `aria-live="assertive"` for errors, `role="status"` + `polite` otherwise.
- Focus: `Modal` traps Tab, locks body scroll and restores focus to the opener; nested modals
  stack. Palette, settings, menus, context menu and hotbox restore focus on close. Field errors
  set `aria-invalid` and `aria-describedby`.
- Naming: `Modal` takes `aria-labelledby`, then `aria-label`, then `title`; with none the name is
  `Dialog`. `Button iconOnly` keeps its children as a hidden label. Cmd/Ctrl+K, Space and menu
  keys ignore IME composition.

| Check | How |
|---|---|
| Names, roles, states | Testing Library role queries in Vitest (section 5) |
| Automated audit (axe or similar), contrast | **Not provided - app builds it** (no such dependency or test in the repo) |
| Screen reader, real IME | `tools/ui-harness` (Windows PowerShell over UI Automation) is only used in the repo against the Slint apps; use against a Tauri webview is **unverified** |
| Keyboard-only walk | Component tests cover menus, palette, dock resize and move, settings focus trap. A whole-app walk is the app's |

## 7. Guide mechanism

`@jethac/forge` ships no guide components for React: no anchor, tour, spotlight, checklist, help
drawer, hub or beacon exists in `packages/`, and the Guide Kit in this repo is Slint only. The
dock's one-line hint ("Drag tabs to dock · Space: maximize · Hold Space: menus", off with
`dockingHints={false}`) is the only onboarding element.

Use the separate package **`@jethac/onboarding`** (`github.com/jethac/onboarding`, MIT, 0.1.0),
a React port of the Slint Guide Kit. It reads the same manifest format (`schema_version: 1`,
schema shipped as `@jethac/onboarding/schema.json`), so one manifest can serve both shells; see
[stack-profile-slint.md](stack-profile-slint.md) section 7 for the fields. Everything below is from that package's README at
commit `c048d49` (2026-12-31). None of it was run here, and nothing in either repo shows it
wired into `WorkspaceShell`, so the Forge-specific rows are **unverified**.

```sh
npm install github:jethac/onboarding     # not on the npm registry; the git install builds itself
```

React >= 18, no other runtime dependencies. Import `@jethac/onboarding/styles.css`.

| Kit part | `@jethac/onboarding` | With the Forge shell |
|---|---|---|
| Setup | `createGuide(manifest, { store: localStorageGuideStore() })`, then `<GuideProvider controller={guide}>` around the app with `<GuideLayer />` inside it (renders every guide surface into `document.body`) | Put the provider inside `ThemeProvider`; pass its `theme` (`'light'`, `'dark'` or `'auto'`) from the same state as the shell's |
| Anchor | `<GuideAnchor id>` around the control (`display: contents`, measures its children), or `useGuideAnchor(id)` for a ref | Shell-owned controls (palette trigger, settings button, dock tabs) can't be wrapped; reach them by a ref or leave them out of tours (**unverified**) |
| Panel help | `<GuidePanel id>`; for tabs pass `active` and `onActivate` | Forge's dock owns panels: use `panelHost` on the provider instead, built on `dockCommand` `activate` and `data-dock-panel="<id>"` (**unverified**, no example) |
| Actions | `useGuideAction(id, handler)` returns the function to call | Wrap each `ActionPresentation.onInvoke` once so menus, palette, hotbox and context menu all report (**unverified**) |
| App events | `useGuide().recordEvent(id)` when the thing has happened | Same |
| Modals | `useGuideModal(open)` so the spotlight waits behind the app's own dialog | Forge `Modal` layers at 1000+ and toasts at 9999; set `--ob-z-index` to suit (**unverified**) |
| Practice | `practiceHook` on the provider: `enterSandbox`, `exitSandboxDiscard`, `isActionBlocked` | Same |
| Role layouts | `useGuideRoleLayout(layoutId, apply)` | `apply` sends a `dockCommand` |
| Progress | The store passed to `createGuide`; namespace `onboarding.guide` (not `forge.guide`); without a store it lasts until reload | A store over a `PreferenceAdapter` is the app's to write |
| Empty states | Text from the manifest's `empty_states` (`no_data_yet`, `filtered_empty`, `not_configured`, `permission_limited`); the component's name is **unverified** | Same |
| Theming | CSS custom properties under `.ob-root` (`--ob-color-accent`, `--ob-radius-lg`, `--ob-header-height`) | Map them to the `--atelier-*` tokens in section 2, or the guide won't match the shell |
| Coverage | `checkCoverage(guide.manifest, coverageEnvFromLive(guide, { eventIds, anchorIds }))` in a test after rendering the app; `formatCoverageError` | Run it in the app's Vitest suite |
| Tour runner | `runTourHeadless` walks a tour without a DOM | Same |
| No React | `@jethac/onboarding/core`: manifest, state machine, placement, search and coverage with no React or DOM | |

Limits to plan around:

- Its tests run in jsdom with mocked geometry, so "the card never covers its target at the
  smallest window" is not proven in a real layout. Check tours in a real browser against the
  fixture build.
- The manifest is the same strict format as the Slint kit's, so the same gaps apply: no journey
  id, start state or per-step input on a tour (issue #5).
- Behaviour that differs from the Slint kit is listed in its README under "Differences from
  Forge's Guide Kit" (steps whose panel can be brought forward count as mountable; "Mark done"
  on checklist items with no trigger; anchors in viewport coordinates).

## 8. Traps

| # | Trap | Fix |
|---|---|---|
| 1 | `WorkspaceShell` in a shrink-to-fit box (flex row item without a basis, `inline-block`, float, `position: absolute` without insets, a `place-items` centred cell): the dock stays 1200x720 and ignores window growth | `html, body, #root { height: 100%; margin: 0; }` and mount the shell directly |
| 2 | Unstyled shell | `import "@jethac/forge/ui/styles.css"` explicitly; the built `ui` entry does not pull it in |
| 3 | `file:` dependency on a checkout: `dist/` is missing because `file:` does not run `prepare` | `npm ci && npm run build` at the Forge root first. A git dependency does run `prepare` and needs Node >= 24.15 on PATH (`engines` only warns on an older one) |
| 4 | Dialogs, toasts and context menus unthemed: they portal to `document.body`, outside `.atelier-shell` | Wrap the app in `ThemeProvider` and give it and `WorkspaceShell` the same `theme` (and CSP `nonce`) |
| 5 | Legacy names: CSS classes `atelier-*`, variables `--atelier-*`, storage key `tools-frontend:settings:...`, Tauri permission `tools-frontend-host:default`. These are kept on purpose; the import is `@jethac/forge/ui` and the plugin call is `jethac_forge_host_tauri::init()` | Do not rename the retained identifiers; `docs/migration-from-jethaforge.md` lists them |
| 6 | `shortcut` on an action is only printed in menus and the palette; the shell binds nothing but Cmd/Ctrl+K | The app registers its own key handlers and keeps the `shortcut` text in step |
| 7 | Space is taken over viewports (tap maximises, hold opens the hotbox); it is ignored in inputs, buttons, dialogs, menus and during IME composition | Don't bind Space in a viewport tool. Set `viewport: true` on a panel that should get it; `docking.hotboxDelayMs` is 100 to 2000 (default 250) |
| 8 | A `DockCommand` with a reused `requestId` is ignored | Fresh id per request: printable ASCII, 1 to 128 characters. Results are `applied`, `rejected` or `superseded` |
| 9 | Window host created in an effect is created twice under StrictMode | Create it once before `createRoot`; `host.dispose()` on `beforeunload`. A failed host is not fatal: run single-window and warn |
| 10 | Tauri capability scoped to `main` only: detached windows cannot reach the host | `"windows": ["main", "host-*"]` on both `core:default` and `tools-frontend-host:default` |
| 11 | Per-window panel sets | Register **all** panels in every window; the host's `ownedPanelIds` decides what mounts. Panel transfer moves ownership, not documents: sync project state through the app's own authority |
| 12 | A panel's React host is never remounted by docking, tabbing, floating or maximising; inactive tabs are hidden, not unmounted. Its error boundary covers `content` only | Renderers observe their container size; don't rely on mount effects to refresh. Errors in toolbars, event handlers and async work are the app's to catch |
| 13 | `toast.*` with no `ToastProvider` logs "Toast provider not mounted" and shows nothing; toast action buttons are held back while an `aria-modal` dialog is visible | Mount `ToastProvider` at the root; don't put a required action only in a toast |
| 14 | Settings: device and operator fields persist through `preferenceAdapter`; project and document fields go **only** to `onSave`. Draft values are `boolean \| string` (numbers are strings until saved) | Supply `onSave` whenever such fields exist; validate with `validateSettingsDraft` |
| 15 | `Viewport3D` copies and replaces all mesh buffers on every `meshes` change; `Viewport2D` is SVG with CPU picking. No performance figure exists for either | Publish a new array only when data changes; measure before streaming at frame rate; sample curves yourself (`Viewport2D` draws polylines and closed rings, no Bézier) |
| 16 | jsdom tests prove nothing about WebGL, real pointer gestures, layout or `ResizeObserver` | Check viewports and drag-docking in a real browser against the fixture build (section 5) |
| 17 | Blocking the UI thread | Long work belongs in the Rust/Python side behind the app's transport. The reusable job, worker supervision and reconnect layers are listed as open in `docs/status.md`: **app builds them** |
| 18 | Browser multi-window uses a same-origin popup broker that dies with the original opener; direct drag into a sibling window and restoring OS window positions are not implemented | Treat native windows as a Tauri feature; offer "Move to new window" and `returnToMain()` |
| 19 | CSP: the example sets `"csp": null`. `nonce` covers the two injected `<style>` tags only; the dock and viewports also use inline `style` attributes. `docs/housecat-adoption-ui.md` says CSP acceptance is not established | Behaviour under a strict `style-src` is **unverified**; test the real policy early |
| 20 | `styles.css` has an `@media (max-width: 860px)` block for `atelier-mobile-views` classes that no component renders | Desktop widths only; narrow windows make the dock scroll rather than squeeze panels below their minima |
| 21 | A viewport fits its content as it mounts, but inside the dock it does not have its final size until after the first render, and resizing keeps the zoom. `Viewport2D` therefore opens cropped in a small window | Call `controller.fitAll()` again two animation frames after `onReady` (`fitAfterLayout` in `examples/workbench/src/panels.tsx`) |

## Gaps an app-building pipeline must fill

| Pipeline need | React side of Forge | Build |
|---|---|---|
| Guide (tours, checklist, help, topics, beacons) | Not in `@jethac/forge`; provided by `@jethac/onboarding` | The wiring to the shell: panel host over the dock, action catalogue wrapper, token mapping, preference-backed store |
| Honest empty states | Not in `@jethac/forge`; text and kinds come from `@jethac/onboarding` | Placement per surface, styled with the shell's tokens |
| Fixture mode | Provided: `defineFixtures`, `createFixtureSession` | The app's states and synthetic cast, and passing the session to the app |
| Capture of every state | Provided: `scripts/capture-app.mjs`. No capture of the Tauri window, no pixel comparison between runs | The list of sizes; a baseline comparison if wanted |
| Real-browser driving | Provided for the shell: `tests/browser` against `examples/workbench` | The app's own Playwright suite on the same helpers |
| Tour runner, card-overlap check | Nothing in a real browser | Playwright tests that walk the guide in the fixture build |
| Lists, tables, trees, virtualisation | Nothing | Custom widgets or a third-party library, styled with `--atelier-*` |
| Popover, tooltip, banner, badge, spinner, app tabs, nav bar | Nothing | Custom widgets |
| Keyboard shortcuts | Display text only | A key-binding layer over the action catalogue |
| App palette, type scale, motion tokens, themed viewports | Fixed light/dark palette; no type or motion tokens; viewports hard-coded dark | Override `--atelier-*` (unverified), add app-level variables; viewports need a Forge change |
| Accessibility audit and contrast check | Nothing | axe (or similar) in the app's browser suite; contrast script over the tokens |
| Long jobs, progress, cancel, reconnect | Journal and transport only | App job layer and its progress UI |
| TypeScript lint and format | No config in the repo | The app's own |
| Whole-app React example with real content | `examples/workbench`: one small synthetic project, kept in memory | Persistence, a backend and larger content are the app's |
