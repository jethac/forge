# Migrating from `jethaforge` to `jethac/forge`

Forge was previously developed under `github.com/splatterfacegames/jethaforge` and `github.com/jethac/tools-frontend-stack`. It now lives at **[github.com/jethac/forge](https://github.com/jethac/forge)**.

This guide maps every renamed identifier, documents the legacy identifiers intentionally retained for binary/schema/runtime compatibility, and provides copy-pasteable upgrade diffs for consumers.

---

## Summary of Renames

### Repository & Brand

| Item | Old | New |
| --- | --- | --- |
| Brand | `jethaForge` / `jethaforge` | **Forge** |
| Git repository | `https://github.com/splatterfacegames/jethaforge.git`<br>`https://github.com/jethac/tools-frontend-stack.git` | `https://github.com/jethac/forge.git` |

### npm Package

| Item | Old | New |
| --- | --- | --- |
| Root npm package | `@jethac/tools-frontend-stack` | `@jethac/forge` |
| Subpath exports | `@jethac/tools-frontend-stack/*` | `@jethac/forge/*` |

### Slint Library & Build Link

| Item | Old | New |
| --- | --- | --- |
| Slint library alias | `@jethaforge` | `@forge` |
| `SLINT_LIBRARY_NAME` | `"jethaforge"` | `"forge"` |
| Cargo `links` key | `tools_frontend_slint` | `jethac_forge_slint` |
| Dependent build script env var | `DEP_TOOLS_FRONTEND_SLINT_UI` | `DEP_JETHAC_FORGE_SLINT_UI` |

### Rust Crate Names & Library Names

Crate package names are prefixed with `jethac-forge-` to avoid colliding with unrelated `forge-*` crates (e.g., Foundry or Minecraft Forge).

| Old Package Name | New Package Name | New Rust Library Name | Directory (unchanged) |
| --- | --- | --- | --- |
| `tools-frontend-contracts` | `jethac-forge-contracts` | `jethac_forge_contracts` | `crates/tools-frontend-contracts` |
| `tools-frontend-runtime-contracts` | `jethac-forge-runtime-contracts` | `jethac_forge_runtime_contracts` | `crates/tools-frontend-runtime-contracts` |
| `tools-frontend-artifact-contracts` | `jethac-forge-artifact-contracts` | `jethac_forge_artifact_contracts` | `crates/tools-frontend-artifact-contracts` |
| `tools-frontend-geometry-contracts` | `jethac-forge-geometry-contracts` | `jethac_forge_geometry_contracts` | `crates/tools-frontend-geometry-contracts` |
| `tools-frontend-geometry` | `jethac-forge-geometry` | `jethac_forge_geometry` | `crates/tools-frontend-geometry` |
| `tools-frontend-mesh` | `jethac-forge-mesh` | `jethac_forge_mesh` | `crates/tools-frontend-mesh` |
| `tools-frontend-store` | `jethac-forge-store` | `jethac_forge_store` | `crates/tools-frontend-store` |
| `tools-frontend-workers` | `jethac-forge-workers` | `jethac_forge_workers` | `crates/tools-frontend-workers` |
| `tools-frontend-host-tauri` | `jethac-forge-host-tauri` | `jethac_forge_host_tauri` | `crates/tools-frontend-host-tauri` |
| `tools-frontend-slint` | `jethac-forge-slint` | `jethac_forge_slint` | `crates/tools-frontend-slint` |
| `tools-frontend-slint-parity` | `jethac-forge-slint-parity` | *(binary)* | `tests/parity/slint-render` |

---

## Retained Legacy Identifiers (Do Not Change)

To preserve binary wire compatibility, frozen release manifests, and existing Python/Tauri runtimes, the following identifiers intentionally remain unchanged:

| Category | Retained Identifiers | Reason |
| --- | --- | --- |
| Crate directory paths | `crates/tools-frontend-*` | Frozen release manifests (`schemas/releases/codec-v1/manifest.json`, `common-v1/manifest.json`, `codec-v2/manifest.json`) pin exact file paths and SHA-256 digests under `crates/tools-frontend-contracts/`. Automated tests (`catalog.test.ts`, `codec-v2.test.ts`, `codec_v2_test.py`) verify these byte-for-byte. |
| Frozen release manifests | `schemas/releases/*/manifest.json` | Point-in-time release captures. `codec-v1`, `common-v1`, and `codec-v2` are verified byte-for-byte in CI; historical capture manifests (`tools-artifact-payloads-v1`, `tools-geometry-v1`) record pre-rename package names and hashes as released. |
| FlatBuffers wire namespaces | `tools-frontend/artifacts/v1`, `tools-frontend/runtime/v1`, `tools-frontend/geometry/v1`, `tools-frontend/common/v1`, `ToolsFrontend.*` | Binary schema/wire compatibility across Rust, TypeScript, and Python. |
| Python import packages | `tools_frontend_contracts`, `tools_frontend_worker`, `tools_frontend_documents`, `tools_frontend_artifact_contracts`, `tools_frontend_geometry_contracts` | Avoids breaking Python workers and tooling importing through the npm subpath entrypoints. |
| Tauri plugin ID & storage key | Plugin ID `tools-frontend-host`, Cargo `links = "tauri-plugin-tools-frontend-host"`, capability `tools-frontend-host:default`, browser storage prefix `tools-frontend-host:` | Runtime IPC and persisted recovery-state compatibility. |
| React CSS classes and variables | `atelier-*`, `--atelier-*` | Consuming apps style against them. |
| Browser storage keys | `tools-frontend:settings:<appId>:v<version>`, `tools-frontend:operation-journal:v1:*` | Renaming them would lose saved settings and pending operations. |
| Environment variables | `TOOLS_FRONTEND_WORKER_PACKAGE`, `TOOLS_FRONTEND_PYTHON`, `TOOLS_FRONTEND_FIXTURE_TRACE` | Shared between CI and Rust subprocess tests. |
| Private workspace packages | `@tools-frontend/*`, `@jethac/tools-frontend-host` | Marked `"private": true`; never published or imported by external consumers. |

---

## Consumer Migration Diffs

### 1. JavaScript / TypeScript (`package.json` & imports)

```diff
 {
   "dependencies": {
-    "@jethac/tools-frontend-stack": "git+https://github.com/jethac/tools-frontend-stack.git#<OLD_SHA>"
+    "@jethac/forge": "git+https://github.com/jethac/forge.git#<NEW_SHA>"
   }
 }
```

```diff
-import { WorkspaceShell } from '@jethac/tools-frontend-stack/ui';
-import '@jethac/tools-frontend-stack/ui/styles.css';
-import { createTauriWindowHost } from '@jethac/tools-frontend-stack/host';
-import { Viewport3D } from '@jethac/tools-frontend-stack/viewports';
+import { WorkspaceShell } from '@jethac/forge/ui';
+import '@jethac/forge/ui/styles.css';
+import { createTauriWindowHost } from '@jethac/forge/host';
+import { Viewport3D } from '@jethac/forge/viewports';
```

### 2. Rust Dependencies (`Cargo.toml`)

```diff
 [dependencies]
-tools-frontend-contracts = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-runtime-contracts = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-host-tauri = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-geometry = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-mesh = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-store = { git = "https://github.com/jethac/tools-frontend-stack.git", rev = "<OLD_SHA>" }
-tools-frontend-slint = { git = "https://github.com/splatterfacegames/jethaforge.git", rev = "<OLD_SHA>" }
+jethac-forge-contracts = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-runtime-contracts = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-host-tauri = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-geometry = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-mesh = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-store = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
+jethac-forge-slint = { git = "https://github.com/jethac/forge.git", rev = "<NEW_SHA>" }
```

### 3. Rust Source Imports

```diff
-use tools_frontend_contracts::common_codec;
-use tools_frontend_host_tauri::init;
-use tools_frontend_slint::{Action, Commands, ShellWindow, ThemeName};
+use jethac_forge_contracts::common_codec;
+use jethac_forge_host_tauri::init;
+use jethac_forge_slint::{Action, Commands, ShellWindow, ThemeName};
```

```diff
-tools_frontend_slint::shell_window!(AppWindow);
+jethac_forge_slint::shell_window!(AppWindow);
```

### 4. Slint `build.rs` & `.slint` Files

```diff
 fn main() {
     let ui = std::path::PathBuf::from(
-        std::env::var_os("DEP_TOOLS_FRONTEND_SLINT_UI")
-            .expect("tools-frontend-slint exports its Slint library"),
+        std::env::var_os("DEP_JETHAC_FORGE_SLINT_UI")
+            .expect("jethac-forge-slint exports its Slint library"),
     );
     let config = slint_build::CompilerConfiguration::new()
-        .with_library_paths(std::collections::HashMap::from([("jethaforge".to_string(), ui)]));
+        .with_library_paths(std::collections::HashMap::from([("forge".to_string(), ui)]));
     slint_build::compile_with_config("ui/app.slint", config).unwrap();
 }
```

```diff
-import { WorkspaceShell, Panel, Label, Theme } from "@jethaforge";
-export { Theme, ShellRuntime } from "@jethaforge";
+import { WorkspaceShell, Panel, Label, Theme } from "@forge";
+export { Theme, ShellRuntime } from "@forge";
```

### 5. Tauri Permissions

Note that the Tauri plugin ID (`tools-frontend-host`) and its default capability (`tools-frontend-host:default`) remain unchanged. If you reference the autogenerated command permissions by crate package name:

```diff
-tools-frontend-host-tauri:allow-exchange
-tools-frontend-host-tauri:deny-exchange
+jethac-forge-host-tauri:allow-exchange
+jethac-forge-host-tauri:deny-exchange
```

### 6. Git Remote Update (for existing checkouts)

```bash
git remote set-url origin https://github.com/jethac/forge.git
```
