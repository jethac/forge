import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button, type DockPanel } from "@jethac/forge/ui";
import { Viewport2D, Viewport3D, type Viewport2DController, type Viewport3DController } from "@jethac/forge/viewports";
import { toFootprints, toMeshes, type Part, type WorkbenchState } from "./project";
import "./workbench.css";

/**
 * Panel IDs are stable identifiers persisted in saved layouts and carried across
 * window transfers. Every definition stays registered in every window so a panel
 * returned from a closed secondary can render. These IDs match the shared
 * named-slot default layout.
 */
export const PANEL_IDS = ["library", "view-3d", "view-2d", "objects", "inspector", "bottom"] as const;
export type PanelId = (typeof PANEL_IDS)[number];

export interface PanelContext {
  state: WorkbenchState;
  onOpenSample: () => void;
  onAddPart: () => void;
  onSelect: (id: string | null) => void;
  onToggleVisible: (id: string) => void;
  /** The 3D viewport has a renderer and its first camera. */
  onViewport3DReady?: () => void;
}

const NO_PARTS: readonly Part[] = [];

/**
 * A viewport fits its content as it mounts, but the dock only learns the window's size
 * after that first render. Fit once more when the panel has its real size: resize
 * observers run after a frame's callbacks, so that is the second frame from here.
 */
function fitAfterLayout(controller: { fitAll(): void }, then?: () => void) {
  requestAnimationFrame(() => requestAnimationFrame(() => {
    controller.fitAll();
    then?.();
  }));
}

function Empty({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return <div className="wb-empty"><p>{children}</p>{action}</div>;
}

function Library({ state, onOpenSample, onAddPart, onSelect }: PanelContext) {
  const [filter, setFilter] = useState("");
  if (!state.project) {
    return <Empty action={<Button size="sm" onClick={onOpenSample}>Open sample project</Button>}>No project is open.</Empty>;
  }
  if (!state.project.parts.length) {
    return <Empty action={<Button size="sm" onClick={onAddPart}>Add part</Button>}>This project has no parts yet.</Empty>;
  }
  const term = filter.trim().toLowerCase();
  const matches = state.project.parts.filter((part) => part.name.toLowerCase().includes(term));
  return (
    <>
      <input className="wb-filter" type="search" aria-label="Filter parts" placeholder="Filter parts" value={filter} onChange={(event) => setFilter(event.target.value)} />
      {matches.length ? (
        <ul className="wb-list" aria-label="Parts">
          {matches.map((part) => (
            <li key={part.id}>
              <button type="button" className="wb-row" aria-pressed={part.id === state.selectedId} title={part.name} onClick={() => onSelect(part.id)}>
                <span className="wb-swatch" style={{ background: part.color }} aria-hidden="true" />
                <span className="wb-row__name">{part.name}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : <Empty>No part matches “{filter}”.</Empty>}
    </>
  );
}

function Scene({ state, onSelect, onViewport3DReady }: PanelContext) {
  const { project, hiddenIds, selectedId } = state;
  const parts = project?.parts ?? NO_PARTS;
  // Publishing meshes replaces every buffer, so only do it when the parts change.
  const meshes = useMemo(() => toMeshes(parts, hiddenIds), [parts, hiddenIds]);
  const selectedIds = useMemo(() => (selectedId ? [selectedId] : []), [selectedId]);
  const controller = useRef<Viewport3DController | null>(null);
  // Child effects run first, so the viewport already holds the new project's meshes.
  useEffect(() => controller.current?.fitAll(), [project?.name]);
  return (
    <Viewport3D
      meshes={meshes}
      selectedIds={selectedIds}
      units="cm"
      onPick={(hit) => onSelect(hit?.entityId ?? null)}
      onReady={(ready) => {
        controller.current = ready;
        fitAfterLayout(ready, onViewport3DReady);
      }}
    />
  );
}

function Plan({ state, onSelect }: PanelContext) {
  const { project, hiddenIds, selectedId } = state;
  const parts = project?.parts ?? NO_PARTS;
  const paths = useMemo(() => toFootprints(parts, hiddenIds), [parts, hiddenIds]);
  const controller = useRef<Viewport2DController | null>(null);
  useEffect(() => controller.current?.fitAll(), [project?.name]);
  return (
    <Viewport2D
      paths={paths}
      selectedIds={selectedId ? [selectedId] : []}
      grid={{ spacing: 1 }}
      units="cm"
      onPick={(hit) => onSelect(hit?.entityId ?? null)}
      onReady={(ready) => {
        controller.current = ready;
        fitAfterLayout(ready);
      }}
    />
  );
}

function Objects({ state, onToggleVisible }: PanelContext) {
  if (!state.project?.parts.length) return <Empty>Nothing in the scene.</Empty>;
  return (
    <ul className="wb-list" aria-label="Scene objects">
      {state.project.parts.map((part) => {
        const visible = !state.hiddenIds.includes(part.id);
        return (
          <li key={part.id}>
            <button type="button" className="wb-row" aria-label={`${visible ? "Hide" : "Show"} ${part.name}`} title={part.name} onClick={() => onToggleVisible(part.id)}>
              <span className="wb-row__name">{part.name}</span>
              <span className="wb-row__note">{visible ? "Visible" : "Hidden"}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function Inspector({ state }: PanelContext) {
  const part = state.project?.parts.find(({ id }) => id === state.selectedId);
  if (!part) return <Empty>Select a part to see its properties.</Empty>;
  const facts: [string, string][] = [
    ["Name", part.name],
    ["Shape", part.shape === "block" ? "Block" : "Cylinder"],
    ["Size", `${part.size.join(" × ")} cm`],
    ["Position", `${part.position.map((value) => Number(value.toFixed(1))).join(", ")} cm`],
    ["Visible", state.hiddenIds.includes(part.id) ? "No" : "Yes"],
  ];
  return <dl className="wb-facts">{facts.map(([term, value]) => [<dt key={term}>{term}</dt>, <dd key={`${term}-value`}>{value}</dd>])}</dl>;
}

function Output({ state }: PanelContext) {
  if (!state.log.length) return <Empty>No activity yet.</Empty>;
  return (
    <ol className="wb-log" aria-label="Activity">
      {state.log.map((entry, index) => {
        const time = new Date(entry.at).toISOString();
        return <li key={index}><time dateTime={time}>{time.slice(11, 16)}</time>{entry.text}</li>;
      })}
    </ol>
  );
}

export function createPanels(context: PanelContext): DockPanel[] {
  return [
    { id: "library", title: "Library", content: <Library {...context} /> },
    { id: "view-3d", title: "3D", viewport: true, content: <Scene {...context} /> },
    { id: "view-2d", title: "2D", viewport: true, content: <Plan {...context} /> },
    { id: "objects", title: "Objects", content: <Objects {...context} /> },
    { id: "inspector", title: "Inspector", content: <Inspector {...context} /> },
    { id: "bottom", title: "Output", content: <Output {...context} /> },
  ];
}
