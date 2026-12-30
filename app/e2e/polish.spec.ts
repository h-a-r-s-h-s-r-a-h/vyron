import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test, type TestInfo } from '@playwright/test';

import { connected, failOnPageErrors, openTab, overflowing, shot } from './helpers';

failOnPageErrors();

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const dialog = (page: Page) => page.getByRole('dialog');

async function palette(page: Page, text: string) {
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type(text);
}

/** Rules of WCAG 2.2 A and AA that a program can check. */
async function accessible(page: Page, where: string) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    // Terminals draw their text themselves.
    .exclude('.xterm')
    .analyze();
  const found = violations.flatMap(({ id, nodes }) =>
    nodes.map((node) => `${where}: ${id} ${node.target.join(' ')} ${node.failureSummary ?? ''}`),
  );
  expect.soft(found).toEqual([]);
}

test('the shortcuts sheet opens with a question mark, but not while typing', async ({
  page,
}, info) => {
  await connected(page);
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type('?');
  await expect(page.getByRole('combobox')).toHaveValue('?');
  await page.keyboard.press('Escape');
  await page.keyboard.press('?');
  await expect(dialog(page)).toContainText('Show or hide the dock');
  await expect(dialog(page)).toContainText('Move to the trash');
  await shot(page, info, 'shortcuts.png');
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toBeHidden();
});

test('the palette goes to folders, files, views and snippets', async ({ page }) => {
  await connected(page, undefined, '&snippets');
  await palette(page, '/etc/nginx');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('option').filter({ hasText: 'nginx.conf' })).toBeVisible();
  await palette(page, '/etc/nginx/nginx.conf');
  await page.keyboard.press('Enter');
  await expect(page.locator('.cm-content')).toContainText('user www-data');
  await expect(page.locator('.cm-content')).toBeFocused();
  await palette(page, 'compose.yml');
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toContainText('Search in /etc/nginx');
  await expect(dialog(page)).toContainText('Nothing found.');
  await page.keyboard.press('Escape');
  await palette(page, 'firewall of web');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: 'Firewall' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await palette(page, 'biggest folders');
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toContainText('Biggest folders');
});

test('in a narrow window the folders are a drawer', async ({ page }, info) => {
  await page.setViewportSize({ width: 800, height: 560 });
  await connected(page, 'Files');
  const tree = page.getByRole('tree');
  await expect(tree).toBeHidden();
  await button(page, 'Folders').click();
  await expect(tree).toBeVisible();
  await shot(page, info, 'drawer.png');
  expect(await overflowing(page)).toEqual([]);
  await tree.getByText('etc', { exact: true }).click();
  await expect(tree).toBeHidden();
  await expect(page.getByRole('option').filter({ hasText: 'nginx' })).toBeVisible();
  await button(page, 'Folders').click();
  await page.keyboard.press('Escape');
  await expect(tree).toBeHidden();
});

test('a terminal of this computer needs no server', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Add your first server' })).toBeVisible();
  await page.keyboard.press('Control+`');
  await button(page, 'Open one on this computer').click();
  await expect(page.getByRole('tab', { name: 'This computer' })).toBeVisible();
  await expect(page.locator('.xterm')).toBeVisible();
});

test('every view passes the checks for accessibility', async ({ page }) => {
  test.setTimeout(120_000);
  // Colours are only right when nothing fades in.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await connected(page, undefined, '&snippets');
  const views = [
    'Overview',
    'Files',
    'Projects',
    'Processes',
    'Docker',
    'Services',
    'Logs',
    'Database',
    'Tunnels',
    'More',
  ];
  for (const view of views) {
    await openTab(page, view);
    await page.waitForTimeout(300);
    await accessible(page, view);
  }
  const parts = page.getByRole('tablist', { name: 'Parts of the system' }).getByRole('tab');
  for (const name of await parts.allInnerTexts()) {
    await openTab(page, name, 'Parts of the system');
    await page.waitForTimeout(300);
    await accessible(page, name);
  }
  for (const name of ['Git accounts', 'Snippets', 'Activity', 'Settings', 'All servers']) {
    await button(page, name).click();
    await page.waitForTimeout(200);
    await accessible(page, name);
  }
  await palette(page, 'server');
  await accessible(page, 'palette');
  await page.keyboard.press('Escape');
  await button(page, 'Add server').first().click();
  await accessible(page, 'server dialog');
});

test('the first steps lead from a server to a project and then go away', async ({ page }, info) => {
  await page.setViewportSize({ width: 800, height: 560 });
  await page.goto('/?tour');
  const steps = page.getByRole('region', { name: 'First steps' });
  await expect(steps.locator('[aria-current]')).toHaveText('1 Add a server');
  expect(await overflowing(page)).toEqual([]);
  await shot(page, info, 'tour.png');
  await steps.getByRole('button', { name: 'Skip' }).click();
  await expect(steps).toBeHidden();

  await connected(page, undefined, '&tour');
  await expect(steps.locator('[aria-current]')).toHaveText('2 Open a folder');
  await steps.getByRole('button', { name: 'Go to Files' }).click();
  await expect(steps.locator('[aria-current]')).toHaveText('3 Create a project');
  await steps.getByRole('button', { name: 'Go to Projects' }).click();
  await expect(page.getByRole('tab', { name: 'Projects' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
});

test('updates are only offered by a build that knows where they are', async ({ page }) => {
  const open = async () => {
    await page.keyboard.press('ControlOrMeta+k');
    await page.keyboard.type('about');
    await page.keyboard.press('Enter');
  };
  await connected(page);
  await open();
  await expect(dialog(page)).toContainText('does not look for updates');
  await expect(button(page, 'Check for updates')).toBeHidden();
  await connected(page, undefined, '&updates');
  await open();
  await button(page, 'Check for updates').click();
  await expect(dialog(page)).toContainText('Version 9.0.0 is available.');
  await expect(dialog(page)).toContainText('Faster <b>copies</b>.');
  await button(page, 'Install and start again').click();
  await expect(page.getByText('The update could not be verified.')).toBeVisible();
});

for (const scale of [1.5, 2]) {
  test.describe(`at ${scale * 100}% scaling`, () => {
    // Scaling leaves fewer points for the window: a screen of 1920x1080 has 1280x720 or 960x540.
    test.use({
      deviceScaleFactor: scale,
      viewport: { width: 1920 / scale, height: Math.max(560, 1080 / scale) },
    });
    test('nothing is cut off', async ({ page }, info: TestInfo) => {
      await connected(page);
      for (const view of ['Overview', 'Files', 'Docker', 'Logs', 'More']) {
        await openTab(page, view);
        await page.waitForTimeout(150);
        expect(await overflowing(page), view).toEqual([]);
        await shot(page, info, `${view}.png`);
      }
    });
  });
}

test('@timing a click shows something at once', async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await connected(page);
  const slow: string[] = [];
  const all: number[] = [];
  for (const view of ['Files', 'Docker', 'Logs', 'Services', 'More', 'Overview', 'Files']) {
    const time = await page
      .getByRole('tab', { name: view, exact: true })
      .first()
      .evaluate(async (tab: HTMLElement) => {
        const started = performance.now();
        tab.click();
        while (tab.getAttribute('aria-selected') !== 'true')
          await new Promise((done) => requestAnimationFrame(done));
        await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
        return performance.now() - started;
      });
    all.push(Math.round(time));
    if (time > 100) slow.push(`${view}: ${Math.round(time)} ms`);
  }
  console.log(`click to picture: ${all.join(', ')} ms`);
  expect(slow).toEqual([]);
});
