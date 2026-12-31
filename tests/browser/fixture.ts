import { expect, test as base, type Locator, type Page } from '@playwright/test';

export interface Fixture {
  state: string;
  theme?: 'light' | 'dark';
}

/** Opens a fixture state and waits for the page's own ready signal. */
export async function openFixture(page: Page, { state, theme = 'light' }: Fixture) {
  await page.goto(`/?fixture=1&state=${state}&theme=${theme}`);
  // The page always reports: it gives up on its own when something never settles. How long
  // that takes depends on the machine, so this waits longer than an ordinary assertion.
  await page.locator('html[data-ready=true], html[data-ready=error]').waitFor({ state: 'attached', timeout: 25_000 });
  const problem = await page.locator('html').getAttribute('data-ready-error');
  expect(problem, `fixture ${state}`).toBeNull();
}

/** Fails any test whose page throws, whatever else the test asserts. */
export const test = base.extend<{ pageErrors: Error[] }>({
  pageErrors: [async ({ page }, use) => {
    const errors: Error[] = [];
    page.on('pageerror', (error) => errors.push(error));
    await use(errors);
    expect(errors).toEqual([]);
  }, { auto: true }],
});

export const panel = (page: Page, id: string) => page.locator(`[data-dock-panel="${id}"]`);

export async function box(locator: Locator) {
  const bounds = await locator.boundingBox();
  if (!bounds) throw new Error('The element is not rendered.');
  return bounds;
}

export { expect };
