import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    gitRequests: () => { do: string; account: string | null; [field: string]: unknown }[];
    gitFailsWith: (code: string, message: string) => void;
    gitState: (change: object) => void;
    gitUntrusted: () => void;
  }
}

const bar = (page: Page) => page.getByRole('group', { name: 'Git repository site' });
const row = (page: Page, name: string) => page.getByRole('option').filter({ hasText: name });
const popup = (page: Page) => page.getByRole('dialog', { name: /which account/ });
const requests = (page: Page) => page.evaluate(() => window.gitRequests());
const more = async (page: Page, item: string) => {
  await page.getByRole('button', { name: 'More git actions' }).click();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
};

async function site(page: Page) {
  await connected(page, 'Files');
  await row(page, 'site').dblclick();
  await expect(bar(page)).toBeVisible();
}

for (const size of SIZES) {
  test(`git fits ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await site(page);
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `git-bar-${size.width}.png`);
    await bar(page).getByRole('button', { name: 'Pull', exact: true }).click();
    await expect(popup(page)).toContainText('git@github.com:example/site.git');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `git-popup-${size.width}.png`);
    await page.keyboard.press('Escape');
    await bar(page).getByRole('button', { name: '2 changed' }).click();
    await expect(page.getByRole('region', { name: 'Changes' })).toContainText('nginx:1.29');
    for (const view of ['Changes', 'History', 'Branches', 'Tags', 'Compare', 'Reflog']) {
      await page
        .getByRole('tablist', { name: 'Views of site' })
        .getByRole('tab', { name: view })
        .click();
      await expect(page.locator('dialog .skeleton')).toHaveCount(0);
      expect(await overflowing(page), view).toEqual([]);
      await shot(page, info, `git-${view.toLowerCase()}-${size.width}.png`);
    }
  });
}

test('two keys pull with the account that was used last', async ({ page }) => {
  await site(page);
  await page.keyboard.press('ControlOrMeta+Shift+P');
  // The account of another host is offered last, greyed, with the reason.
  await expect(popup(page).getByRole('option').last()).toContainText(
    'For gitlab.example.com, not for github.com',
  );
  await expect(popup(page).getByRole('option', { name: 'Work' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await page.keyboard.press('2');
  await page.keyboard.press('Enter');
  await expect(page.getByText('site is now at')).toBeVisible();
  await expect(bar(page)).toContainText('Fix the total of the cart');
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await expect(popup(page).getByRole('option', { name: 'Private' })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByText('site is up to date.')).toBeVisible();
  const accounts = (await requests(page)).map(({ do: action, account }) => [action, account]);
  expect(accounts).toEqual([
    ['pull', 'g2'],
    ['pull', null],
  ]);
});

test('Esc cancels the popup and nothing runs', async ({ page }) => {
  await site(page);
  await bar(page).getByRole('button', { name: 'Fetch' }).click();
  await page.keyboard.press('Escape');
  await expect(popup(page)).toBeHidden();
  expect(await requests(page)).toEqual([]);
});

test('failures offer what helps', async ({ page }) => {
  await site(page);
  const fail = async (code: string, message: string) => {
    await page.evaluate(([c, m]) => window.gitFailsWith(c ?? '', m ?? ''), [code, message]);
    await page.keyboard.press('ControlOrMeta+Shift+P');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('dialog', { name: 'Pull failed' })).toContainText(message);
  };
  await fail('git_auth', 'The git host refused this account.');
  await page.getByRole('button', { name: 'Choose another account' }).click();
  await expect(popup(page)).toBeVisible();
  await page.keyboard.press('Escape');

  await fail('git_diverged', 'Both have commits.');
  await page.getByRole('button', { name: 'Rebase' }).click();
  await expect(popup(page)).toContainText('Pull with rebase');
  await page.keyboard.press('Escape');

  await fail('git_local_changes', 'Files were changed on the server.');
  await page.getByRole('button', { name: 'Pull and keep the changes' }).click();
  await page.keyboard.press('Enter');
  await expect(page.getByText('site is now at')).toBeVisible();
  expect((await requests(page)).at(-1)).toMatchObject({ do: 'pull', stash: true });

  await page.evaluate(() =>
    window.gitState({
      unfinished: 'rebase',
      files: [{ path: 'a.txt', from: null, state: 'UU', conflict: true }],
    }),
  );
  await fail('git_conflict', 'The same lines were changed on both sides.');
  await expect(page.getByRole('dialog')).toContainText('a.txt');
  await page.getByRole('button', { name: 'Abort the rebase' }).click();
  await expect(bar(page)).not.toContainText('not finished');
});

test('a folder of another user has to be trusted first', async ({ page }) => {
  await connected(page, 'Files');
  await page.evaluate(() => window.gitUntrusted());
  await row(page, 'site').dblclick();
  await expect(page.getByText('belongs to another user')).toBeVisible();
  await page.getByRole('button', { name: 'Trust this folder' }).click();
  await expect(bar(page)).toBeVisible();
});

test('switch to a branch that is only on the remote, create one', async ({ page }) => {
  await site(page);
  await bar(page).getByRole('button', { name: 'Switch branch' }).last().click();
  await page.getByLabel('Search branches').fill('login');
  await page.keyboard.press('Enter');
  await expect(bar(page)).toContainText('feature/login');
  await bar(page).getByRole('button', { name: 'Switch branch' }).last().click();
  await page.getByRole('button', { name: 'New branch' }).click();
  await page.getByLabel('Name', { exact: true }).fill('not valid');
  await page.keyboard.press('Enter');
  await expect(page.getByText('This is not a valid name.')).toBeVisible();
  await page.getByLabel('Name', { exact: true }).fill('hotfix');
  await page.keyboard.press('Enter');
  await expect(bar(page)).toContainText('hotfix');
});

test('changes: stash and bring back, discard one, commit the rest', async ({ page }) => {
  await site(page);
  await more(page, 'Changes');
  await page.getByRole('button', { name: 'Stash all' }).click();
  await expect(page.getByText('No local changes.')).toBeVisible();
  await page.getByRole('tab', { name: 'Stashes' }).click();
  await page.getByRole('button', { name: 'Bring back' }).click();
  await page.getByRole('tab', { name: 'Changes' }).click();
  await page.getByLabel('Choose notes.txt').check();
  await page.getByRole('button', { name: 'Discard 1' }).click();
  await expect(page.getByRole('dialog', { name: /Discard/ })).toContainText('notes.txt');
  await page.getByRole('button', { name: 'Discard', exact: true }).click();
  await expect(page.getByLabel('Choose notes.txt')).toBeHidden();
  await page.getByLabel('Commit message').fill('Pin the image');
  await page.keyboard.press('Enter');
  await expect(page.getByText('No local changes.')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(bar(page)).toContainText('1 to push');
});

test('history loads more, and a tag can be checked out', async ({ page }) => {
  await site(page);
  await more(page, 'History');
  await expect(page.getByRole('region', { name: 'Changes' })).toContainText('Message of');
  await page.getByRole('button', { name: 'Load more' }).click();
  await expect(page.getByText('Change number 44')).toBeVisible();
  await page.getByRole('tab', { name: 'Tags' }).click();
  await page.getByRole('button', { name: 'Check out' }).first().click();
  await page.getByRole('dialog').last().getByRole('button', { name: 'Check out' }).click();
  await page.keyboard.press('Escape');
  await expect(bar(page)).toContainText('at v2.3.0');
});

test('undoing a pull needs the name of the branch', async ({ page }) => {
  await site(page);
  await page.keyboard.press('ControlOrMeta+Shift+P');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Undo' }).click();
  const reset = page.getByRole('button', { name: 'Reset', exact: true });
  await expect(reset).toBeDisabled();
  await page.getByLabel('Confirmation text').fill('main');
  await reset.click();
  await expect(bar(page)).toContainText('2 to pull');
});

test('clone, watch the output, cancel', async ({ page }, info) => {
  await connected(page, 'Files');
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Clone a repository here' }).click();
  await page.getByLabel('Address of the repository').fill('https://github.com/example/shop.git');
  await expect(page.getByLabel('Name of the new folder')).toHaveValue('shop');
  await page.getByRole('button', { name: 'Choose an account' }).click();
  await expect(popup(page)).toContainText('shop on web-eu');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('group', { name: 'Output of Clone shop' })).toBeVisible();
  await expect(page.getByRole('list', { name: 'Commands' })).toContainText('Done');
  await expect(row(page, 'README.md')).toBeVisible();
  await shot(page, info, 'output.png');
  expect((await requests(page))[0]).toMatchObject({ do: 'clone', name: 'shop', account: 'g1' });
});

test('history and authors of one file', async ({ page }) => {
  await site(page);
  await row(page, 'docker-compose.yml').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Who changed each line' }).click();
  await expect(page.getByRole('region', { name: 'Lines' })).toContainText('Bo Example');
});

test('add, check and delete a git account', async ({ page }, info) => {
  await page.goto('/?servers=none');
  await expect(page.getByRole('button', { name: 'Add server' }).first()).toBeVisible();
  await page.keyboard.press('ControlOrMeta+k');
  await page.keyboard.type('git accounts');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Add account' }).click();
  await page.getByLabel('Name', { exact: true }).fill('Work');
  await page.getByLabel('User name').fill('octo');
  await page.getByLabel('Token', { exact: true }).fill('expired');
  await shot(page, info, 'account-form.png');
  await page.getByRole('button', { name: 'Save account' }).click();
  await expect(page.getByRole('alert')).toContainText('does not accept this token');
  await page.getByLabel('Token', { exact: true }).fill('fresh');
  await page.getByRole('button', { name: 'Save account' }).click();
  await expect(page.getByText('Checked: octo')).toBeVisible();
  await page.getByRole('button', { name: 'Edit' }).click();
  await expect(page.getByLabel('Token', { exact: true })).toHaveValue('');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Delete' }).click();
  await page.getByRole('button', { name: 'Delete account' }).click();
  await expect(page.getByText('No git accounts yet.')).toBeVisible();
});
