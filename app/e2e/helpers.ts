import { expect, type Page, test, type TestInfo } from '@playwright/test';

export const SIZES = [
  { width: 800, height: 560 },
  { width: 1280, height: 800 },
  { width: 1920, height: 1080 },
  { width: 2560, height: 1440 },
];

/** A page that logs an error is broken even when it looks right. Call once per test file. */
export function failOnPageErrors(): void {
  let errors: string[] = [];
  test.beforeEach(({ page }) => {
    errors = [];
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(message.text());
    });
  });
  test.afterEach(() => expect(errors).toEqual([]));
}

/** Elements that stick out of the window or need sideways scrolling. */
export function overflowing(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const bad: string[] = [];
    if (document.documentElement.scrollWidth > window.innerWidth) bad.push('document');
    for (const element of document.querySelectorAll('#app *')) {
      const box = element.getBoundingClientRect();
      if (
        box.width === 0 ||
        element.closest('.visually-hidden, [data-scroll-x], .xterm-char-measure-element')
      )
        continue;
      if (box.right > window.innerWidth + 1 || box.left < -1)
        bad.push(`${element.tagName}.${element.className}`);
    }
    return bad;
  });
}

/** A picture for review: images loaded, animations finished. */
export async function shot(page: Page, info: TestInfo, name: string): Promise<void> {
  await page.waitForFunction(() => [...document.images].every((image) => image.complete));
  await page.screenshot({ path: info.outputPath(name), animations: 'disabled' });
}

/** Opens the app with two saved servers and connects the first one. */
export async function connected(page: Page, tab?: string): Promise<void> {
  await page.goto('/?servers=demo');
  await page.getByRole('main').getByRole('button', { name: 'web-eu', exact: true }).click();
  await page.getByRole('button', { name: 'Connect', exact: true }).click();
  await page.getByRole('button', { name: 'Trust and connect' }).click();
  await expect(page.getByText('Debian GNU/Linux 13 (trixie)').first()).toBeVisible();
  if (tab) await page.getByRole('tab', { name: tab, exact: true }).click();
}
