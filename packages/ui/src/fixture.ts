import { createMemoryPreferenceAdapter, type PreferenceAdapter } from "./settings";
import type { ThemeName } from "./tokens";

/**
 * Fixture mode launches an app into a named synthetic state from its URL:
 *
 *   ?fixture=1&state=<name>&theme=<light|dark>
 *
 * The page then reports on its root element, for a capture script or a browser test:
 *
 *   html[data-ready="pending"]   the state is still mounting, or its steps are running
 *   html[data-ready="true"]      fonts, holds, steps and the DOM have settled
 *   html[data-ready="error"]     it never will; html[data-ready-error] says why
 *   html[data-fixture-states]    JSON array of every registered state name
 */
export interface FixtureRequest {
  /** Undefined when the URL names no state; the registry's default is used. */
  state?: string;
  theme: ThemeName;
}

/** Deterministic stand-ins for `Date.now` and `Math.random`. */
export interface FixtureEnvironment {
  now: () => number;
  random: () => number;
}

export interface FixtureStepContext<T> extends FixtureEnvironment {
  data: T;
  /** Polls once per frame until `check` returns something truthy, and returns it. */
  waitFor<R>(check: () => R, description?: string): Promise<NonNullable<R>>;
}

/** Follow-up work after the first render has settled, such as opening a dialog. */
export type FixtureStep<T> = (context: FixtureStepContext<T>) => void | Promise<void>;

export interface FixtureState<T> {
  description?: string;
  /** Builds the synthetic data. Use the given clock and random source, not the global ones. */
  data: (environment: FixtureEnvironment) => T;
  /** Run in order. The page settles after each one. */
  steps?: readonly FixtureStep<T>[];
}

export interface FixtureRegistry<T> {
  states: Readonly<Record<string, FixtureState<T>>>;
  /** Used when the URL names no state. Defaults to the first registered state. */
  defaultState?: string;
  /** What the fixed clock reads, in epoch milliseconds. Defaults to 2026-01-15T09:00:00Z. */
  now?: number;
  /** Seed of the random source. Defaults to 1. */
  seed?: number;
}

export interface FixtureSettleOptions {
  /** Waits for this element to have content, so an empty page never counts as settled. */
  root?: Element;
  /** Limit for each wait, in milliseconds. Defaults to 10000. */
  timeoutMs?: number;
}

export interface FixtureSession<T> extends FixtureEnvironment {
  name: string;
  theme: ThemeName;
  data: T;
  /** Empty and in memory: no saved layout, setting or dismissed hint survives a reload. */
  preferenceAdapter: PreferenceAdapter;
  /** Delays the ready signal until the returned function is called, e.g. from a viewport's `onReady`. */
  hold(label: string): () => void;
  /** Call once, right after rendering. Runs the steps, then sets `html[data-ready=true]`. */
  settle(options?: FixtureSettleOptions): Promise<void>;
}

const DEFAULT_NOW = Date.UTC(2026, 0, 15, 9, 0, 0);
/** Consecutive animation frames without a DOM change that count as settled. */
const QUIET_FRAMES = 3;
const stateName = /^[a-z0-9]+(-[a-z0-9]+)*$/;

/** Checks the registry and infers its data type. State names end up in URLs and file names. */
export function defineFixtures<T>(registry: FixtureRegistry<T>): FixtureRegistry<T> {
  const names = Object.keys(registry.states);
  if (!names.length) throw new Error("Register at least one fixture state.");
  const invalid = names.find((name) => !stateName.test(name));
  if (invalid !== undefined) throw new Error(`Fixture state "${invalid}" must be lower-case words joined by hyphens.`);
  if (registry.defaultState !== undefined && !Object.hasOwn(registry.states, registry.defaultState)) {
    throw new Error(`Default fixture state "${registry.defaultState}" is not registered.`);
  }
  return registry;
}

