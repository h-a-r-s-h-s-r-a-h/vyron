import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, openTab, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    serviceRequests: Record<string, unknown>[];
  }
}

const sent = (page: Page) => page.evaluate(() => window.serviceRequests);
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const row = (page: Page, name: RegExp) => page.getByRole('option', { name });
const dialog = (page: Page) => page.getByRole('dialog');
const kind = (page: Page, name: string) =>
  page
    .getByRole('tablist', { name: 'Kinds of services' })
    .getByRole('tab', { name, exact: true })
    .click();

for (const size of SIZES) {
  test(`services and logs fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'Services');
    const check = async (name: string) => {
      expect(await overflowing(page), name).toEqual([]);
      await shot(page, info, `${name}-${size.width}.png`);
    };
    await expect(row(page, /nginx/)).toContainText('Running');
    await check('services');
    await row(page, /nginx/).dblclick();
    await expect(dialog(page)).toContainText('LimitNOFILE=4096');
    await check('service');
    await button(page, 'Close').last().click();
    await kind(page, 'Timers');
    await expect(row(page, /certbot/)).toBeVisible();
    await check('timers');
    await kind(page, 'PM2');
    await expect(row(page, /api/)).toBeVisible();
    await check('pm2');
    await openTab(page, 'Logs');
    await expect(row(page, /access\.log/)).toContainText('uses sudo');
    await check('logs');
  });
}

test('services are started, stopped and switched on', async ({ page }) => {
  await connected(page, 'Services');
  await page.getByLabel('Show', { exact: true }).selectOption('failed');
  await expect(page.getByRole('option').filter({ hasText: 'Failed' })).toHaveCount(2);
  await page.getByLabel('Show', { exact: true }).selectOption('all');
  await row(page, /apache2/).click();
  await button(page, 'Start').click();
  await expect(row(page, /apache2/)).toContainText('Running');
  await button(page, 'More').click();
  await page.getByRole('menuitem', { name: 'Start with the server', exact: true }).click();
  await expect(row(page, /apache2/)).toContainText('Yes');
  await button(page, 'Stop').click();
  await dialog(page).getByRole('button', { name: 'Stop' }).click();
  await expect(row(page, /apache2/)).toContainText('Stopped');
  expect((await sent(page)).map((request) => request['action'])).toEqual([
    'start',
    'enable',
    'stop',
  ]);
  // Stopping the way in is something else.
  await row(page, /OpenBSD/).click();
  await button(page, 'Stop').click();
  await expect(dialog(page)).toContainText('can no longer log in');
});

test('supervisor asks for sudo, and logs of each kind are followed', async ({ page }) => {
  await connected(page, 'Services');
  await kind(page, 'Supervisor');
  await button(page, 'Use sudo').click();
  await row(page, /queue_00/).click();
  await button(page, 'Log').click();
  await expect(page.getByRole('log')).toContainText('started');
  await kind(page, 'PM2');
  await row(page, /api/).click();
  await button(page, 'Log').click();
  await expect.poll(async () => (await sent(page)).length).toBe(2);
  const [program, files] = await sent(page);
  expect(program).toMatchObject({ what: 'supervisor', name: 'queue:queue_00', root: true });
  expect(files).toMatchObject({
    what: 'file',
    paths: ['/home/deploy/.pm2/logs/api-out.log', '/home/deploy/.pm2/logs/api-error.log'],
  });
});

test('the journal offers sudo when it hides something', async ({ page }) => {
  await connected(page, 'Logs');
  await page.getByLabel('Journal of a service').fill('nginx');
  await page.getByLabel('Level').selectOption('warning');
  await button(page, 'Follow the journal').click();
  await button(page, 'Read it with sudo').click();
  await expect(page.getByRole('log')).toContainText('no disk');
  await expect(button(page, 'Read it with sudo')).toBeHidden();
  expect((await sent(page))[1]).toMatchObject({
    what: 'journal',
    unit: 'nginx',
    level: 'warning',
    boot: true,
    root: true,
  });
  await button(page, 'Save').click();
  await expect(page.getByText('The log was saved.')).toBeVisible();
  expect((await sent(page))[2]).toMatchObject({ do: 'save', log: { unit: 'nginx', root: true } });
});

test('files are followed, searched with their older versions, and emptied', async ({ page }) => {
  await connected(page, 'Logs');
  await row(page, /access\.log/).click();
  await button(page, 'Search older ones too').click();
  await page.getByLabel('Words').fill('500');
  await button(page, 'Search').click();
  await expect(page.getByRole('log')).toContainText('access.log.2.gz');
  await button(page, 'Hide the dock').click();
  await button(page, 'Empty').click();
  await expect(dialog(page)).toContainText('This uses sudo.');
  await dialog(page).getByRole('button', { name: 'Empty' }).click();
  await expect(row(page, /access\.log/)).toContainText('0 B');
  const [search, empty] = await sent(page);
  expect(search).toMatchObject({ what: 'search', words: '500', root: true });
  expect(empty).toMatchObject({ do: 'empty', path: '/var/log/nginx/access.log', root: true });
});
