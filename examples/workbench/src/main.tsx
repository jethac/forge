import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { bootstrapHost } from "./host";
import { PANEL_IDS } from "./panels";

// `?fixture=1&state=<name>&theme=<light|dark>` opens a synthetic state (src/fixtures.ts).
// The production bundle has no fixtures: the condition is a build-time constant.
const fixture = import.meta.env.MODE === "production" ? null : (await import("./fixtures")).openFixture();

// The host session is bound to this native window, so it is created exactly once
// before React mounts rather than inside an effect that StrictMode would replay.
// A fixture is a single window with no saved state, so it gets no host.
const { host, error } = fixture ? {} : await bootstrapHost(PANEL_IDS);

window.addEventListener("beforeunload", () => host?.dispose());

const container = document.getElementById("root");
if (!container) throw new Error("Missing #root container");

createRoot(container).render(
  <StrictMode>
    <App
      host={host}
      hostError={error}
      initialState={fixture?.data}
      initialTheme={fixture?.theme}
      preferenceAdapter={fixture?.preferenceAdapter}
      now={fixture?.now}
      random={fixture?.random}
      onViewport3DReady={fixture?.hold("3D viewport")}
    />
  </StrictMode>,
);

void fixture?.settle({ root: container });
