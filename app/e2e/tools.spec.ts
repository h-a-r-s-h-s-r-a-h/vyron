import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, openTab, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    toolRequests: Record<string, unknown>[];
  }
}

const sent = (page: Page) => page.evaluate(() => window.toolRequests);
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const dialog = (page: Page) => page.getByRole('dialog');
const part = (page: Page, name: string) => openTab(page, name, 'Parts of the system');
const region = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const file = (page: Page, name: string) => page.getByRole('option').filter({ hasText: name });

async function site(page: Page) {
  await connected(page, 'Files');
  await file(page, 'site').dblclick();
  await expect(file(page, 'docker-compose.yml')).toBeVisible();
}

/** Connects the second server as well, and comes back. */
async function second(page: Page) {
  await page
    .getByRole('navigation')
    .getByRole('button', { name: /db-prod/ })
    .first()
    .click();
  await button(page, 'Connect').click();
  await button(page, 'Trust and connect').click();
  await expect(page.getByText('2 servers connected')).toBeVisible();
  await page
    .getByRole('navigation')
    .getByRole('button', { name: /web-eu/ })
    .first()
    .click();
}

for (const size of SIZES) {
  test(`the extra tools fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'More');
    const check = async (name: string) => {
      expect(await overflowing(page), name).toEqual([]);
      await shot(page, info, `${name}-${size.width}.png`);
    };
    await part(page, 'Network');
    await expect(page.getByText('nameserver 127.0.0.53')).toBeVisible();
    await page.getByLabel('Name or address').fill('example.com');
    await button(page, 'Start').click();
    await expect(page.getByText('Finished', { exact: true })).toBeVisible();
    await check('network');
    await part(page, 'Disks');
    await button(page, 'Measure').click();
    await expect(page.getByText('var/', { exact: true })).toBeVisible();
    await button(page, 'Look what can go with sudo').click();
    await expect(page.getByText('Downloaded packages')).toBeVisible();
    await check('disks');
    await part(page, 'Users');
    await button(page, 'Read everything with sudo').click();
    await expect(page.getByText('Expired')).toBeVisible();
    await check('users');
    await button(page, 'Login keys of anna').click();
    await expect(dialog(page)).toContainText('anna@laptop');
    await check('keys');
    await button(page, 'Close').last().click();
    await part(page, 'Security');
    await button(page, 'Show who is shut out, with sudo').click();
    await expect(page.getByText('412 since it started')).toBeVisible();
    await check('security');
    await part(page, 'System');
    await expect(page.getByText('v24.11.0', { exact: true })).toBeVisible();
    await check('host');
    await openTab(page, 'Logs');
    await page.getByRole('listbox').getByRole('option').first().click();
    await button(page, 'Count visits').click();
    await expect(dialog(page)).toContainText('/wp-login.php');
    await check('visits');
  });
}

test('network tools say what they do, and an address gets its https', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Network');
  await page.getByLabel('Tool', { exact: true }).selectOption('http');
  await page.getByLabel('Address, asked from the server').fill('shop.example.com');
  await button(page, 'Start').click();
  await expect(page.getByText('Finished', { exact: true })).toBeVisible();
  await page.getByLabel('Tool', { exact: true }).selectOption('port');
  await page.getByLabel('Port', { exact: true }).fill('1');
  await button(page, 'Start').click();
  await expect(page.getByText('Failed', { exact: true })).toBeVisible();
  expect(await sent(page)).toMatchObject([
    { tool: 'http', url: 'https://shop.example.com' },
    { tool: 'port', host: 'shop.example.com', port: 1 },
  ]);
});

test('room is made only after a question', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Disks');
  await button(page, 'Look what can go with sudo').click();
  await expect(button(page, 'Make room: Old packed logs')).toBeDisabled();
  await button(page, 'Make room: Downloaded packages').click();
  await expect(dialog(page)).toContainText('apt-get clean');
  expect(await sent(page)).toEqual([]);
  await dialog(page).getByRole('button', { name: 'Make room' }).click();
  await expect(page.getByText(/are free again/)).toBeVisible();
  expect(await sent(page)).toEqual([{ do: 'clean', what: 'packages' }]);
  await region(page, 'What is large').getByRole('button', { name: 'Measure' }).click();
  await page.getByRole('button', { name: /^var\/ / }).click();
  await expect(page.getByLabel('Folder', { exact: true })).toHaveValue('/var');
  await expect(page.getByRole('button', { name: /^lib\// })).toBeVisible();
});

test('a login is ended, and login keys are added and removed', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Users');
  await expect(region(page, 'Logged in now').getByText('VYRON itself')).toBeVisible();
  await button(page, 'Disconnect anna, process 90').click();
  await dialog(page).getByRole('button', { name: 'Disconnect' }).click();
  await expect(button(page, 'Disconnect anna, process 90')).toBeHidden();
  await expect(page.getByText('www-data')).toBeHidden();
  await page.getByLabel('Also those of programs').check();
  await expect(button(page, 'Login keys of www-data')).toBeVisible();

  await button(page, 'Login keys of anna').click();
  await page.getByLabel('Add a public key').fill('hello');
  await button(page, 'Add the key').click();
  await expect(dialog(page).getByRole('alert')).toContainText('not a public key');
  await page.getByLabel('Add a public key').fill('ssh-ed25519 AAAAC3 anna@phone');
  await button(page, 'Add the key').click();
  await button(page, 'Remove anna@laptop').click();
  await expect(dialog(page).last()).toContainText('can no longer log in as anna');
  await button(page, 'Remove the key').click();
  await expect(button(page, 'Remove anna@laptop')).toBeHidden();
  await expect(button(page, 'Remove anna@phone')).toBeVisible();
  expect((await sent(page)).at(-1)).toMatchObject({ do: 'remove_key', user: 'anna', root: true });
});

test('the check-up looks again with sudo, and an address is shut out', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Security');
  const first = region(page, 'Check-up').getByRole('listitem').first();
  await expect(first).toContainText('Fix this');
  await expect(page.getByText('Not known')).toBeVisible();
  await button(page, 'Check everything with sudo').click();
  await expect(page.getByText('Not known')).toBeHidden();
  await button(page, 'Show who is shut out, with sudo').click();
  await button(page, 'Let 192.0.2.66 in again').click();
  await expect(page.getByText('Nobody is shut out')).toBeVisible();
  await page.getByLabel('Address', { exact: true }).fill('192.0.2.7');
  await button(page, 'Shut out').click();
  await dialog(page).getByRole('button', { name: 'Shut out' }).click();
  await expect(button(page, 'Let 192.0.2.7 in again')).toBeVisible();
});

test('name and time zone change after a question', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'System');
  await expect(page.getByText(/behind this computer/)).toBeVisible();
  await page.getByLabel('Time zone').selectOption('Europe/Berlin');
  await button(page, 'Change the time zone').click();
  await dialog(page).getByRole('button', { name: 'Change the time zone' }).click();
  await expect(page.getByText('The time zone is Europe/Berlin.')).toBeVisible();
  await page.getByLabel('Name of the server').fill('shop-1');
  await button(page, 'Change the name').click();
  await dialog(page).getByRole('button', { name: 'Change the name' }).click();
  await expect(page.getByText('The server is called shop-1.')).toBeVisible();
});

test('find and replace shows every change first', async ({ page }, info) => {
  await site(page);
  await button(page, 'More').click();
  await page.getByRole('menuitem', { name: 'Find and replace here' }).click();
  await page.getByLabel('Find', { exact: true }).fill('nginx');
  await page.getByLabel('Replace with').fill('nginx:1.29');
  await button(page, 'Show the changes').click();
  await expect(dialog(page)).toContainText('image: nginx:1.29');
  await shot(page, info, 'replace.png');
  await page.getByLabel('docker-compose.yml').uncheck();
  await expect(dialog(page).getByRole('button', { name: 'Replace', exact: true })).toBeDisabled();
  await page.getByLabel('docker-compose.yml').check();
  await button(page, 'Replace 1 in 1 file on web-eu').click();
  await expect(page.getByText(/^Changed 1 file\./)).toBeVisible();
  await file(page, 'docker-compose.yml').dblclick();
  await expect(page.locator('.cm-content')).toContainText('image: nginx:1.29');
});

test('two files are compared', async ({ page }) => {
  await site(page);
  await file(page, 'docker-compose.yml').click();
  await file(page, 'a name with').click({ modifiers: ['ControlOrMeta'] });
  await file(page, 'a name with').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Compare the two' }).click();
  await expect(dialog(page)).toContainText('image: nginx');
  await dialog(page).getByRole('button', { name: 'Close' }).last().click();
  await file(page, 'docker-compose.yml').click();
  await file(page, 'docker-compose.yml').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Compare with another file' }).click();
  await page.getByLabel('With the file').fill('/etc/nginx/nginx.conf');
  await button(page, 'Compare').click();
  await expect(dialog(page)).toContainText('user www-data;');
});

test('files go to another server after a comparison', async ({ page }, info) => {
  await site(page);
  await second(page);
  await expect(file(page, 'public')).toBeVisible();
  await file(page, 'public').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Copy to another server' }).click();
  await button(page, 'Compare').click();
  await expect(dialog(page)).toContainText('Replaced: 1');
  await expect(button(page, 'Copy')).toBeVisible();
  // Another answer needs another comparison.
  await page.getByLabel('Move to the trash there what is not here').check();
  await expect(button(page, 'Copy')).toBeHidden();
  await button(page, 'Compare').click();
  await expect(dialog(page)).toContainText('To the trash: 1');
  await shot(page, info, 'send.png');
  await button(page, 'Copy').click();
  // The other server is a production server.
  const question = dialog(page).last();
  await expect(question).toContainText('on db-prod?');
  await question.getByRole('textbox').fill('db-prod');
  await question.getByRole('button', { name: 'Copy' }).click();
  await expect
    .poll(() => sent(page))
    .toMatchObject([
      { kind: 'sync', names: ['public'], to_server: 'db', delete: true, to: '/home/deploy/site' },
    ]);
});

test('a file of the system opens with sudo', async ({ page }) => {
  await connected(page, 'More');
  await page.getByRole('button', { name: 'Edit /etc/nginx/nginx.conf' }).click();
  await expect(page.locator('.cm-content')).toContainText('user www-data');
  await expect(page.getByText('with sudo', { exact: true })).toBeVisible();
});
