import { expect, type Page, test } from '@playwright/test';

import { connected, failOnPageErrors, overflowing, shot, SIZES } from './helpers';

failOnPageErrors();

declare global {
  interface Window {
    processRequests: { do: string; [field: string]: unknown }[];
    metricSamples: () => number;
    spikeOn: (server: string, change?: Record<string, unknown>) => void;
  }
}

const tile = (page: Page, name: string) => page.getByRole('region', { name, exact: true });
const programs = (page: Page) => page.getByRole('listbox', { name: 'Programs' });

for (const size of SIZES) {
  test(`live values and programs fit ${size.width}x${size.height}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await connected(page, 'Overview');
    await expect(tile(page, 'CPU')).toContainText('Load');
    await expect(page.getByRole('img', { name: /^Network\. In: now .*; Out: now/ })).toBeVisible();
    await page.getByRole('button', { name: /CPU at 99%/ }).click();
    await expect(page.getByRole('table')).toContainText('server.js');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `overview-${size.width}.png`);
    await page.getByRole('heading', { name: 'Spikes' }).scrollIntoViewIfNeeded();
    await shot(page, info, `overview-below-${size.width}.png`);
    await page.getByRole('tab', { name: 'Processes' }).click();
    await expect(programs(page).getByRole('option').first()).toContainText('server.js');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `programs-${size.width}.png`);
    await page.keyboard.press('Escape');
    await programs(page).getByRole('option').first().dblclick();
    await expect(page.getByRole('dialog')).toContainText('api.service');
    expect(await overflowing(page)).toEqual([]);
    await shot(page, info, `program-${size.width}.png`);
  });
}

test('the charts follow, say what is under the pointer, and rest when nobody looks', async ({
  page,
}) => {
  await connected(page, 'Overview');
  await expect(tile(page, 'CPU')).toBeVisible();
  const before = await page.evaluate(() => window.metricSamples());
  await expect.poll(() => page.evaluate(() => window.metricSamples())).toBeGreaterThan(before + 1);
  await tile(page, 'Network').locator('.u-over').hover();
  await expect(tile(page, 'Network').locator('.tip')).toContainText(/In .*\/s.*Out .*\/s/s);
  // The other charts show the same moment.
  await expect(tile(page, 'CPU').locator('.tip')).toContainText('%');

  await page.evaluate(() => Object.defineProperty(document, 'hidden', { get: () => true }));
  const hidden = await page.evaluate(() => window.metricSamples());
  await page.waitForTimeout(2600);
  expect(await page.evaluate(() => window.metricSamples())).toBeLessThanOrEqual(hidden + 1);
});

test('a spike is told once, listed, and leads to the overview', async ({ page }, info) => {
  await connected(page, 'Files');
  await page.evaluate(() => window.spikeOn('web'));
  await expect(page.getByText('Memory at 93% on web-eu.')).toHaveCount(1);
  await page.evaluate(() => window.spikeOn('web'));
  await expect(page.getByText('Memory at 93% on web-eu.')).toHaveCount(1);
  await page.getByRole('button', { name: 'All servers' }).click();
  const list = page.getByRole('region', { name: 'Needs attention' });
  await expect(list).toContainText('Memory at 93%');
  await expect(list).toContainText('backup.service');
  await expect(list).toContainText('3 security updates');
  expect(await overflowing(page)).toEqual([]);
  await shot(page, info, 'home.png');
  await list.getByRole('button', { name: /Memory at 93%/ }).click();
  await expect(page.getByRole('button', { name: /Memory at 93% Now/ })).toBeVisible();
  await page.evaluate(() => window.spikeOn('web', { seconds: 40 }));
  await expect(page.getByRole('button', { name: /Memory at 93%.*for 40 s/ })).toBeVisible();
  await page.getByRole('button', { name: 'Clear', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Clear' }).click();
  await expect(page.getByText('Nothing so far.')).toBeVisible();
});

test('programs are sorted, filtered and ended', async ({ page }) => {
  await connected(page, 'Processes');
  const first = programs(page).getByRole('option').first();
  await expect(first).toContainText('server.js');
  await page.getByRole('button', { name: 'Sort by PID' }).click();
  await expect(first).toContainText('5399');
  await page.getByRole('button', { name: 'Sort by PID' }).click();
  await expect(first).toContainText('/sbin/init');

  await page.getByLabel('Filter').fill('sshd');
  await first.click();
  await expect(page.getByRole('button', { name: 'Terminate' })).toBeDisabled();
  await page.getByLabel('Filter').fill('');
  await page.getByLabel('Show', { exact: true }).selectOption('zombies');
  await expect(programs(page).getByRole('option')).toHaveCount(1);
  await page.getByLabel('Show', { exact: true }).selectOption('all');

  // Another user's program needs sudo, and the question says so.
  await page.getByLabel('Filter').fill('nginx master');
  await first.click();
  await page.getByRole('button', { name: 'Terminate' }).click();
  const dialog = page.getByRole('dialog', { name: 'Terminate nginx (812) on web-eu?' });
  await expect(dialog).toContainText('uses sudo');
  await dialog.getByRole('button', { name: 'Terminate' }).click();
  await expect(page.getByText('No program matches.')).toBeVisible();
  expect(await page.evaluate(() => window.processRequests.at(-1))).toMatchObject({
    do: 'signal',
    pid: 812,
    start: 8120,
    signal: 'term',
    root: true,
  });

  await page.getByLabel('Filter').fill('server.js');
  await programs(page).focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  const detail = page.getByRole('dialog', { name: 'node (2204)' });
  await detail.getByLabel(/Priority/).fill('10');
  await detail.getByRole('button', { name: 'Change' }).click();
  await detail.getByLabel('Signal').selectOption('hup');
  await detail.getByRole('button', { name: 'Send' }).click();
  await page
    .getByRole('dialog', { name: /Send HUP/ })
    .getByRole('button', { name: 'Send' })
    .click();
  await expect(detail).toBeHidden();
  const sent = await page.evaluate(() => window.processRequests.slice(-2));
  expect(sent).toMatchObject([
    { do: 'renice', nice: 10, root: false },
    { do: 'signal', signal: 'hup' },
  ]);
});

test('what uses a port', async ({ page }, info) => {
  await connected(page, 'Processes');
  await page.getByRole('tab', { name: 'Open ports' }).click();
  const ports = page.getByRole('listbox', { name: 'Open ports' });
  await expect(ports).toContainText('belongs to another user');
  await page.getByRole('button', { name: 'Show all programs with sudo' }).click();
  await expect(ports).toContainText('nginx (812)');
  await shot(page, info, 'ports.png');
  await page.getByLabel('Filter').fill('3000');
  await ports.getByRole('option').click();
  await page.getByRole('button', { name: 'Terminate' }).click();
  await expect(
    page.getByRole('dialog', { name: 'Terminate node (2204) on web-eu?' }),
  ).toBeVisible();
});

test('alert rules are changed in the settings', async ({ page }, info) => {
  await connected(page, 'Overview');
  await page.getByRole('button', { name: 'Settings' }).click();
  const swap = page.getByRole('group', { name: 'Alert for Swap' });
  await swap.getByLabel('Swap').check();
  await swap.getByLabel('Warning %').fill('70');
  await swap.getByLabel('Warning %').press('Tab');
  await expect(swap.getByLabel('Well below %')).toHaveValue('65');
  await swap.scrollIntoViewIfNeeded();
  await shot(page, info, 'alerts.png');
  await page.getByRole('button', { name: 'All servers' }).click();
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(swap.getByLabel('Warning %')).toHaveValue('70');
});
