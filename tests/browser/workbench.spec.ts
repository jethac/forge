import type { Locator, Page } from '@playwright/test';
import { box, expect, openFixture, panel, test } from './fixture';

const status = (page: Page) => page.getByLabel('Application status');
const canvas = (page: Page) => panel(page, 'view-3d').locator('canvas');

/** Presses the mouse on a dock tab and moves it to a point, without releasing it. */
async function dragTab(page: Page, title: string, to: { x: number; y: number }) {
  const tab = await box(page.getByRole('tab', { name: title, exact: true }));
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 5 });
}

/**
 * Reads the WebGL canvas right after the viewport drew into it: the page queued its next
 * frame before this callback, so it draws first, and the buffer is still intact.
 * `colourful` is the share of pixels that can only come from a part: the background and
 * grid are near grey, and the axis lines are a pixel wide.
 */
function readCanvas(target: Locator) {
  return target.evaluate((element: HTMLCanvasElement) => new Promise<{ width: number; height: number; colourful: number }>((resolve) => {
    requestAnimationFrame(() => {
      const { width, height } = element;
      const copy = new OffscreenCanvas(width, height).getContext('2d')!;
      copy.drawImage(element, 0, 0);
      const { data } = copy.getImageData(0, 0, width, height);
      let colourful = 0;
      for (let index = 0; index < data.length; index += 4) {
        const [red, green, blue] = [data[index], data[index + 1], data[index + 2]];
        if (Math.max(red, green, blue) - Math.min(red, green, blue) > 60) colourful += 1;
      }
      resolve({ width, height, colourful: colourful / (width * height) });
    });
  }));
}

/** The drawing buffer matches the canvas's size on screen, and the scene is in it. */
async function expectSceneFillsCanvas(page: Page) {
  await expect.poll(async () => {
    const [{ width, height, colourful }, bounds] = [await readCanvas(canvas(page)), await box(canvas(page))];
    return { fills: Math.abs(width - bounds.width) < 1 && Math.abs(height - bounds.height) < 1, drawn: colourful > 0.02 };
  }).toEqual({ fills: true, drawn: true });
}

test.describe('fixture mode', () => {
  test('starts clean on every launch', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    await page.getByRole('button', { name: 'Dismiss docking hints' }).click();
    await page.getByRole('button', { name: 'Arm', exact: true }).click();
    await expect(panel(page, 'inspector')).toContainText('6 × 0.5 × 0.7 cm');

    await openFixture(page, { state: 'populated' });
    await expect(page.getByRole('button', { name: 'Dismiss docking hints' })).toBeVisible();
    await expect(panel(page, 'inspector')).toContainText('Shade');
    expect(await page.evaluate(() => localStorage.length)).toBe(0);
  });

  test('applies the theme', async ({ page }) => {
    const background = () => page.locator('.atelier-shell').evaluate((shell) => getComputedStyle(shell).backgroundColor);
    await openFixture(page, { state: 'fresh', theme: 'light' });
    expect(await background()).toBe('rgb(244, 245, 247)');
    await openFixture(page, { state: 'fresh', theme: 'dark' });
    expect(await background()).toBe('rgb(13, 17, 23)');
  });

  test('runs a state\'s follow-up steps before it is ready', async ({ page }) => {
    await openFixture(page, { state: 'palette' });
    await expect(page.getByRole('listbox', { name: 'Commands' }).getByRole('option')).toHaveText(['Reveal Library', 'Reveal Inspector', 'Reveal Output']);
  });
});

