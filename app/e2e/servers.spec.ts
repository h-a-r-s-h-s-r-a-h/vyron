import { expect, test } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

test('add a server, check its key, and see what it is', async ({ page }, info) => {
  await page.goto('/');
  await page.getByRole('main').getByRole('button', { name: 'Add server' }).click();
  await page.getByRole('button', { name: 'Save and connect' }).click();
  await expect(page.getByRole('alert')).toContainText('The host is not a valid name');
  await page.getByLabel('Host', { exact: true }).fill('web.example.com');
  await page.getByLabel('User name').fill('deploy');
  await page.getByLabel('Password', { exact: true }).fill('secret');
  await shot(page, info, 'add-server.png');
  await page.keyboard.press('Enter');
  await expect(page.getByText('SHA256:N0tA')).toBeVisible();
  await shot(page, info, 'host-key.png');
  await page.getByRole('button', { name: 'Trust and connect' }).click();
  await expect(page.getByText('Debian GNU/Linux 13 (trixie)')).toBeVisible();
  await expect(page.getByText('1 server connected')).toBeVisible();
});

for (const size of SIZES) {
  test(`server screens fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.goto('/?servers=many');
    await expect(page.getByRole('heading', { name: 'All servers' })).toBeVisible();
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `fleet-${size.width}.png`);
    await connected(page);
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `workspace-${size.width}.png`);
    await page.keyboard.press('ControlOrMeta+k');
    await page.keyboard.type('add server');
    await page.keyboard.press('Enter');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `server-dialog-${size.width}.png`);
  });
}

test('a saved password is kept without being shown', async ({ page }) => {
  await page.goto('/?servers=demo');
  await page.getByRole('main').getByRole('button', { name: 'web-eu', exact: true }).click();
  await page.getByRole('button', { name: 'Server actions' }).click();
  await page.getByRole('menuitem', { name: 'Edit' }).click();
  await expect(page.getByLabel('Password', { exact: true })).toHaveValue('');
  await expect(page.getByText('Saved. Leave empty to keep it.')).toBeVisible();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('dialog')).toBeHidden();
});

test('a production server is deleted only after typing its name', async ({ page }) => {
  await page.goto('/?servers=demo');
  await page
    .getByRole('navigation')
    .getByRole('button', { name: 'db-prod' })
    .click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  const confirm = page.getByRole('button', { name: 'Delete server' });
  await expect(confirm).toBeDisabled();
  await page.getByLabel('Confirmation text').fill('db-prod');
  await confirm.click();
  await expect(page.getByRole('button', { name: 'db-prod' })).toHaveCount(0);
});

test('notes are found by the palette and shown as text', async ({ page }) => {
  await connected(page);
  await expect(page.getByText('Renew the <b>contract</b> in May.')).toBeVisible();
  await page.getByRole('button', { name: 'All servers' }).first().click();
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type('contract');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'web-eu' })).toBeVisible();
});

test('import marks what is already saved, and the log can be searched', async ({ page }) => {
  await page.goto('/?servers=demo');
  await page.getByRole('button', { name: 'Import' }).click();
  await expect(page.getByText('Already saved')).toBeVisible();
  await page.getByRole('button', { name: 'Import 1 server' }).click();
  await expect(page.getByText('1 server imported.')).toBeVisible();
  await page.getByRole('button', { name: 'Activity' }).click();
  await expect(page.getByText('Look at the server')).toBeVisible();
  await page.getByLabel('Search the log').fill('pull');
  await expect(page.getByText('Look at the server')).toBeHidden();
  await expect(page.getByText('Exit 1')).toBeVisible();
});
