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
    // Text that ends in “…” is longer than its place on purpose.
    const shortened = (element: Element) => {
      for (let parent = element.parentElement; parent; parent = parent.parentElement)
        if (getComputedStyle(parent).textOverflow === 'ellipsis') return true;
      return false;
    };
    if (document.documentElement.scrollWidth > window.innerWidth) bad.push('document');
    for (const element of document.querySelectorAll('#app *')) {
      const box = element.getBoundingClientRect();
      if (
        box.width === 0 ||
        element.closest('[inert], .visually-hidden, [data-scroll-x], .xterm-char-measure-element')
      )
        continue;
      if ((box.right > window.innerWidth + 1 || box.left < -1) && !shortened(element))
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

/** Opens a view of the server; at narrow widths some are in a menu. */
export async function openTab(page: Page, name: string, of = 'Views of web-eu'): Promise<void> {
  const views = page.getByRole('tablist', { name: of });
  await expect(views).toBeVisible();
  // The tabs are measured after they are drawn.
  await page.waitForTimeout(50);
  const tab = views.getByRole('tab', { name, exact: true });
  if (await tab.isVisible()) await tab.click();
  else {
    await views
      .locator('..')
      .getByRole('button', { name: /^More: / })
      .click();
    await page.getByRole('menuitem', { name, exact: true }).click();
  }
}

/** Opens the app with two saved servers and connects the first one. */
export async function connected(page: Page, tab?: string, query = ''): Promise<void> {
  await page.goto(`/?servers=demo${query}`);
  await page.getByRole('main').getByRole('button', { name: 'web-eu', exact: true }).click();
  await page.getByRole('button', { name: 'Connect', exact: true }).click();
  await page.getByRole('button', { name: 'Trust and connect' }).click();
  await expect(page.getByText('Debian GNU/Linux 13 (trixie)').first()).toBeVisible();
  if (tab) await openTab(page, tab);
}