test.describe('docking by pointer', () => {
  test('drops a tab on another panel to share its group', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    const library = await box(panel(page, 'library'));
    await dragTab(page, 'Inspector', { x: library.x + library.width / 2, y: library.y + library.height / 2 });
    await expect(page.getByText('Add as tab')).toBeVisible();
    await page.mouse.up();

    await expect(panel(page, 'inspector').getByRole('tab')).toHaveText(['Library', 'Inspector']);
    await expect(panel(page, 'library')).toBeHidden();
    expect((await box(panel(page, 'inspector'))).x).toBeCloseTo(library.x, 0);
    await expect(panel(page, 'inspector')).toContainText('Shade');
  });

  test('drops a tab on an edge to split that panel', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    const before = await box(panel(page, 'view-3d'));
    await dragTab(page, 'Objects', { x: before.x + 12, y: before.y + before.height / 2 });
    await expect(page.getByText('Dock left')).toBeVisible();
    await page.mouse.up();

    await expect(page.getByText('Dock left')).toBeHidden();
    await expect.poll(async () => (await box(panel(page, 'objects'))).x).toBeCloseTo(before.x, 0);
    const [objects, view] = [await box(panel(page, 'objects')), await box(panel(page, 'view-3d'))];
    expect(objects.x + objects.width).toBeLessThanOrEqual(view.x);
    expect(objects.height).toBeCloseTo(view.height, 0);
    await expectSceneFillsCanvas(page);
  });
});

test.describe('Space over a viewport', () => {
  // The page's clock is stopped, so how long Space is held does not depend on the machine.
  async function openPaused(page: Page) {
    await openFixture(page, { state: 'populated' });
    const start = Date.UTC(2026, 0, 15, 9);
    await page.clock.install({ time: start });
    await page.clock.pauseAt(start + 1000);
    await panel(page, 'view-3d').hover();
  }

  test('a tap maximises the panel and a second tap restores it', async ({ page }) => {
    await openPaused(page);
    const view = panel(page, 'view-3d');
    const before = await box(view);
    await page.keyboard.press('Space');
    await expect(view).toHaveAttribute('data-maximized', 'true');
    await expect(panel(page, 'library')).toBeHidden();
    const [maximized, surface] = [await box(view), await box(page.locator('.atelier-dock-surface'))];
    expect(maximized).toEqual(surface);

    await page.clock.resume();
    await expectSceneFillsCanvas(page);

    await page.keyboard.press('Space');
    await expect(view).toHaveAttribute('data-maximized', 'false');
    await expect(panel(page, 'library')).toBeVisible();
    expect(await box(view)).toEqual(before);
  });

  test('a hold opens the hotbox until Space is released', async ({ page }) => {
    await openPaused(page);
    const hotbox = page.getByRole('dialog', { name: 'Hotbox' });
    await page.keyboard.down('Space');
    await page.clock.runFor(249);
    await expect(hotbox).toBeHidden();
    await page.clock.runFor(1);
    await expect(hotbox).toBeVisible();

    await hotbox.getByRole('menuitem', { name: 'Project' }).click();
    await hotbox.getByRole('menuitem', { name: 'Add Part' }).click();
    await expect(status(page)).toContainText('9 parts');

    await page.keyboard.up('Space');
    await expect(hotbox).toBeHidden();
    await expect(panel(page, 'view-3d')).toHaveAttribute('data-maximized', 'false');
  });
});

