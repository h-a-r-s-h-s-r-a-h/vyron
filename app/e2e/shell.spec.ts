import { expect, test, type Page, type TestInfo } from '@playwright/test';

// A page that logs an error is broken even when it looks right.
let pageErrors: string[] = [];
test.beforeEach(({ page }) => {
  pageErrors = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') pageErrors.push(message.text());
  });
});
test.afterEach(() => expect(pageErrors).toEqual([]));

/** Opens the app and waits until it is mounted, so key presses reach it. */
async function open(page: Page) {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Add your first server' })).toBeVisible();
}

/** A picture for review: images loaded, animations finished. */
async function shot(page: Page, info: TestInfo, name: string) {
  await page.waitForFunction(() => [...document.images].every((image) => image.complete));
  await page.screenshot({ path: info.outputPath(name), animations: 'disabled' });
}

const SIZES = [
  { width: 800, height: 560 },
  { width: 1280, height: 800 },
  { width: 1920, height: 1080 },
  { width: 2560, height: 1440 },
];

/** Elements that stick out of the window or need sideways scrolling. */
function overflowing(page: Page) {
  return page.evaluate(() => {
    const bad: string[] = [];
    if (document.documentElement.scrollWidth > window.innerWidth) bad.push('document');
    for (const element of document.querySelectorAll('#app *')) {
      const box = element.getBoundingClientRect();
      if (box.width === 0 || element.closest('.visually-hidden')) continue;
      if (box.right > window.innerWidth + 1 || box.left < -1)
        bad.push(`${element.tagName}.${element.className}`);
    }
    return bad;
  });
}

for (const size of SIZES) {
  test(`fits the window at ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await open(page);
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `home-${size.width}.png`);

    await page.keyboard.press('Control+`');
    await expect(page.getByText('No terminal is open.')).toBeVisible();
    await expect(
      page.getByRole('main').getByRole('button', { name: 'Add server' }),
    ).toBeInViewport();
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `dock-${size.width}.png`);
  });
}

test('the palette opens, searches and runs a command with the keyboard alone', async ({
  page,
}, info) => {
  await open(page);
  await page.keyboard.press('Control+k');
  await expect(page.getByRole('combobox')).toBeFocused();
  await shot(page, info, 'palette.png');
  await page.keyboard.type('github');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Git accounts' })).toBeVisible();
  await expect(page.getByRole('combobox')).toBeHidden();
});

test('the About dialog shows the version and closes with Escape', async ({ page }, info) => {
  await open(page);
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByRole('button', { name: 'About VYRON' }).click();
  await expect(page.getByText('Version 0.0.0-mock for Linux')).toBeVisible();
  await shot(page, info, 'about.png');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toBeHidden();
});
