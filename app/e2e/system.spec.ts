import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    systemRequests: Record<string, unknown>[];
  }
}

const sent = (page: Page) => page.evaluate(() => window.systemRequests);
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const dialog = (page: Page) => page.getByRole('dialog');
const part = (page: Page, name: string) =>
  page
    .getByRole('tablist', { name: 'Parts of the system' })
    .getByRole('tab', { name, exact: true })
    .click();
const openSnippets = (page: Page) => page.getByRole('button', { name: 'Snippets' }).click();

for (const size of SIZES) {
  test(`system tools and snippets fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'More', '&snippets');
    const check = async (name: string) => {
      expect(await overflowing(page), name).toEqual([]);
      await shot(page, info, `${name}-${size.width}.png`);
    };
    await expect(page.getByText('shop.example.com, www.shop.example.com')).toBeVisible();
    await check('web');
    await part(page, 'Certificates');
    await page.getByLabel(/^Address/).fill('https://shop.example.com/');
    await button(page, 'Look').click();
    await expect(page.getByText('It is not for this name.')).toBeVisible();
    await check('certificates');
    await part(page, 'Cron');
    await expect(page.getByText('/srv/shop/backup.sh --all')).toBeVisible();
    await check('cron');
    await button(page, 'New job').click();
    await expect(dialog(page)).toContainText('At 03:00 every day');
    await check('cron-job');
    await button(page, 'Cancel').click();
    await part(page, 'Firewall');
    const sudo = button(page, 'Read them with sudo');
    if (await sudo.isVisible()) await sudo.click();
    await expect(page.getByText('ufw is off')).toBeVisible();
    await check('firewall');
    await part(page, 'Updates');
    await expect(page.getByText('4 updates, 2 for security')).toBeVisible();
    await check('updates');
    await part(page, 'Power');
    await check('power');
    await openSnippets(page);
    await expect(page.getByText('What fills the disk')).toBeVisible();
    await check('snippets');
    await button(page, 'Run Biggest folders').click();
    await expect(dialog(page).getByLabel('folder')).toHaveAttribute('placeholder', '/var');
    await check('snippet-run');
    await button(page, 'Cancel').click();
    await button(page, 'New snippet').click();
    await check('snippet');
  });
}

test('a site is switched off after a question, and a configuration is tested', async ({ page }) => {
  await connected(page, 'More');
  await button(page, 'Switch shop off').click();
  await expect(dialog(page)).toContainText('can no longer be reached');
  await button(page, 'Switch off').last().click();
  await expect(button(page, 'Switch shop on')).toBeVisible();
  await button(page, 'Test and reload').first().click();
  await expect(page.getByText('nginx uses the new configuration.')).toBeVisible();
  expect(await sent(page)).toEqual([
    { do: 'switch', kind: 'nginx', path: '/etc/nginx/sites-available/shop', on: false },
    { do: 'test', kind: 'nginx' },
    { do: 'test', kind: 'nginx', reload: true },
  ]);
});

test('a wrong configuration is explained and not reloaded', async ({ page }) => {
  await connected(page, 'More', '&system=wrong');
  await button(page, 'Test and reload').first().click();
  await expect(dialog(page)).toContainText('unknown directive "servr_name"');
  expect((await sent(page)).some((request) => request['reload'])).toBe(false);
});

test('cron jobs are added, switched off, run and deleted', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Cron');
  await button(page, 'New job').click();
  await dialog(page).getByLabel('Schedule').fill('*/5 * *');
  await expect(dialog(page).getByText('A schedule has five parts.')).toBeVisible();
  await expect(button(page, 'Save')).toBeDisabled();
  await dialog(page).getByLabel('Often used').selectOption('Every 5 minutes');
  await dialog(page).getByLabel('Command').fill('/srv/shop/sync');
  await expect(dialog(page)).toContainText('Every 5 minutes. Next:');
  await button(page, 'Save').click();
  await button(page, 'Switch /srv/shop/sync off').click();
  await expect(button(page, 'Switch /srv/shop/sync on')).toBeVisible();
  await button(page, 'More for /srv/shop/backup.sh --all').click();
  await page.getByRole('menuitem', { name: 'Run now' }).click();
  await expect(page.getByText('ran line 1').first()).toBeVisible();
  await button(page, 'More for /srv/shop/backup.sh --all').click();
  await page.getByRole('menuitem', { name: 'Change' }).click();
  await expect(dialog(page).getByLabel('Schedule')).toHaveValue('0 3 * * *');
  await button(page, 'Cancel').click();
  await button(page, 'More for /srv/shop/backup.sh --all').click();
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  await button(page, 'Delete').click();
  await expect(button(page, 'More for /srv/shop/backup.sh --all')).toHaveCount(0);
  const saves = (await sent(page)).filter((request) => request['do'] === 'save');
  expect(saves.at(-1)?.['text']).toBe(
    '# Backups\n#*/5 * * * * /usr/bin/true\n#*/5 * * * * /srv/shop/sync',
  );
  expect(saves.at(-1)?.['before']).toBe(saves.at(-2)?.['text']);
});

test('the firewall is only switched on with a way in for SSH', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Firewall');
  const sudo = button(page, 'Read them with sudo');
  if (await sudo.isVisible()) await sudo.click();
  await button(page, 'New rule').click();
  await dialog(page).getByLabel('Port or range').fill('http');
  await button(page, 'Add rule').click();
  await expect(dialog(page)).toContainText('That is not a port.');
  await dialog(page).getByLabel('Port or range').fill('6000-6007');
  await button(page, 'Add rule').click();
  await expect(page.getByText('port 6000:6007/tcp from everywhere')).toBeVisible();
  await button(page, 'Switch on').click();
  await expect(dialog(page)).toContainText('No rule lets SSH in');
  await button(page, 'Allow SSH and switch on').click();
  await expect(page.getByText('ufw is on')).toBeVisible();
  expect((await sent(page)).at(-1)).toEqual({ do: 'enable', allow_ssh: true });
});

test('updates are installed in a terminal', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Updates');
  await button(page, 'Look for new ones').click();
  await expect(page.getByText('Still running old versions: nginx.service.')).toBeVisible();
  await button(page, 'Install').click();
  await expect(dialog(page)).toContainText('sudo apt-get upgrade');
  await button(page, 'Open the terminal').click();
  await expect(page.getByRole('tab', { name: /Updates of web-eu/ })).toBeVisible();
});

test('a restart needs the name of the server', async ({ page }) => {
  await connected(page, 'More');
  await part(page, 'Power');
  await button(page, 'Restart').click();
  const confirm = dialog(page).getByRole('button', { name: 'Restart', exact: true });
  await expect(confirm).toBeDisabled();
  await dialog(page).getByRole('textbox').fill('web-eu');
  await confirm.click();
  await expect(page.getByText(/web-eu restarts/)).toBeVisible();
  expect(await sent(page)).toEqual([{ do: 'power', action: 'reboot' }]);
});

test('snippets are saved, filled in and run', async ({ page }) => {
  await connected(page);
  await openSnippets(page);
  await button(page, 'New snippet').click();
  await dialog(page).getByLabel('Name').fill('Restart the queue');
  await dialog(page).getByLabel('Command').fill('queue {{action}} --db {{DB_PASSWORD}}');
  await button(page, 'Save').click();
  await button(page, 'Run Restart the queue').click();
  await expect(button(page, 'Run')).toBeDisabled();
  await dialog(page).getByLabel('action').fill('restart');
  await expect(dialog(page).getByLabel('DB_PASSWORD')).toHaveAttribute('type', 'password');
  await dialog(page).getByLabel('DB_PASSWORD').fill('x');
  await button(page, 'Run').click();
  await expect(page.getByText('web: queue restart --db x').first()).toBeVisible();
  await button(page, 'Edit Restart the queue').click();
  await dialog(page).getByLabel('Name').fill('Queue');
  await button(page, 'Save').click();
  await button(page, 'Delete Queue').click();
  await button(page, 'Delete').click();
  await expect(page.getByText('No snippets yet.')).toBeVisible();
});

test('a snippet runs on files that were chosen', async ({ page }) => {
  await connected(page, 'Files', '&snippets');
  const file = page.getByRole('option').filter({ hasNotText: '..' }).last();
  await file.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Run a snippet on it' }).click();
  await expect(dialog(page)).toContainText('sha256sum {{files}}');
  await button(page, 'Run').click();
  await expect(page.getByText(/web: sha256sum \//).first()).toBeVisible();
});

test('a wrong configuration is put back, a right one can be reloaded', async ({ page }) => {
  await connected(page, 'More');
  await button(page, 'Edit /etc/nginx/nginx.conf').click();
  const text = page.locator('.cm-content');
  await expect(text).toBeVisible();
  await text.click();
  await page.keyboard.press('Control+End');
  await page.keyboard.type('nonsense');
  await page.keyboard.press('Control+s');
  await expect(page.getByText(/The old content was put back/).first()).toBeVisible();
  for (let i = 0; i < 'nonsense'.length; i += 1) await page.keyboard.press('Backspace');
  await page.keyboard.type('# right');
  await page.keyboard.press('Control+s');
  await page.getByRole('button', { name: 'Reload now' }).click();
  await expect(page.getByText('nginx uses the new configuration.')).toBeVisible();
});

test('one snippet runs on two servers, with the results side by side', async ({ page }) => {
  await connected(page, undefined, '&snippets');
  await page
    .getByRole('navigation')
    .getByRole('button', { name: /db-prod/ })
    .click();
  await button(page, 'Connect').click();
  const trust = button(page, 'Trust and connect');
  await trust.click();
  await expect(
    page.getByRole('navigation').getByRole('button', { name: /^Connected db-prod/ }),
  ).toBeVisible();
  await openSnippets(page);
  await button(page, 'Run Biggest folders').click();
  await dialog(page).getByLabel('web-eu').check();
  await dialog(page).getByLabel('db-prod').check();
  await expect(dialog(page)).toContainText('db-prod (production)');
  await button(page, 'Run on 2 servers').click();
  for (const name of ['web-eu', 'db-prod']) {
    const result = page.getByRole('region', { name, exact: true });
    await expect(result).toContainText('Finished');
    await expect(result).toContainText('du -xh /var');
  }
  await button(page, 'Close the results').click();
  await expect(page.getByRole('region', { name: 'db-prod', exact: true })).toHaveCount(0);
});
