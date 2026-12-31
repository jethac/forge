import { useCallback, useEffect, useMemo, useReducer, useState } from "react";
import type { WindowHostSession } from "@jethac/forge/host";
import {
  ThemeProvider,
  ToastProvider,
  WorkspaceShell,
  createBrowserPreferenceAdapter,
  createNamedSlotLayout,
  useToast,
  type ActionPresentation,
  type DockCommand,
  type DockCommandResult,
  type MenuDefinition,
  type PreferenceAdapter,
  type SettingsRegistration,
  type ThemeName,
} from "@jethac/forge/ui";
import "@jethac/forge/ui/styles.css";
import { APP_ID, currentLayout, isTauri } from "./host";
import { createPanels, type PanelId } from "./panels";
import { EMPTY_WORKBENCH, SAMPLE_PROJECT, createPart, workbenchReducer, type WorkbenchState } from "./project";

type ThemeChoice = "system" | ThemeName;

const SETTINGS_VERSION = 1;
const browserPreferences = createBrowserPreferenceAdapter();

let requestSequence = 0;

function nextRequestId(prefix: string): string {
  requestSequence += 1;
  return prefix + "-" + Date.now().toString(36) + "-" + requestSequence.toString(36);
}

function resolveTheme(choice: ThemeChoice, systemDark: boolean): ThemeName {
  return choice === "system" ? (systemDark ? "dark" : "light") : choice;
}

function useSystemDark() {
  const [dark, setDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (event: MediaQueryListEvent) => setDark(event.matches);
    query.addEventListener("change", listener);
    return () => query.removeEventListener("change", listener);
  }, []);
  return dark;
}

export interface AppProps {
  host?: WindowHostSession;
  hostError?: string;
  /** The rest is what a fixture replaces (src/main.tsx); a normal launch leaves it out. */
  initialState?: WorkbenchState;
  initialTheme?: ThemeName;
  preferenceAdapter?: PreferenceAdapter;
  now?: () => number;
  random?: () => number;
  onViewport3DReady?: () => void;
}

export function App(props: AppProps) {
  return (
    <ToastProvider>
      <Workbench {...props} />
    </ToastProvider>
  );
}

