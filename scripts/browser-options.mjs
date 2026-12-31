/**
 * How the capture script and the browser suite launch Chromium, so both see the same page.
 * WebGL runs on SwiftShader, Chromium's CPU renderer: no GPU or display is needed, and a
 * developer's machine draws what CI draws. `--disable-gpu` covers machines that do have a GPU.
 */
export const launchOptions = {
  args: ['--disable-gpu', '--enable-unsafe-swiftshader'],
  // Headless Chromium hides scrollbars by default; the desktop shell shows them.
  ignoreDefaultArgs: ['--hide-scrollbars'],
};

/** Everything about the page that would otherwise come from the machine it runs on. */
export const contextOptions = {
  deviceScaleFactor: 1,
  locale: 'en-US',
  timezoneId: 'UTC',
  reducedMotion: 'reduce',
};
