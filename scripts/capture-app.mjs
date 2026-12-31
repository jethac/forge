#!/usr/bin/env node
// Screenshots every fixture state of an app, in each theme and window size, with headless Chromium.
import { existsSync } from 'node:fs';
import { mkdir, mkdtemp, rm } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { contextOptions, launchOptions } from './browser-options.mjs';

const usage = `Usage: node capture-app.mjs [options]

The app opens a state from ?fixture=1&state=<name>&theme=<light|dark> and reports on its
root element (createFixtureSession in @jethac/forge/ui). Writes <state>-<theme>-<size>.png.

  --root <dir>        Vite app to build and serve (default: the current directory)
  --url <url>         Capture an app that is already being served instead of building one
  --mode <mode>       Vite mode for the build (default: fixture)
  --out <dir>         Where the PNGs go (default: captures)
  --states <a,b>      Only these states (default: every state the app registers)
  --themes <a,b>      Default: light,dark
  --sizes <WxH,...>   Window sizes; include the smallest one you support (default: 1280x800)
  --jobs <n>          Browsers open at once (default: half the CPUs, at most 4)
  --help`;

const { values: options } = parseArgs({
  options: {
    root: { type: 'string', default: '.' },
    url: { type: 'string' },
    mode: { type: 'string', default: 'fixture' },
    out: { type: 'string', default: 'captures' },
    states: { type: 'string' },
    themes: { type: 'string', default: 'light,dark' },
    sizes: { type: 'string', default: '1280x800' },
    jobs: { type: 'string', default: String(Math.max(1, Math.min(4, Math.floor(availableParallelism() / 2)))) },
    help: { type: 'boolean', default: false },
  },
});
if (options.help) {
  console.log(usage);
  process.exit(0);
}

const list = (value) => value.split(',').map((item) => item.trim()).filter(Boolean);
const themes = list(options.themes);
const sizes = list(options.sizes).map((size) => {
  const match = /^([1-9]\d*)x([1-9]\d*)$/.exec(size);
  if (!match) throw new Error(`Invalid size "${size}"; use WIDTHxHEIGHT.`);
  return { width: Number(match[1]), height: Number(match[2]) };
});
const jobs = Number(options.jobs);
if (!Number.isInteger(jobs) || jobs < 1) throw new Error(`Invalid --jobs "${options.jobs}".`);
if (!themes.length || !sizes.length) throw new Error('Give at least one theme and one size.');

/** Builds the app with its own Vite and config, outside its source tree, and serves the result. */
async function serveBuild(root) {
  let vitePath;
  try {
    vitePath = createRequire(join(root, 'package.json')).resolve('vite');
  } catch {
    throw new Error(`Vite is not installed in ${root}; run npm ci there first.`);
  }
  const { build, preview } = await import(pathToFileURL(vitePath).href);
  const outDir = await mkdtemp(join(tmpdir(), 'forge-capture-'));
  const remove = () => rm(outDir, { recursive: true, force: true });
  try {
    const shared = { root, mode: options.mode, logLevel: 'error' };
    await build({ ...shared, build: { outDir, emptyOutDir: true } });
    const server = await preview({ ...shared, build: { outDir }, preview: { host: '127.0.0.1', port: 0, strictPort: false, open: false } });
    return {
      url: `http://127.0.0.1:${server.httpServer.address().port}/`,
      close: async () => { await server.close(); await remove(); },
    };
  } catch (error) {
    await remove();
    throw error;
  }
}

async function launch() {
  const { chromium } = await import('playwright-core');
  const executable = chromium.executablePath();
  try {
    return await chromium.launch(launchOptions);
  } catch (error) {
    if (existsSync(executable) || !/Executable doesn't exist/.test(error.message)) throw error;
    throw new Error('Chromium is not installed for this Playwright version; run: npx playwright-core install chromium');
  }
}

/** Opens a fixture and waits for it to report. Page errors count as failures. */
async function openFixture(page, base, query) {
  const errors = [];
  const onError = (error) => errors.push(error);
  page.on('pageerror', onError);
  try {
    const url = new URL(base);
    for (const [name, value] of Object.entries({ fixture: '1', ...query })) url.searchParams.set(name, value);
    await page.goto(url.href);
    const label = `${url.search} at ${page.viewportSize().width}x${page.viewportSize().height}`;
    try {
      await page.waitForSelector('html[data-ready=true], html[data-ready=error]', { state: 'attached', timeout: 30_000 });
    } catch (error) {
      if (!errors.length) throw new Error(`${label} never set html[data-ready]; is this a build with fixtures? ${error.message}`);
    }
    const problem = await page.evaluate(() => document.documentElement.dataset.readyError);
    if (problem || errors.length) throw new Error(`${label}: ${problem ?? errors[0].message}`);
  } finally {
    page.off('pageerror', onError);
  }
}

const out = resolve(options.out);
await mkdir(out, { recursive: true });
const app = options.url ? { url: options.url, close: async () => {} } : await serveBuild(resolve(options.root));
const browsers = [];
try {
  // Software WebGL runs in one process per browser, so parallel pages need their own browsers.
  const newPage = async () => {
    const browser = await launch();
    browsers.push(browser);
    return browser.newPage({ ...contextOptions, viewport: sizes[0] });
  };

  const first = await newPage();
  await openFixture(first, app.url, { theme: themes[0] });
  const registered = JSON.parse(await first.evaluate(() => document.documentElement.dataset.fixtureStates ?? '[]'));
  const states = options.states ? list(options.states) : registered;
  const unknown = states.filter((state) => !registered.includes(state));
  if (unknown.length || !states.length) throw new Error(`Unknown fixture states: ${unknown.join(', ') || 'none given'}. Registered: ${registered.join(', ')}.`);

  const shots = states.flatMap((state) => themes.flatMap((theme) => sizes.map((size) => ({ state, theme, size }))));
  const total = shots.length;
  const worker = async (index) => {
    const page = index === 0 ? first : await newPage();
    for (let shot = shots.shift(); shot; shot = shots.shift()) {
      const { state, theme, size } = shot;
      await page.setViewportSize(size);
      await openFixture(page, app.url, { state, theme });
      const path = join(out, `${state}-${theme}-${size.width}x${size.height}.png`);
      await page.screenshot({ path, animations: 'disabled', caret: 'hide' });
      console.log(path);
    }
    // A viewport draws on every frame for as long as its page is open.
    await page.close();
  };
  await Promise.all(Array.from({ length: Math.min(jobs, total) }, (_, index) => worker(index)));
  console.log(`Captured ${total} screenshots: ${states.length} states, ${themes.length} themes, ${sizes.length} sizes.`);
} finally {
  await Promise.all(browsers.map((browser) => browser.close()));
  await app.close();
}
