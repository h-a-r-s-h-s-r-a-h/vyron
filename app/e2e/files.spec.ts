import { expect, test, type Page } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

const row = (page: Page, name: string) => page.getByRole('option').filter({ hasText: name });

async function site(page: Page) {
  await connected(page, 'Files');
  await row(page, 'site').dblclick();
  await expect(row(page, 'docker-compose.yml')).toBeVisible();
}

for (const size of SIZES) {
  test(`files fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await site(page);
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `files-${size.width}.png`);
    await row(page, 'docker-compose.yml').dblclick();
    await expect(page.locator('.cm-content')).toContainText('image: nginx');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `editor-${size.width}.png`);
  });
}

test('ten thousand entries scroll and only the visible ones exist @timing', async ({ page }) => {
  await connected(page, 'Files');
  await page.getByRole('button', { name: 'Type a path' }).click();
  await page.keyboard.type('/many');
  await page.keyboard.press('Enter');
  await expect(row(page, 'file-0.txt')).toBeVisible();
  expect(await page.getByRole('option').count()).toBeLessThan(80);
  await page.getByRole('listbox').focus();
  await page.keyboard.press('End');
  await expect(row(page, 'file-9999.txt')).toBeVisible();
  // Frames while scrolling: at least most of them on time.
  const slow = await page.evaluate(async () => {
    const list = document.querySelector('[role=listbox]') as HTMLElement;
    let late = 0;
    let last = performance.now();
    for (let frame = 0; frame < 60; frame += 1) {
      list.scrollTop = frame * 900;
      await new Promise(requestAnimationFrame);
      const now = performance.now();
      if (now - last > 50) late += 1;
      last = now;
    }
    return late;
  });
  expect(slow).toBeLessThan(6);
});

test('create, rename, copy, move by dragging, delete and restore', async ({ page }) => {
  await site(page);
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'New folder' }).click();
  await page.getByLabel('Name', { exact: true }).fill('public');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toContainText('already exists');
  await page.getByLabel('Name', { exact: true }).fill('new one');
  await page.keyboard.press('Enter');
  await row(page, 'new one').click();
  await page.keyboard.press('F2');
  await page.getByLabel('New name').fill('$(renamed)');
  await page.keyboard.press('Enter');
  await expect(row(page, '$(renamed)')).toBeVisible();

  // Dragging a file onto the folder moves it.
  await row(page, 'a name with').hover();
  await page.mouse.down();
  await row(page, '$(renamed)').hover();
  await page.mouse.move(400, 300, { steps: 3 });
  await row(page, '$(renamed)').hover();
  await page.mouse.up();
  await expect(row(page, 'a name with')).toHaveCount(0);
  await row(page, '$(renamed)').dblclick();
  await expect(row(page, 'a name with')).toBeVisible();

  await row(page, 'a name with').click();
  await page.keyboard.press('ControlOrMeta+c');
  await page.keyboard.press('ControlOrMeta+v');
  await expect(row(page, '(2)')).toBeVisible();
  await row(page, '(2)').click();
  await page.keyboard.press('Delete');
  await expect(row(page, '(2)')).toHaveCount(0);
  await page.getByRole('button', { name: 'Open trash' }).click();
  await page.getByRole('button', { name: 'Restore' }).click();
  await page.getByRole('button', { name: 'Close', exact: true }).last().click();
  await expect(row(page, '(2)')).toBeVisible();
  await row(page, '(2)').click();
  await page.keyboard.press('Shift+Delete');
  await page.getByRole('button', { name: 'Delete for good' }).click();
  await expect(row(page, '(2)')).toHaveCount(0);
});

test('a folder that needs sudo', async ({ page }) => {
  await connected(page, 'Files');
  await page.getByRole('treeitem', { name: 'root' }).click();
  await page.getByRole('button', { name: 'Retry with sudo' }).click();
  await expect(page.getByText('This folder is empty.')).toBeVisible();
  await expect(page.getByText('Everything here runs with sudo.')).toBeVisible();
});

test('editing: masking, saving, and a change made by somebody else', async ({ page }, info) => {
  await site(page);
  await row(page, '.env').dblclick();
  const text = page.locator('.cm-content');
  await expect(text).toContainText('APP_NAME');
  await page.getByLabel('Mask values').check();
  await expect(page.locator('.masked').first()).toHaveText('Shop');
  await shot(page, info, 'masked.png');
  await text.click();
  await page.keyboard.press('ControlOrMeta+End');
  await page.keyboard.type('NEW=1');
  await expect(page.getByLabel('Not saved')).toBeVisible();
  // Another tab and back keeps the change.
  await page.getByRole('tab', { name: 'Overview' }).click();
  await page.getByRole('tab', { name: 'Files' }).click();
  await expect(text).toContainText('NEW=1');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('.env saved.')).toBeVisible();
  await expect(page.getByLabel('Not saved')).toHaveCount(0);

  await page.evaluate(() =>
    (window as unknown as { changeOnServer: (path: string, text: string) => void }).changeOnServer(
      '/home/deploy/site/.env',
      'THEIRS=1\n',
    ),
  );
  await text.click();
  await page.keyboard.type('X');
  await page.keyboard.press('ControlOrMeta+s');
  await expect(page.getByText('Somebody changed this file')).toBeVisible();
  await page.getByRole('button', { name: 'Compare' }).click();
  await expect(page.getByRole('dialog')).toContainText('THEIRS=1');
  // What is hidden in the editor is hidden here too.
  await expect(page.getByRole('dialog').locator('.masked').first()).toBeVisible();
  await shot(page, info, 'compare.png');
  await page.getByRole('dialog').getByRole('button', { name: 'Close' }).last().click();
  await page.getByRole('button', { name: 'Reload theirs' }).click();
  await expect(text).toHaveText(/THEIRS=1/);
  await page.getByRole('button', { name: 'Earlier versions' }).click();
  await page.getByRole('button', { name: 'Compare' }).click();
  await page.getByRole('button', { name: 'Put this version into the editor' }).click();
  await expect(page.getByLabel('Not saved')).toBeVisible();
  await page.getByRole('button', { name: 'Close .env' }).click();
  await page.getByRole('button', { name: 'Close without saving' }).click();
  await expect(row(page, '.env')).toBeVisible();
});

test('large and binary files, searching and properties', async ({ page }) => {
  await connected(page, 'Files');
  await row(page, 'huge.log').dblclick();
  await expect(page.getByText('it opens read-only')).toBeVisible();
  await page.getByRole('tab', { name: 'Folder' }).click();
  await row(page, 'backup').dblclick();
  await expect(page.getByText('is not a text file')).toBeVisible();
  await page.getByRole('tab', { name: 'Folder' }).click();
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await page.getByLabel('Search for').fill('image:');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: /docker-compose.yml:3/ }).click();
  await expect(page.locator('.cm-activeLine')).toContainText('image: nginx');
  await page.getByRole('tab', { name: 'Folder' }).click();
  await row(page, 'huge.log').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Properties' }).click();
  await expect(page.getByLabel('As a number')).toHaveValue('644');
  await page.getByLabel('Group: Write').check();
  await expect(page.getByLabel('As a number')).toHaveValue('664');
});

test('transfers are listed and can be cancelled', async ({ page }, info) => {
  await connected(page, 'Files');
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Fetch a web address' }).click();
  await page
    .getByRole('textbox', { name: 'Address', exact: true })
    .fill('https://example.com/a/file.zip?x=1');
  await page.getByRole('button', { name: 'Fetch', exact: true }).click();
  await expect(page.getByText('45.8 MB of 114 MB')).toBeVisible();
  await expect(page.getByText('/home/deploy/file.zip')).toBeVisible();
  await shot(page, info, 'transfers.png');
  await page.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByText('Cancelled')).toBeVisible();
});