/** Reads the URL convention. Null when the page was not asked for a fixture. */
export function readFixtureRequest(search: string = globalThis.location?.search ?? ""): FixtureRequest | null {
  const params = new URLSearchParams(search);
  if (params.get("fixture") !== "1") return null;
  const theme = params.get("theme") ?? "light";
  if (theme !== "light" && theme !== "dark") throw new Error(`Unknown fixture theme "${theme}"; use light or dark.`);
  return { state: params.get("state") ?? undefined, theme };
}

/** Mulberry32: small, and the same sequence in every engine. */
function seededRandom(seed: number) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

function reportError(cause: unknown) {
  const { dataset } = document.documentElement;
  dataset.readyError = cause instanceof Error ? cause.message : String(cause);
  dataset.ready = "error";
}

const nextFrame = () => new Promise<void>((resolve) => { requestAnimationFrame(() => resolve()); });

async function waitFor<R>(check: () => R, description: string, timeoutMs: number): Promise<NonNullable<R>> {
  const deadline = performance.now() + timeoutMs;
  for (;;) {
    const value = check();
    if (value) return value as NonNullable<R>;
    if (performance.now() > deadline) throw new Error(`Fixture timed out waiting for ${description}.`);
    await nextFrame();
  }
}

/**
 * Opens the state named by the URL, or returns null outside fixture mode. Create it once,
 * before the first render. An unknown state or theme throws and sets `data-ready="error"`.
 */
export function createFixtureSession<T>(registry: FixtureRegistry<T>, search?: string): FixtureSession<T> | null {
  let request: FixtureRequest | null;
  try {
    request = readFixtureRequest(search);
    if (!request) return null;
    return openSession(defineFixtures(registry), request);
  } catch (cause) {
    reportError(cause);
    throw cause;
  }
}

function openSession<T>(registry: FixtureRegistry<T>, request: FixtureRequest): FixtureSession<T> {
  const names = Object.keys(registry.states);
  const { dataset } = document.documentElement;
  delete dataset.readyError;
  dataset.ready = "pending";
  dataset.fixtureStates = JSON.stringify(names);

  const name = request.state ?? registry.defaultState ?? names[0];
  if (!Object.hasOwn(registry.states, name)) throw new Error(`Unknown fixture state "${name}"; registered: ${names.join(", ")}.`);
  const state = registry.states[name];
  const fixedNow = registry.now ?? DEFAULT_NOW;
  const environment: FixtureEnvironment = { now: () => fixedNow, random: seededRandom(registry.seed ?? 1) };
  const data = state.data(environment);
  const holds = new Map<symbol, string>();
  let settling: Promise<void> | undefined;

  const settle = async ({ root, timeoutMs = 10_000 }: FixtureSettleOptions) => {
    let quiet = 0;
    const observer = new MutationObserver(() => { quiet = 0; });
    observer.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
    const settled = async () => {
      quiet = 0;
      const waitingFor = () => holds.size ? `holds: ${[...holds.values()].join(", ")}` : "the page to stop changing";
      const deadline = performance.now() + timeoutMs;
      while (holds.size || quiet < QUIET_FRAMES) {
        if (performance.now() > deadline) throw new Error(`Fixture timed out waiting for ${waitingFor()}.`);
        await nextFrame();
        quiet = holds.size ? 0 : quiet + 1;
      }
    };
    try {
      if (root) await waitFor(() => root.childElementCount > 0, "the first render", timeoutMs);
      await settled();
      for (const step of state.steps ?? []) {
        await step({ ...environment, data, waitFor: (check, description = "a step's condition") => waitFor(check, description, timeoutMs) });
        await settled();
      }
      // Text that only a step rendered can start another font load, so this comes last.
      await document.fonts?.ready;
      await settled();
      dataset.ready = "true";
    } catch (cause) {
      reportError(cause);
      throw cause;
    } finally {
      observer.disconnect();
    }
  };

  return {
    ...environment,
    name,
    theme: request.theme,
    data,
    preferenceAdapter: createMemoryPreferenceAdapter(),
    hold(label) {
      const key = Symbol(label);
      holds.set(key, label);
      return () => { holds.delete(key); };
    },
    settle: (options = {}) => settling ??= settle(options),
  };
}
