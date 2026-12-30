import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, openTab, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    databaseRequests: Record<string, unknown>[];
    openedLinks: string[];
    refuseDatabaseContainers: () => void;
  }
}

const sent = (page: Page) => page.evaluate(() => window.databaseRequests);
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const dialog = (page: Page) => page.getByRole('dialog');
const pick = (page: Page, name: string) =>
  page
    .getByRole('navigation', { name: 'Databases of web-eu' })
    .getByRole('button', { name })
    .click();

for (const size of SIZES) {
  test(`databases and tunnels fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'Database');
    const check = async (name: string) => {
      expect(await overflowing(page), name).toEqual([]);
      await shot(page, info, `${name}-${size.width}.png`);
    };
    await expect(page.getByText('VYRON has no login for this database yet.')).toBeVisible();
    await check('login-missing');
    await button(page, 'Log in').click();
    await check('login');
    await button(page, 'Cancel').click();
    await pick(page, 'shop-db-1');
    await expect(page.getByRole('option', { name: /shop/ })).toContainText('MB');
    await check('database');
    await pick(page, 'old-cache');
    await check('redis');
    await openTab(page, 'Tunnels');
    await expect(page.getByText('3 connections')).toBeVisible();
    await check('tunnels');
    await button(page, 'New tunnel').click();
    await page.getByLabel('Direction').selectOption('remote');
    await page.getByLabel('Also for other computers').check();
    await check('tunnel');
  });
}

test('a login is checked before it is saved', async ({ page }) => {
  await connected(page, 'Database');
  await button(page, 'Log in').click();
  await page.getByLabel('User', { exact: true }).fill('app');
  await page.getByLabel('Password', { exact: true }).fill('wrong');
  await button(page, 'Check and save').click();
  await expect(dialog(page).getByRole('alert')).toContainText('did not accept the login');
  await page.getByLabel('Password', { exact: true }).fill('right');
  await button(page, 'Check and save').click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.getByText('7 of 100')).toBeVisible();
  await expect(page.getByRole('main')).toContainText('MariaDB');
  await button(page, 'Login').click();
  await expect(dialog(page)).toContainText('Saved. Leave empty to keep it.');
});

test('Adminer asks for a login once when none fits', async ({ page }) => {
  await connected(page, 'Database');
  await button(page, 'Open in Adminer').click();
  await expect(dialog(page)).toContainText('VYRON asks for it only once.');
  await expect(page.getByLabel('User', { exact: true })).toBeFocused();
  await page.getByLabel('User', { exact: true }).fill('app');
  await expect(button(page, 'Save and open')).toBeDisabled();
  await page.getByLabel('Password', { exact: true }).fill('right');
  await button(page, 'Save and open').click();
  await expect(page.getByText(/^Adminer runs for /)).toBeVisible();
  await expect(dialog(page)).toBeHidden();
  await button(page, 'Stop Adminer').click();
  await button(page, 'Open in Adminer').click();
  await expect(page.getByText(/^Adminer runs for /)).toBeVisible();
});

test('Adminer is opened, and its end is noticed', async ({ page }) => {
  await connected(page, 'Database');
  await pick(page, 'shop-db-1');
  await button(page, 'Open in Adminer').click();
  await expect
    .poll(async () => (await sent(page)).map((request) => request['do']))
    .toEqual(['open', 'window']);
  expect((await sent(page))[0]).toMatchObject({
    database: { container: 'shop-db-1', login: { kind: 'container' } },
  });
  const notice = page.getByText('Adminer runs for shop-db-1 on web-eu.');
  await expect(notice).toBeVisible();
  await button(page, 'Stop Adminer').click();
  await expect(notice).toBeHidden();
});

test('backups are made, and restored after a question', async ({ page }) => {
  await connected(page, 'Database');
  await pick(page, 'shop-db-1');
  await expect(button(page, 'Back up')).toBeDisabled();
  await page.getByRole('option', { name: /shop/ }).click();
  await button(page, 'Back up').click();
  await expect(page.getByText('Saved a backup of shop.')).toBeVisible();
  await button(page, 'Restore').click();
  await expect(dialog(page)).toContainText('Restore shop on web-eu?');
  await expect(dialog(page)).toContainText('/home/user/chosen.sql.gz');
  expect(await sent(page)).toHaveLength(1);
  await dialog(page).getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('Restored shop.')).toBeVisible();
  const [backup, restore] = await sent(page);
  expect(backup).toMatchObject({ kind: 'database', task: 'backup', name: 'shop' });
  expect(String(backup?.['to'])).toMatch(/shop-\d{4}-\d\d-\d\d\.sql\.gz$/);
  expect(restore).toMatchObject({ task: 'restore', from: '/home/user/chosen.sql.gz' });
});

test('redis gets a tunnel, and refused containers offer sudo', async ({ page }) => {
  await connected(page, 'Database');
  await pick(page, 'old-cache');
  await expect(button(page, 'Open in Adminer')).toBeHidden();
  await expect(page.getByText('db0, 214 keys')).toBeVisible();
  await expect(button(page, 'Back up')).toBeHidden();
  await button(page, 'Open a tunnel').click();
  await expect(page.getByRole('status')).toContainText('127.0.0.1:400');
  await page.evaluate(() => window.refuseDatabaseContainers());
  await button(page, 'Look again').click();
  await expect(button(page, 'Use sudo for them')).toBeVisible();
});

test('tunnels are made, started, stopped and deleted', async ({ page }) => {
  await connected(page, 'Tunnels');
  await button(page, 'New tunnel').click();
  await page.getByLabel('Name').fill('Metrics page');
  await page.getByLabel('Port on this computer').fill('70000');
  await expect(dialog(page).getByRole('alert')).toContainText('1 to 65535');
  await page.getByLabel('Port on this computer').fill('');
  await page.getByLabel('Port', { exact: true }).fill('9090');
  await page.getByLabel('It is a web page').check();
  await button(page, 'Save and start').click();
  const row = page.getByRole('listitem').filter({ hasText: 'Metrics page' });
  await expect(row).toContainText('0 connections');
  await row.getByRole('button', { name: 'Open in browser' }).click();
  await expect
    .poll(() => page.evaluate(() => window.openedLinks))
    .toEqual([expect.stringMatching(/^http:\/\/127\.0\.0\.1:40\d{3}$/)]);
  await row.getByRole('button', { name: 'Stop Metrics page' }).click();
  await expect(row).toContainText('Stopped');
  await row.getByRole('button', { name: 'More for Metrics page' }).click();
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  await dialog(page).getByRole('button', { name: 'Delete' }).click();
  await expect(row).toBeHidden();
});

test('a port of a container opens in the browser', async ({ page }) => {
  await connected(page, 'Docker');
  await page.getByRole('option', { name: /shop-web-1/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Open port 8080 in the browser' }).click();
  await expect.poll(() => page.evaluate(() => window.openedLinks)).toHaveLength(1);
  expect((await sent(page))[0]).toMatchObject({ host: '127.0.0.1', port: 8080, web: true });
});
