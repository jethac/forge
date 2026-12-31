import { createFixtureSession, defineFixtures, type FixtureSession } from "@jethac/forge/ui";
import { EMPTY_WORKBENCH, SAMPLE_PROJECT, createPart, type Project, type WorkbenchState } from "./project";

const opened = (project: Project, at: number, overrides: Partial<WorkbenchState> = {}): WorkbenchState => ({
  ...EMPTY_WORKBENCH,
  project,
  log: [{ at, text: `Opened ${project.name} (${project.parts.length} parts).` }],
  ...overrides,
});

const populated = ({ now }: { now: () => number }) => {
  const minute = 60_000;
  return opened(SAMPLE_PROJECT, now(), {
    selectedId: "shade",
    hiddenIds: ["adapter"],
    log: [
      { at: now() - 4 * minute, text: "Opened Desk lamp (8 parts)." },
      { at: now() - 3 * minute, text: "Hid Power adapter." },
      { at: now() - minute, text: "Checked clearances: no overlaps." },
    ],
  });
};

/**
 * Every state the app can be launched into with
 * `?fixture=1&state=<name>&theme=<light|dark>`. Synthetic content only.
 */
export const fixtures = defineFixtures<WorkbenchState>({
  states: {
    fresh: {
      description: "First launch: no project is open.",
      data: () => EMPTY_WORKBENCH,
    },
    empty: {
      description: "A project with no parts.",
      data: ({ now }) => opened({ name: "Untitled", parts: [] }, now()),
    },
    populated: {
      description: "The sample project with a selection and a hidden part.",
      data: populated,
    },
    dense: {
      description: "240 parts and a full log: long names, scrolling lists.",
      data: ({ now, random }) => {
        const project: Project = {
          name: "Fastener tray with an unusually long project name",
          parts: Array.from({ length: 240 }, (_, index) => {
            const height = Math.round((0.4 + random() * 2.6) * 10) / 10;
            const part = createPart({ name: "", parts: [] }, random);
            return {
              ...part,
              id: `fastener-${index + 1}`,
              name: index % 9 === 0 ? `Fastener ${index + 1}, countersunk, zinc plated, left-hand thread` : `Fastener ${index + 1}`,
              shape: random() < 0.5 ? "block" as const : "cylinder" as const,
              size: [0.8, height, 0.8] as const,
              position: [(index % 20) * 1.2 - 11.4, 0, Math.floor(index / 20) * 1.2 - 6.6] as const,
              color: SAMPLE_PROJECT.parts[index % SAMPLE_PROJECT.parts.length].color,
            };
          }),
        };
        return opened(project, now(), {
          selectedId: "fastener-10",
          log: Array.from({ length: 60 }, (_, index) => ({ at: now() - (60 - index) * 60_000, text: `Checked batch ${index + 1} of 60.` })),
        });
      },
    },
    palette: {
      description: "The sample project with the command palette open and filtered.",
      data: populated,
      steps: [
        () => { document.querySelector<HTMLButtonElement>('.atelier-shell button[aria-label="Search commands"]')!.click(); },
        async ({ waitFor }) => {
          const search = await waitFor(() => document.querySelector<HTMLInputElement>('[role="dialog"] [role="searchbox"]'), "the command palette");
          // React tracks the value property, so set it through the prototype before the event.
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(search, "reveal");
          search.dispatchEvent(new Event("input", { bubbles: true }));
        },
      ],
    },
  },
  defaultState: "populated",
});

export function openFixture(): FixtureSession<WorkbenchState> | null {
  return createFixtureSession(fixtures);
}
