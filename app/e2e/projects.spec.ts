import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    projectRequests: { do: string; account: string | null; [field: string]: unknown }[];
    projectFailsIn: (step: string, code?: string) => void;
  }
}

const card = (page: Page) => page.getByRole('article', { name: 'site' });
const status = (page: Page) => card(page).getByRole('status');
const asked = (page: Page) => page.evaluate(() => window.projectRequests);
const more = async (page: Page, item: string) => {
  await card(page).getByRole('button', { name: 'More for site' }).click();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
};

/** Creates the project from its folder, as a user would. */
async function project(page: Page) {
  await connected(page, 'Files');
  await page.getByRole('option').filter({ hasText: 'site' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Create a project from this folder' }).click();
  const dialog = page.getByRole('dialog', { name: 'Add project' });
  await expect(dialog.getByLabel('What VYRON found here')).toHaveValue('0');
  await dialog.getByRole('button', { name: 'Add project' }).click();
  await expect(card(page)).toBeVisible();
}

async function deploy(page: Page) {
  await card(page).getByRole('button', { name: 'Deploy', exact: true }).click();
  await expect(page.getByRole('dialog', { name: /which account/ })).toBeVisible();
  await page.keyboard.press('Enter');
}

for (const size of SIZES) {
  test(`projects fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await project(page);
    await deploy(page);
    await expect(status(page)).toContainText('Deploy finished');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `project-${size.width}.png`);
    await more(page, 'Edit project');
    await page.getByRole('button', { name: /^Migrate php/ }).click();
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `project-edit-${size.width}.png`);
    await page.keyboard.press('Escape');
    await more(page, 'History');
    await expect(page.getByRole('dialog', { name: 'History of site' })).toContainText('Reload PHP');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `project-history-${size.width}.png`);
  });
}

test('a failing step stops the deploy and is marked', async ({ page }, info) => {
  await project(page);
  await page.evaluate(() => window.projectFailsIn('Migrate'));
  await deploy(page);
  await expect(status(page)).toContainText('Deploy failed');
  const steps = card(page).getByRole('list', { name: 'Steps of Deploy' }).getByRole('listitem');
  await expect(steps.nth(2)).toContainText('failed');
  await expect(steps.nth(3)).toContainText('not run');
  await expect(page.getByText('Deploy failed for site.')).toBeVisible();
  await shot(page, info, 'project-failed.png');
  await more(page, 'History');
  const history = page.getByRole('dialog', { name: 'History of site' });
  // The step that failed is already open.
  await expect(history.locator('pre')).toHaveText('It did not work.');
  await expect(history.getByRole('button', { name: 'Go back to this version' })).toBeHidden();
  await history.getByRole('button', { name: 'Delete saved output' }).click();
  await expect(history).toContainText('The output of this run was deleted.');
});

test('a refused account can be changed without starting over', async ({ page }) => {
  await project(page);
  await page.evaluate(() => window.projectFailsIn('Pull', 'git_auth'));
  await deploy(page);
  await page.getByRole('button', { name: 'Choose another account' }).click();
  await page.keyboard.press('2');
  await page.keyboard.press('Enter');
  await expect(status(page)).toContainText('Deploy finished');
  expect((await asked(page)).map((request) => [request.do, request.account])).toEqual([
    ['deploy', 'g1'],
    ['deploy', 'g2'],
  ]);
});

test('commands: confirm, cancel, follow a log', async ({ page }) => {
  await project(page);
  await card(page).getByRole('button', { name: 'Clear caches' }).click();
  const confirm = page.getByRole('dialog', { name: 'Run Clear caches for site on web-eu?' });
  await expect(confirm).toContainText('php artisan optimize:clear');
  await confirm.getByRole('button', { name: 'Run' }).click();
  await expect(status(page)).toContainText('Clear caches finished');

  await deploy(page);
  await status(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(status(page)).toContainText('Deploy was cancelled');

  await card(page).getByRole('button', { name: 'Logs' }).click();
  await expect(page.getByLabel('Commands').getByRole('listitem').first()).toContainText('Running');
  // Following a log blocks nothing.
  await expect(card(page).getByRole('button', { name: 'Deploy', exact: true })).toBeEnabled();
});

test('rolling back needs the name', async ({ page }) => {
  await project(page);
  await deploy(page);
  await expect(status(page)).toContainText('Deploy finished');
  await more(page, 'Roll back');
  const dialog = page.getByRole('dialog', { name: /Go back to 1abcdef in site on web-eu/ });
  await expect(dialog.getByRole('button', { name: 'Roll back' })).toBeDisabled();
  await dialog.getByLabel('Confirmation text').fill('site');
  await dialog.getByRole('button', { name: 'Roll back' }).click();
  await expect(status(page)).toContainText('Roll back finished');
});

test('editing the env file offers a restart', async ({ page }) => {
  await project(page);
  await expect(card(page)).toContainText('.env lacks QUEUE');
  await card(page).getByRole('button', { name: 'Edit .env' }).click();
  await page.locator('.cm-content').click();
  await page.keyboard.press('ControlOrMeta+End');
  await page.keyboard.type('QUEUE=redis');
  await page.keyboard.press('ControlOrMeta+s');
  await page.getByRole('button', { name: 'Restart now' }).click();
  await expect.poll(async () => (await asked(page)).at(-1)?.['id']).toBe('c3');
});

test('a project is changed, used from the palette and removed', async ({ page }) => {
  await project(page);
  await more(page, 'Edit project');
  const dialog = page.getByRole('dialog', { name: 'Edit site' });
  await dialog.getByRole('button', { name: 'Remove Install' }).click();
  await expect(dialog.getByRole('button', { name: 'Remove the step Install' })).toBeHidden();
  await dialog.getByRole('button', { name: 'Add command' }).click();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByRole('alert')).toContainText('should run');
  await dialog.getByLabel('Command name').fill('Warm up');
  await dialog.getByLabel('What it runs').fill('curl -s localhost');
  await dialog.getByLabel('Add a step').selectOption({ label: 'Warm up' });
  await dialog.getByRole('button', { name: 'Run Warm up earlier' }).click();
  await dialog.getByLabel("Don't ask for the account").check();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(card(page).getByRole('button', { name: 'Warm up' })).toBeVisible();

  // Nothing is asked any more.
  await page.keyboard.press('ControlOrMeta+k');
  await page.getByRole('combobox').fill('site deploy');
  await page.keyboard.press('Enter');
  await expect(status(page)).toContainText('Deploy finished');
  await expect(card(page).getByRole('listitem')).toHaveText([
    /Pull/,
    /Migrate/,
    /Warm up/,
    /Reload/,
  ]);

  await more(page, 'Remove project');
  await page.getByRole('button', { name: 'Remove', exact: true }).click();
  await expect(page.getByText('No projects on web-eu yet.')).toBeVisible();
});

test('a folder that cannot be read says so in the dialog', async ({ page }) => {
  await connected(page, 'Projects');
  await page.getByRole('button', { name: 'Add project' }).click();
  await page.getByRole('textbox', { name: 'Folder' }).fill('/nowhere');
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('alert')).toContainText('It is not there.');
});
