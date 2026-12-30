import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, openTab, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    dockerRequests: Record<string, unknown>[];
    refuseDocker: () => void;
    floodLog: (lines: number) => void;
  }
}

const list = (page: Page, name = 'Containers') => page.getByRole('listbox', { name, exact: true });
const row = (page: Page, name: string | RegExp, where = 'Containers') =>
  list(page, where).getByRole('option', { name });
const part = (page: Page, name: string) =>
  page.getByRole('tablist', { name: 'Parts of Docker' }).getByRole('tab', { name }).click();
const sent = (page: Page) => page.evaluate(() => window.dockerRequests);
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const item = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true });

for (const size of SIZES) {
  test(`all parts fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'Docker');
    await expect(row(page, /shop-web-1/)).toContainText('Running, healthy');
    const check = async (name: string) => {
      expect(await overflowing(page), name).toEqual([]);
      await shot(page, info, `${name}-${size.width}.png`);
    };
    await check('containers');
    for (const [name, text] of [
      ['Stacks', 'monitoring'],
      ['Images', 'postgres:18'],
      ['Volumes', 'left-over'],
      ['Networks', 'shop_default'],
      ['Disk use', 'Build cache'],
    ] as const) {
      await part(page, name);
      await expect(page.getByRole('main').getByText(text, { exact: false }).first()).toBeVisible();
      await check(name.toLowerCase().replace(' ', '-'));
    }
    await part(page, 'Containers');
    await row(page, /shop-web-1/).click();
    await button(page, 'Logs').click();
    await expect(page.getByRole('log')).toContainText('connection to shop-db-1 refused');
    await check('logs');
    await button(page, 'Hide the dock').click();
    await row(page, /shop-web-1/).dblclick();
    await expect(page.getByRole('dialog')).toContainText('daemon off;');
    await check('container');
  });
}

test('containers are stopped, started and deleted after a question', async ({ page }) => {
  await connected(page, 'Docker');
  await row(page, /shop-web-1/).click();
  await button(page, 'Stop').click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText('Stop shop-web-1 on web-eu?');
  await dialog.getByRole('button', { name: 'Stop' }).click();
  await expect(row(page, /shop-web-1/)).toContainText('Stopped (143)');
  await button(page, 'Start').click();
  await expect(row(page, /shop-web-1/)).toContainText('Running');

  // Several at once.
  await row(page, /old-cache/).click();
  await row(page, /worker/).click({ modifiers: ['ControlOrMeta'] });
  await button(page, 'More').click();
  await item(page, 'Delete').click();
  await expect(dialog).toContainText('Delete 2 containers on web-eu?');
  await dialog.getByLabel('Also delete the volumes without a name').check();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await expect(list(page).getByRole('option')).toHaveCount(3);
  expect((await sent(page)).at(-1)).toMatchObject({ do: 'remove', volumes: true, force: false });

  await row(page, /shop-db-1/).click({ button: 'right' });
  await item(page, 'Rename').click();
  await page.getByLabel('New name').fill('bad name');
  await dialog.getByRole('button', { name: 'Rename' }).click();
  await expect(dialog).toContainText('starts with a letter');
  await page.getByLabel('New name').fill('database');
  await dialog.getByRole('button', { name: 'Rename' }).click();
  await expect(row(page, /database/)).toBeVisible();
});

test('details hide values, and limits and files are changed', async ({ page }) => {
  await connected(page, 'Docker');
  await row(page, /shop-web-1/).dblclick();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('tab', { name: 'Variables' }).click();
  await expect(dialog).toContainText('DB_PASSWORD');
  await expect(dialog).not.toContainText('s3cret');
  await dialog.getByLabel(/Show values/).check();
  await expect(dialog).toContainText('<i>s3cret</i>');
  await dialog.getByRole('tab', { name: 'Programs' }).click();
  await expect(dialog).toContainText('nginx: master process');
  await dialog.getByRole('tab', { name: 'Limits' }).click();
  await dialog.getByLabel('Memory in MB').fill('256');
  await dialog.getByLabel('Processors').fill('1.5');
  await dialog.getByRole('button', { name: 'Apply' }).click();
  await expect(page.getByText('shop-web-1 has new limits.')).toBeVisible();
  expect((await sent(page)).at(-1)).toMatchObject({
    policy: 'unless_stopped',
    memory: 256,
    cpus: 150,
  });
  await dialog.getByRole('tab', { name: 'Copy files' }).click();
  await dialog.getByLabel('Path in the container').fill('/etc/nginx');
  await dialog.getByLabel('Path on web-eu').fill('/home/deploy');
  await dialog.getByRole('button', { name: 'Copy out of the container' }).click();
  await expect(page.getByText('Copied to /home/deploy.')).toBeVisible();
});

test('a log is searched, paused, limited and stays small', async ({ page }) => {
  await connected(page, 'Docker');
  await row(page, /shop-web-1/).click();
  await button(page, 'Logs').click();
  const log = page.getByRole('log');
  await expect(log).toContainText('<b>x</b>');
  await expect(log.locator('.error')).toHaveCount(2);
  await expect(log.locator('.warn')).toHaveCount(1);
  await page.getByLabel('Search the log').fill('shop');
  await expect(log.locator('mark')).toHaveCount(2);
  await page.getByLabel('Regex').check();
  await page.getByLabel('Search the log').fill('5\\d\\d');
  await expect(page.getByText('2 lines')).toBeVisible();
  await page.getByLabel('Only matches').check();
  await expect(log.locator('.block > div')).toHaveCount(2);
  await page.getByLabel('Search the log').fill('(');
  await expect(page.getByText('Not a valid expression')).toBeVisible();
  await page.getByLabel('Search the log').fill('');

  await button(page, 'Pause').click();
  await page.evaluate(() => window.floodLog(20));
  await expect(button(page, 'Continue (20)')).toBeVisible();
  await expect(log).not.toContainText('line 25');
  await button(page, 'Continue (20)').click();
  await expect(log).toContainText('line 25');

  // Follows the end, unless one scrolled up.
  await page.evaluate(() => window.floodLog(7000));
  await expect(log.getByText('line 7025', { exact: true })).toBeInViewport();
  await expect(log.locator('.block > div')).toHaveCount(5000);
  await log.evaluate((element) => (element.scrollTop = 1000));
  await expect(button(page, 'To the end')).toBeVisible();
  await page.evaluate(() => window.floodLog(1));
  await button(page, 'To the end').click();
  await expect(log.getByText('line 7026', { exact: true })).toBeInViewport();

  await button(page, 'Time range').click();
  await page.getByLabel('From', { exact: true }).fill('2h');
  await page.getByLabel('Until', { exact: true }).fill('30m');
  await button(page, 'Show').click();
  await expect(log).toContainText('The log ended here.');
  expect((await sent(page)).at(-1)).toMatchObject({ since: '2h', until: '30m', follow: false });
});

test('stacks run their tasks in the dock', async ({ page }) => {
  await connected(page, 'Docker');
  await part(page, 'Stacks');
  const shop = page.getByRole('article', { name: 'shop' });
  await expect(shop).toContainText('Running');
  await shop.getByRole('button', { name: 'Update' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: 'Update' }).click();
  await expect(page.getByRole('group', { name: 'Output of Update shop' })).toBeVisible();
  expect((await sent(page)).at(-1)).toMatchObject({ task: 'update', services: [] });
  await shop.getByRole('button', { name: 'Actions for db' }).click();
  await item(page, 'Stop').click();
  await dialog.getByRole('button', { name: 'Stop' }).click();
  await expect(shop).toContainText('Partly running');
  expect((await sent(page)).at(-1)).toMatchObject({ task: 'stop', services: ['db'] });
  await shop.getByRole('button', { name: 'More for shop' }).click();
  await item(page, 'Take down and delete volumes').click();
  await expect(dialog).toContainText('databases');
  await dialog.getByRole('button', { name: 'Take down and delete volumes' }).click();
  // The file is still there, so it can be started again.
  const file = page.getByRole('article', { name: 'site' });
  await expect(file).toContainText('Not started yet');
  await file.getByRole('button', { name: 'More for site' }).click();
  await item(page, 'Edit docker-compose.yml').click();
  await expect(page.locator('.cm-content')).toContainText('image: nginx');
});

test('a compose file that Docker does not accept is not saved by accident', async ({ page }) => {
  await connected(page, 'Docker');
  await part(page, 'Stacks');
  await page
    .getByRole('article', { name: 'shop' })
    .getByRole('button', { name: 'More for shop' })
    .click();
  await item(page, 'Edit docker-compose.yml').click();
  await page.locator('.cm-content').click();
  await page.keyboard.press('ControlOrMeta+Home');
  await page.keyboard.type('imag: x\n');
  await button(page, 'Save').click();
  await expect(page.getByRole('alert')).toContainText("'imag' not allowed");
  await button(page, 'Save anyway').click();
  await expect(page.getByText('docker-compose.yml saved.')).toBeVisible();
});

test('images, volumes, networks and cleaning up', async ({ page }) => {
  await connected(page, 'Docker');
  const dialog = page.getByRole('dialog');
  await part(page, 'Images');
  await expect(row(page, /nginx:1.29/, 'Images')).toContainText('shop-web-1');
  await row(page, /No name/, 'Images').click();
  await button(page, 'Delete').click();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await expect(list(page, 'Images').getByRole('option')).toHaveCount(3);
  await button(page, 'Pull an image').click();
  await page.getByLabel('Name, for example nginx:1.29').fill('redis:8');
  await dialog.getByRole('button', { name: 'Pull' }).click();
  await expect(page.getByRole('group', { name: 'Output of Pull redis:8' })).toBeVisible();

  await part(page, 'Volumes');
  await row(page, /shop_data/, 'Volumes').click();
  await expect(button(page, 'Delete')).toBeDisabled();
  await button(page, 'Measure sizes').click();
  await expect(row(page, /shop_data/, 'Volumes')).toContainText('2.8 GB');
  await button(page, 'New volume').click();
  await page.getByLabel('Name', { exact: true }).fill('fresh');
  await dialog.getByRole('button', { name: 'Create' }).click();
  await expect(row(page, /fresh/, 'Volumes')).toBeVisible();

  await part(page, 'Networks');
  await row(page, /shop_default/, 'Networks').click();
  await button(page, 'Members').click();
  await dialog.getByLabel('Another container').selectOption({ label: 'old-cache' });
  await dialog.getByRole('button', { name: 'Connect', exact: true }).click();
  await expect(dialog.getByRole('listitem').filter({ hasText: 'old-cache' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Close' }).last().click();

  await part(page, 'Disk use');
  await button(page, 'Delete unused volumes').click();
  await expect(dialog).toContainText('database');
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('are free again.')).toBeVisible();
  expect((await sent(page)).at(-1)).toMatchObject({ do: 'prune', what: 'volumes' });
});

test('without the right to use Docker, sudo is offered and remembered', async ({ page }) => {
  await connected(page, 'Overview');
  await page.evaluate(() => window.refuseDocker());
  await page.getByRole('tab', { name: 'Docker', exact: true }).click();
  await expect(page.getByText('This user may not use Docker.')).toBeVisible();
  await button(page, 'Use sudo for Docker').click();
  await expect(row(page, /shop-web-1/)).toBeVisible();
  await row(page, /shop-web-1/).click();
  await button(page, 'Shell').click();
  await expect(page.getByRole('tab', { name: /shop-web-1/ })).toBeVisible();
  await expect
    .poll(async () => (await sent(page)).at(-1))
    .toMatchObject({ kind: 'container_shell', root: true });
});

test('a container in trouble is listed on the home view', async ({ page }) => {
  await connected(page, 'Docker');
  await expect(row(page, /worker/)).toBeVisible();
  await openTab(page, 'Overview');
  await expect(
    page.getByRole('list', { name: 'Containers in trouble' }).getByRole('button'),
  ).toContainText('keeps restarting');
  await button(page, 'All servers').click();
  const attention = page.getByRole('region', { name: 'Needs attention' });
  await attention.getByText(/worker-with.* keeps restarting/).click();
  await expect(row(page, /worker/)).toBeVisible();
});