test.describe('viewports', () => {
  test('Viewport3D mounts empty, then draws the project that is opened', async ({ page }) => {
    await openFixture(page, { state: 'fresh' });
    expect((await readCanvas(canvas(page))).colourful).toBeLessThan(0.01);
    await page.getByRole('button', { name: 'Open sample project' }).click();
    await expect(status(page)).toContainText('Desk lamp: 8 parts');
    await expectSceneFillsCanvas(page);
  });

  test('Viewport3D follows its panel and the window', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    await expectSceneFillsCanvas(page);
    const before = await box(canvas(page));

    const handle = await box(page.getByRole('separator', { name: 'Resize library' }));
    await page.mouse.move(handle.x + handle.width / 2, handle.y + handle.height / 2);
    await page.mouse.down();
    await page.mouse.move(handle.x + 120, handle.y + handle.height / 2, { steps: 5 });
    await page.mouse.up();
    await expect.poll(async () => (await box(canvas(page))).width).toBeLessThan(before.width - 30);
    await expectSceneFillsCanvas(page);

    await page.setViewportSize({ width: 1600, height: 900 });
    await expect.poll(async () => (await box(canvas(page))).height).toBeGreaterThan(before.height + 50);
    await expectSceneFillsCanvas(page);
  });

  for (const size of [{ width: 800, height: 520 }, { width: 1920, height: 1080 }]) {
    test(`Viewport2D fits the project on launch at ${size.width}x${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      await openFixture(page, { state: 'dense' });
      const view = await box(panel(page, 'view-2d').locator('svg'));
      const drawn = await box(panel(page, 'view-2d').locator('svg > g'));
      expect(drawn.x).toBeGreaterThanOrEqual(view.x);
      expect(drawn.y).toBeGreaterThanOrEqual(view.y);
      expect(drawn.x + drawn.width).toBeLessThanOrEqual(view.x + view.width);
      expect(drawn.y + drawn.height).toBeLessThanOrEqual(view.y + view.height);
      // One axis reaches the 24px padding that fitAll leaves on each side.
      expect(Math.min(view.width - drawn.width, view.height - drawn.height)).toBeLessThan(60);
    });
  }

  test('picking in Viewport2D selects the part everywhere', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    await panel(page, 'view-2d').locator('[data-entity-id="switch"]').click();
    await expect(panel(page, 'inspector')).toContainText('Rocker switch');
    await expect(panel(page, 'library').getByRole('button', { name: 'Rocker switch' })).toHaveAttribute('aria-pressed', 'true');
  });
});

test.describe('command palette', () => {
  test('opens from the keyboard, filters and runs a command', async ({ page }) => {
    await openFixture(page, { state: 'populated' });
    await page.keyboard.press('Control+K');
    const palette = page.getByRole('dialog', { name: 'Command palette' });
    await expect(palette.getByRole('searchbox')).toBeFocused();
    await page.keyboard.type('add part');
    await expect(palette.getByRole('option')).toHaveText(['Add Part']);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(palette).toBeHidden();
    await expect(status(page)).toContainText('9 parts');
    await expect(panel(page, 'bottom')).toContainText('Added Part 9.');
  });

  test('does not run a disabled command', async ({ page }) => {
    await openFixture(page, { state: 'fresh' });
    await page.getByRole('button', { name: 'Search commands' }).click();
    const option = page.getByRole('option', { name: 'Add Part' });
    await expect(option).toHaveAttribute('aria-disabled', 'true');
    await option.click({ force: true });
    await expect(page.getByRole('dialog', { name: 'Command palette' })).toBeVisible();
    await expect(status(page)).toContainText('No project');
  });
});

test.describe('smallest window', () => {
  // minWidth and minHeight in examples/workbench/src-tauri/tauri.conf.json.
  test.use({ viewport: { width: 800, height: 520 } });

  for (const state of ['fresh', 'empty', 'populated', 'dense']) {
    test(`fits the ${state} state without overflow`, async ({ page }) => {
      await openFixture(page, { state });
      const overflow = await page.evaluate(() => ['html', 'body', '.atelier-shell', '.atelier-header', '.atelier-dock-surface', '.atelier-status']
        .filter((selector) => {
          const element = document.querySelector(selector)!;
          return element.scrollWidth > element.clientWidth || element.scrollHeight > element.clientHeight;
        }));
      expect(overflow).toEqual([]);

      const regions = [...await page.locator('[data-dock-panel]').all(), page.getByRole('button', { name: 'Search commands' }), page.getByRole('button', { name: 'Workspace settings' }), status(page)];
      expect(regions).toHaveLength(9);
      for (const region of regions) await expect(region).toBeInViewport({ ratio: 1 });

      // Lists may scroll down, never sideways.
      const sideways = await page.locator('.atelier-dock-panel__content').evaluateAll((panels) => panels.filter((element) => element.scrollWidth > element.clientWidth).length);
      expect(sideways).toBe(0);
    });
  }
});
