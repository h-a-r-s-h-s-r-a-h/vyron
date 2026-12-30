import { expect, type Page, test } from '@playwright/test';

import { failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

/** Opens the app and waits until it is mounted, so key presses reach it. */
async function open(page: Page) {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Add your first server' })).toBeVisible();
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
  await page.keyboard.press('ControlOrMeta+k');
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
