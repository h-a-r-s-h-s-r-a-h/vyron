import { expect, type Page, test } from '@playwright/test';

const app = (page: Page) => page.getByRole('heading', { name: 'Add your first server' });

test('first start: the keychain needs one click', async ({ page }, info) => {
  await page.goto('/?vault=missing');
  await expect(page.getByRole('heading', { name: 'Set up your vault' })).toBeVisible();
  await page.waitForFunction(() => [...document.images].every((image) => image.complete));
  await page.screenshot({ path: info.outputPath('first-start.png') });
  await page.getByRole('button', { name: 'Use the system keychain' }).click();
  await expect(app(page)).toBeVisible();
});

test('without a keychain a master password is required', async ({ page }) => {
  await page.goto('/?vault=missing&keychain=no');
  await page.getByRole('button', { name: 'Use the system keychain' }).click();
  await expect(page.getByText('This computer has no keychain')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Cancel' })).toBeHidden();
  await page.getByLabel('Master password').fill('long enough');
  await page.getByLabel('Repeat the password').fill('different');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('The two passwords are not the same.');
  await page.getByLabel('Repeat the password').fill('long enough');
  await page.keyboard.press('Enter');
  await expect(app(page)).toBeVisible();
});

test('locked: a wrong password is refused and cleared, the right one opens', async ({ page }) => {
  await page.goto('/?vault=locked');
  const field = page.getByLabel('Master password');
  await expect(field).toBeFocused();
  await field.fill('wrong');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('The password is not correct.');
  await expect(field).toHaveValue('');
  await expect(app(page)).toBeHidden();
  await field.fill('mock password');
  await page.keyboard.press('Enter');
  await expect(app(page)).toBeVisible();
  await page.keyboard.press('ControlOrMeta+Shift+L');
  await expect(field).toBeVisible();
  await expect(page.getByRole('navigation')).toBeHidden();
});

test('a repaired vault is announced', async ({ page }) => {
  await page.goto('/?vault=closed&recovered=yes');
  await expect(page.getByText('Its backup was restored.')).toBeVisible();
});

test('settings are saved at once and app lock can be switched on', async ({ page }, info) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Settings' }).click();
  await page.getByLabel('Scrollback').fill('5000');
  await page.getByLabel('Wrap long lines').check();
  await page.getByRole('button', { name: 'All servers' }).click();
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByLabel('Scrollback')).toHaveValue('5000');
  await expect(page.getByLabel('Wrap long lines')).toBeChecked();

  await page.getByRole('button', { name: 'Set a master password' }).click();
  await page.getByLabel('Master password', { exact: true }).fill('long enough');
  await page.getByLabel('Repeat the password').fill('long enough');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Lock VYRON' })).toBeVisible();
  await page.screenshot({ path: info.outputPath('settings.png'), animations: 'disabled' });
});