function Workbench({
  host,
  hostError,
  initialState = EMPTY_WORKBENCH,
  initialTheme,
  preferenceAdapter = browserPreferences,
  now = Date.now,
  random = Math.random,
  onViewport3DReady,
}: AppProps) {
  const { addToast } = useToast();
  const systemDark = useSystemDark();
  const [themeChoice, setThemeChoice] = useState<ThemeChoice>(initialTheme ?? "system");
  const [dockCommand, setDockCommand] = useState<DockCommand>();
  const [state, dispatch] = useReducer(workbenchReducer, initialState);
  const { project, selectedId } = state;
  const theme = resolveTheme(themeChoice, systemDark);
  const secondary = host?.identity.secondary ?? false;

  // Restore the saved appearance choice. The settings screen keeps it current afterwards.
  useEffect(() => {
    let cancelled = false;
    preferenceAdapter
      .read(APP_ID, SETTINGS_VERSION)
      .then(({ values, error }) => {
        if (cancelled) return;
        if (error) {
          addToast(error.message, { type: "warning", title: "Could not load appearance settings" });
        }
        const saved = values.theme;
        if (saved === "system" || saved === "light" || saved === "dark") {
          setThemeChoice(saved);
        }
      })
      .catch((error) => {
        if (!cancelled) addToast(String(error), { type: "warning", title: "Could not load appearance settings" });
      });
    return () => {
      cancelled = true;
    };
  }, [addToast, preferenceAdapter]);

  // A secondary window takes ownership only once its shell is mounted and ready.
  useEffect(() => {
    if (!host?.identity.secondary) return;
    host
      .acceptPanels()
      .catch((error) => addToast(String(error), { type: "error", title: "Could not accept panels" }));
  }, [host, addToast]);

  useEffect(() => {
    if (hostError) {
      addToast(hostError, { type: "warning", title: "Window host unavailable", duration: 0 });
    }
  }, [hostError, addToast]);

  const openSample = useCallback(() => dispatch({ type: "open", project: SAMPLE_PROJECT, at: now() }), [now]);
  const addPart = useCallback(() => {
    if (project) dispatch({ type: "add", part: createPart(project, random), at: now() });
  }, [project, random, now]);
  const select = useCallback((id: string | null) => dispatch({ type: "select", id }), []);
  const toggleVisible = useCallback((id: string) => dispatch({ type: "toggle-visible", id }), []);

  const panels = useMemo(
    () => createPanels({ state, onOpenSample: openSample, onAddPart: addPart, onSelect: select, onToggleVisible: toggleVisible, onViewport3DReady }),
    [state, openSample, addPart, select, toggleVisible, onViewport3DReady],
  );

  // Each request needs a fresh ID. The workspace reports applied, rejected or superseded.
  const reveal = useCallback((panelId: PanelId) => {
    setDockCommand({ requestId: nextRequestId("reveal-" + panelId), kind: "activate", panelId });
  }, []);

  const onDockCommandResult = useCallback(
    (result: DockCommandResult) => {
      if (result.status === "rejected") {
        addToast(result.error ?? "The workspace rejected that request.", {
          type: "error",
          title: "Could not reveal panel",
        });
      }
    },
    [addToast],
  );

  const actions: ActionPresentation[] = useMemo(
    () => [
      { id: "project.open-sample", label: "Open Sample Project", group: "Project", onInvoke: openSample },
      {
        id: "project.add-part",
        label: "Add Part",
        aliases: ["new", "block"],
        group: "Project",
        disabled: !project,
        disabledReason: project ? undefined : "Open a project first.",
        onInvoke: addPart,
      },
      { id: "view.reveal.library", label: "Reveal Library", group: "View", onInvoke: () => reveal("library") },
      { id: "view.reveal.inspector", label: "Reveal Inspector", group: "View", onInvoke: () => reveal("inspector") },
      { id: "view.reveal.output", label: "Reveal Output", group: "View", onInvoke: () => reveal("bottom") },
      {
        id: "view.layout.reset",
        label: "Reset Layout",
        group: "View",
        onInvoke: () => setDockCommand({ requestId: nextRequestId("reset"), kind: "reset" }),
      },
      {
        id: "view.theme.toggle",
        label: "Toggle Dark Mode",
        aliases: ["theme", "appearance"],
        group: "View",
        onInvoke: () => setThemeChoice(theme === "dark" ? "light" : "dark"),
      },
      {
        id: "window.return",
        label: "Return Panels to Main Window",
        group: "Window",
        disabled: !secondary,
        disabledReason: secondary ? undefined : "Only available in a secondary window.",
        onInvoke: async () => {
          try {
            await host?.returnToMain();
          } catch (error) {
            addToast(String(error), { type: "error", title: "Return failed" });
          }
        },
      },
      {
        id: "help.about",
        label: "About This Example",
        group: "Help",
        onInvoke: () =>
          addToast(
            "Reference workbench on the shared tools frontend stack, running under the " +
              (isTauri() ? "native" : "browser") +
              " host.",
            { type: "info", title: "Example workbench" },
          ),
      },
    ],
    [host, secondary, theme, project, addToast, reveal, openSample, addPart],
  );

  const menus: MenuDefinition[] = useMemo(
    () => [
      {
        id: "project",
        label: "Project",
        items: [
          { id: "project.open-sample", actionId: "project.open-sample" },
          { id: "project.add-part", actionId: "project.add-part" },
        ],
      },
      {
        id: "view",
        label: "View",
        items: [
          { id: "view.library", actionId: "view.reveal.library" },
          { id: "view.inspector", actionId: "view.reveal.inspector" },
          { id: "view.output", actionId: "view.reveal.output" },
          { id: "view.sep", kind: "separator" },
          { id: "view.reset", actionId: "view.layout.reset" },
          { id: "view.theme", actionId: "view.theme.toggle" },
        ],
      },
      { id: "window", label: "Window", items: [{ id: "window.return", actionId: "window.return" }] },
      { id: "help", label: "Help", items: [{ id: "help.about", actionId: "help.about" }] },
    ],
    [],
  );

  const settings: SettingsRegistration = useMemo(
    () => ({
      appId: APP_ID,
      version: SETTINGS_VERSION,
      preferenceAdapter,
      categories: [
        {
          id: "appearance",
          label: "Appearance",
          fields: [
            {
              id: "theme",
              type: "enum",
              label: "Theme",
              description: "Follow the operating system or pick a fixed theme.",
              scope: "device",
              defaultValue: "system",
              choices: [
                { value: "system", label: "System" },
                { value: "light", label: "Light" },
                { value: "dark", label: "Dark" },
              ],
            },
          ],
        },
      ],
      appearance: {
        fieldId: "theme",
        onValueChange: (value) => {
          if (value === "system" || value === "light" || value === "dark") setThemeChoice(value);
        },
      },
    }),
    [preferenceAdapter],
  );

  const docking = useMemo(
    () => ({ appId: APP_ID, preferenceAdapter, defaultLayout: createNamedSlotLayout(), windowHost: host }),
    [preferenceAdapter, host],
  );

  const status = (
    <>
      {project ? `${project.name}: ${project.parts.length} parts` : "No project"}
      {selectedId ? "1 selected" : null}
      {host ? host.identity.windowId + " - project " + host.identity.projectId : "No window host"}
    </>
  );

  return (
    <ThemeProvider theme={theme}>
      <WorkspaceShell
        title={secondary ? "Workbench (secondary window)" : "Workbench"}
        theme={theme}
        panels={panels}
        actions={actions}
        menus={menus}
        settings={settings}
        docking={docking}
        dockCommand={dockCommand}
        onDockCommandResult={onDockCommandResult}
        onDockLayoutChange={(layout) => {
          currentLayout.current = layout;
        }}
        status={status}
      />
    </ThemeProvider>
  );
}
