import type { MeshDescriptor, PathDescriptor, Point2D } from "@jethac/forge/viewports";

/** The example's document: a flat list of simple solids standing on the ground plane. */
export interface Part {
  id: string;
  name: string;
  shape: "block" | "cylinder";
  /** Width (X), height (Y) and depth (Z). A cylinder's diameter is its width. */
  size: readonly [number, number, number];
  /** Centre of the base. */
  position: readonly [number, number, number];
  color: string;
}

export interface Project {
  name: string;
  parts: readonly Part[];
}

export interface LogEntry {
  at: number;
  text: string;
}

export interface WorkbenchState {
  /** Null until a project is opened. */
  project: Project | null;
  selectedId: string | null;
  hiddenIds: readonly string[];
  log: readonly LogEntry[];
}

export type WorkbenchAction =
  | { type: "open"; project: Project; at: number }
  | { type: "add"; part: Part; at: number }
  | { type: "select"; id: string | null }
  | { type: "toggle-visible"; id: string };

export const EMPTY_WORKBENCH: WorkbenchState = { project: null, selectedId: null, hiddenIds: [], log: [] };

export function workbenchReducer(state: WorkbenchState, action: WorkbenchAction): WorkbenchState {
  switch (action.type) {
    case "open":
      return {
        project: action.project,
        selectedId: null,
        hiddenIds: [],
        log: [...state.log, { at: action.at, text: `Opened ${action.project.name} (${action.project.parts.length} parts).` }],
      };
    case "add":
      if (!state.project) return state;
      return {
        ...state,
        project: { ...state.project, parts: [...state.project.parts, action.part] },
        selectedId: action.part.id,
        log: [...state.log, { at: action.at, text: `Added ${action.part.name}.` }],
      };
    case "select":
      return { ...state, selectedId: action.id };
    case "toggle-visible":
      return {
        ...state,
        hiddenIds: state.hiddenIds.includes(action.id)
          ? state.hiddenIds.filter((id) => id !== action.id)
          : [...state.hiddenIds, action.id],
      };
  }
}

const PALETTE = ["#4c9aff", "#57d9a3", "#f5cd47", "#ff8f73", "#b08cff", "#39c5cf"];

const block = (id: string, name: string, size: Part["size"], position: Part["position"], color: number): Part =>
  ({ id, name, shape: "block", size, position, color: PALETTE[color % PALETTE.length] });
const cylinder = (id: string, name: string, diameter: number, height: number, position: Part["position"], color: number): Part =>
  ({ id, name, shape: "cylinder", size: [diameter, height, diameter], position, color: PALETTE[color % PALETTE.length] });

/** Synthetic sample content, for the fixtures and for "Open Sample Project". */
export const SAMPLE_PROJECT: Project = {
  name: "Desk lamp",
  parts: [
    cylinder("base", "Weighted base", 6, 0.8, [0, 0, 0], 0),
    cylinder("collar", "Collar", 1.6, 0.7, [0, 0.8, 0], 3),
    cylinder("stem", "Stem", 0.7, 5, [0, 1.5, 0], 1),
    block("bracket", "Pivot bracket", [1.4, 1, 1.4], [0, 6.5, 0], 4),
    block("arm", "Arm", [6, 0.5, 0.7], [2.6, 7.5, 0], 5),
    cylinder("shade", "Shade", 3, 1.6, [5.2, 5.9, 0], 2),
    block("switch", "Rocker switch", [0.8, 0.3, 0.5], [0, 0.8, 2.1], 3),
    block("adapter", "Power adapter", [2, 1.2, 1.4], [-5.5, 0, 1.5], 0),
  ],
};

/** A new block on the ground, placed by the given random source. */
export function createPart(project: Project, random: () => number): Part {
  let number = project.parts.length + 1;
  while (project.parts.some((part) => part.id === `part-${number}`)) number += 1;
  const place = () => Math.round((random() * 12 - 6) * 10) / 10;
  return block(`part-${number}`, `Part ${number}`, [1, 1, 1], [place(), 0, place()], number);
}

const CYLINDER_SIDES = 24;

/** The part's outline on the ground plane, relative to its centre. */
function outline({ shape, size: [width, , depth] }: Part): Point2D[] {
  if (shape === "block") {
    return [{ x: -width / 2, y: -depth / 2 }, { x: width / 2, y: -depth / 2 }, { x: width / 2, y: depth / 2 }, { x: -width / 2, y: depth / 2 }];
  }
  return Array.from({ length: CYLINDER_SIDES }, (_, index) => {
    const angle = (index / CYLINDER_SIDES) * Math.PI * 2;
    return { x: (Math.cos(angle) * width) / 2, y: (Math.sin(angle) * width) / 2 };
  });
}

/** Extrudes the outline upwards. Faces share no vertices, so each one shades flat. */
function extrude(part: Part): Float32Array {
  const ring = outline(part);
  const height = part.size[1];
  const triangles: number[] = [];
  ring.forEach((a, index) => {
    const b = ring[(index + 1) % ring.length];
    triangles.push(a.x, 0, a.y, a.x, height, a.y, b.x, height, b.y);
    triangles.push(a.x, 0, a.y, b.x, height, b.y, b.x, 0, b.y);
    triangles.push(0, height, 0, b.x, height, b.y, a.x, height, a.y);
    triangles.push(0, 0, 0, a.x, 0, a.y, b.x, 0, b.y);
  });
  return new Float32Array(triangles);
}

export function toMeshes(parts: readonly Part[], hiddenIds: readonly string[]): MeshDescriptor[] {
  return parts.map((part) => ({
    entityId: part.id,
    revision: 1,
    positions: extrude(part),
    color: part.color,
    visible: !hiddenIds.includes(part.id),
    transform: { position: part.position },
  }));
}

/** Plan view: world X to the right, world Z down. */
export function toFootprints(parts: readonly Part[], hiddenIds: readonly string[]): PathDescriptor[] {
  return parts.map((part) => ({
    entityId: part.id,
    revision: 1,
    closed: true,
    points: outline(part).map(({ x, y }) => ({ x: x + part.position[0], y: y + part.position[2] })),
    stroke: part.color,
    fill: `${part.color}33`,
    visible: !hiddenIds.includes(part.id),
  }));
}
