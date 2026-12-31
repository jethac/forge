import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createFixtureSession, defineFixtures, readFixtureRequest, type FixtureStep } from "./fixture";

const html = document.documentElement;
const fixtures = (steps?: FixtureStep<{ items: number[] }>[]) => defineFixtures<{ items: number[] }>({
  states: {
    fresh: { data: () => ({ items: [] }) },
    populated: { data: ({ random }) => ({ items: [random(), random()] }), steps },
  },
});
const open = (search: string, steps?: FixtureStep<{ items: number[] }>[]) => createFixtureSession(fixtures(steps), search)!;
const clear = () => {
  for (const name of ["ready", "readyError", "fixtureStates"]) delete html.dataset[name];
  document.body.replaceChildren();
};
beforeEach(clear);
afterEach(clear);

describe("readFixtureRequest", () => {
  it("is off unless the URL asks for it", () => {
    expect(readFixtureRequest("")).toBeNull();
    expect(readFixtureRequest("?state=populated&theme=dark")).toBeNull();
    expect(readFixtureRequest("?fixture=0")).toBeNull();
  });

  it("reads the state and theme", () => {
    expect(readFixtureRequest("?fixture=1&state=populated&theme=dark")).toEqual({ state: "populated", theme: "dark" });
    expect(readFixtureRequest("?fixture=1")).toEqual({ state: undefined, theme: "light" });
  });

  it("rejects a theme it does not know", () => {
    expect(() => readFixtureRequest("?fixture=1&theme=sepia")).toThrow('Unknown fixture theme "sepia"');
  });
});

describe("defineFixtures", () => {
  it("rejects empty registries, unsafe names and an unregistered default", () => {
    const data = () => null;
    expect(() => defineFixtures({ states: {} })).toThrow("at least one");
    expect(() => defineFixtures({ states: { "../up": { data } } })).toThrow('"../up"');
    expect(() => defineFixtures({ states: { fresh: { data } }, defaultState: "full" })).toThrow('"full"');
  });
});

describe("createFixtureSession", () => {
  it("leaves a normal launch alone", () => {
    expect(createFixtureSession(fixtures(), "")).toBeNull();
    expect(html.dataset.ready).toBeUndefined();
    expect(html.dataset.fixtureStates).toBeUndefined();
  });

  it("opens the named state and lists the others for a capture script", () => {
    const session = open("?fixture=1&state=populated&theme=dark");
    expect(session.name).toBe("populated");
    expect(session.theme).toBe("dark");
    expect(html.dataset.ready).toBe("pending");
    expect(JSON.parse(html.dataset.fixtureStates!)).toEqual(["fresh", "populated"]);
  });

  it("falls back to the default state, then to the first", () => {
    expect(open("?fixture=1").name).toBe("fresh");
    expect(createFixtureSession({ ...fixtures(), defaultState: "populated" }, "?fixture=1")!.name).toBe("populated");
  });

  it.each(["missing", "toString"])("reports the unknown state %s on the page", (state) => {
    expect(() => open(`?fixture=1&state=${state}`)).toThrow("registered: fresh, populated");
    expect(html.dataset.ready).toBe("error");
    expect(html.dataset.readyError).toContain(state);
  });

  it("repeats the same clock and random sequence on every launch", () => {
    const first = open("?fixture=1&state=populated");
    const second = open("?fixture=1&state=populated");
    expect(first.data).toEqual(second.data);
    expect(first.data.items[0]).not.toBe(first.data.items[1]);
    expect(first.data.items.every((value) => value >= 0 && value < 1)).toBe(true);
    expect(first.random()).toBe(second.random());
    expect(first.now()).toBe(Date.UTC(2026, 0, 15, 9, 0, 0));
    const custom = createFixtureSession({ ...fixtures(), now: 42, seed: 7 }, "?fixture=1&state=populated")!;
    expect(custom.now()).toBe(42);
    expect(custom.data).not.toEqual(first.data);
  });

  it("starts from empty preferences on every launch", async () => {
    const first = open("?fixture=1");
    await first.preferenceAdapter.write("app", 1, { theme: "dark" });
    expect((await first.preferenceAdapter.read("app", 1)).values).toEqual({ theme: "dark" });
    expect((await open("?fixture=1").preferenceAdapter.read("app", 1)).values).toEqual({});
  });
});

describe("settle", () => {
  it("runs the steps in order after the first render, then signals", async () => {
    const seen: string[] = [];
    const session = open("?fixture=1&state=populated", [
      ({ data }) => { seen.push(`first:${data.items.length}:${html.dataset.ready}`); setTimeout(() => { document.body.append(document.createElement("dialog")); }, 20); },
      async ({ waitFor }) => { seen.push((await waitFor(() => document.querySelector("dialog"))).tagName); },
    ]);
    const settled = session.settle({ root: document.body });
    expect(session.settle()).toBe(settled);
    document.body.append("rendered", document.createElement("main"));
    await settled;
    expect(seen).toEqual(["first:2:pending", "DIALOG"]);
    expect(html.dataset.ready).toBe("true");
  });

  it("waits for the root to have content and for every hold", async () => {
    const session = open("?fixture=1");
    const release = [session.hold("viewport"), session.hold("viewport")];
    const done = vi.fn();
    const settled = session.settle({ root: document.body }).then(done);
    document.body.append(document.createElement("main"));
    release[0]();
    release[0]();
    await new Promise((resolve) => setTimeout(resolve, 150));
    expect(done).not.toHaveBeenCalled();
    release[1]();
    await settled;
    expect(html.dataset.ready).toBe("true");
  });

  it("waits until the DOM stops changing", async () => {
    const session = open("?fixture=1");
    let ticks = 0;
    const timer = setInterval(() => { document.body.dataset.tick = String(++ticks); if (ticks === 20) clearInterval(timer); }, 5);
    await session.settle();
    expect(ticks).toBe(20);
  });

  it("names the hold that never ended", async () => {
    const session = open("?fixture=1");
    session.hold("viewport-3d");
    await expect(session.settle({ timeoutMs: 50 })).rejects.toThrow("holds: viewport-3d");
    expect(html.dataset.ready).toBe("error");
    expect(html.dataset.readyError).toContain("viewport-3d");
  });

  it("reports a failing step instead of signalling ready", async () => {
    const session = open("?fixture=1&state=populated", [() => { throw new Error("No such button"); }]);
    await expect(session.settle()).rejects.toThrow("No such button");
    expect(html.dataset.ready).toBe("error");
  });
});
