import { expect, test, type Page } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

const typed = (page: Page) =>
  page.evaluate(() => (window as unknown as { typedInto: () => string[] }).typedInto());

async function open(page: Page) {
  await connected(page, 'Files');
  await page.getByRole('option').filter({ hasText: 'site' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Open terminal here' }).click();
  await expect(page.locator('.xterm-helper-textarea')).toBeFocused();
}

async function send(page: Page, line: string) {
  await page.keyboard.type(line);
  await page.keyboard.press('Enter');
}

for (const size of SIZES) {
  test(`a terminal fits ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await open(page);
    await send(page, 'colors');
    await page.keyboard.press('ControlOrMeta+Shift+D');
    await expect(page.locator('.xterm')).toHaveCount(2);
    await expect(page.locator('.xterm-helper-textarea').nth(1)).toBeFocused();
    await page.keyboard.press('ControlOrMeta+Shift+E');
    await expect(page.locator('.xterm')).toHaveCount(3);
    expect(await overflowing(page)).toEqual([]);
    await page.waitForTimeout(200);
    await shot(page, info, `terminal-${size.width}.png`);
  });
}

test('typing, keys of the shell, and surviving other views', async ({ page }) => {
  await open(page);
  // Ctrl+K and Ctrl+L belong to the shell here, not to the app.
  await page.keyboard.press('Control+k');
  await page.keyboard.press('Control+l');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => typed(page)).toEqual(['\x0b\x0c']);
  await page.keyboard.press('Enter');
  await send(page, 'size');
  await page.keyboard.press('Control+`');
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.keyboard.press('Control+`');
  await page.locator('.xterm').click();
  await send(page, 'pwd');
  const all = await typed(page);
  expect(all).toHaveLength(1);
  expect(all[0]).toContain('size\rpwd\r');
});

test('a paste with several lines asks first', async ({ page }) => {
  await open(page);
  const paste = (text: string) =>
    page.locator('.xterm-helper-textarea').evaluate((element, content) => {
      const data = new DataTransfer();
      data.setData('text/plain', content);
      element.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }),
      );
    }, text);
  await paste('one line');
  await expect.poll(() => typed(page)).toEqual(['one line']);
  await paste('first\nsecond');
  await expect(page.getByRole('dialog', { name: 'Paste 2 lines?' })).toBeVisible();
  expect(await typed(page)).toEqual(['one line']);
  await page.getByRole('textbox', { name: 'Text' }).fill('first\nchanged');
  await page.getByRole('button', { name: 'Paste', exact: true }).click();
  await expect.poll(() => typed(page)).toEqual(['one linefirst\rchanged']);
});

test('typing into several terminals', async ({ page }, info) => {
  await open(page);
  await page.keyboard.press('ControlOrMeta+Shift+D');
  await expect(page.locator('.xterm')).toHaveCount(2);
  await page.getByRole('button', { name: 'More ways to open' }).click();
  await page.getByRole('menuitem', { name: 'Type into several' }).click();
  await page.getByRole('button', { name: 'Start' }).click();
  await expect(page.getByText('Typing goes to 2 terminals')).toBeVisible();
  await page.locator('.xterm').first().click();
  await page.keyboard.type('both');
  await expect.poll(() => typed(page)).toEqual(['both', 'both']);
  await shot(page, info, 'broadcast.png');
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await page.locator('.xterm').first().click();
  await page.keyboard.type('!');
  await expect.poll(() => typed(page)).toEqual(['both!', 'both']);
});

test('hidden output and the bell are marked, tabs move and close', async ({ page }) => {
  await open(page);
  await send(page, 'bell');
  await page.keyboard.press('ControlOrMeta+Shift+T');
  await expect(page.getByRole('tab', { name: /web-eu/ })).toHaveCount(2);
  await expect(page.getByRole('tab', { name: /web-eu/ }).last()).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await page.evaluate(() => (window as unknown as { ringBell: () => void }).ringBell());
  await expect(page.getByLabel('The bell rang')).toBeVisible();
  await page.getByRole('tab', { name: 'web-eu: site' }).click();
  await expect(page.getByLabel('The bell rang')).toHaveCount(0);
  await page.getByRole('tab', { name: 'web-eu: site' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Move right' }).click();
  await expect(page.getByRole('tab', { name: /web-eu/ }).last()).toHaveText(/site/);
  await page.getByRole('tab', { name: 'web-eu: site' }).dblclick();
  await page.getByLabel('Name', { exact: true }).fill('build');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('tab', { name: 'build' })).toBeVisible();
  await page.locator('.xterm').click();
  await send(page, 'exit');
  await expect(page.getByRole('tab', { name: 'build' })).toHaveCount(0);
});

test('a lost terminal opens again in the same folder', async ({ page }) => {
  await open(page);
  const folders = () =>
    page.evaluate(() => (window as unknown as { shellFolders: () => string[] }).shellFolders());
  await send(page, 'cd /etc/nginx');
  await expect.poll(folders).toEqual(['/etc/nginx']);
  await page.evaluate(() => (window as unknown as { loseTerminals: () => void }).loseTerminals());
  expect(await typed(page)).toEqual([]);
  await page.keyboard.press('Enter');
  await expect.poll(() => typed(page)).toEqual(['']);
  expect(await folders()).toEqual(['/etc/nginx']);
  await page.getByRole('treeitem', { name: 'etc' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Go here in the terminal' }).click();
  await expect.poll(() => typed(page)).toEqual(["cd -- '/etc'\r"]);
  await page.getByRole('button', { name: 'More ways to open' }).click();
  await page.getByRole('menuitem', { name: 'Join tmux session work' }).click();
  await expect(page.getByRole('tab', { name: 'work' })).toBeVisible();
});
