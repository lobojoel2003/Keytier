import { expect, test, type Page } from '@playwright/test';

async function openSample(page: Page) {
  await page.goto('/');
  await page.getByText('Explore the sample school').click();
  await expect(page.getByText('key–lock pairs clear')).toBeVisible();
}

test('sample school passes every check', async ({ page }) => {
  await openSample(page);
  await page.getByRole('button', { name: 'Chart & checks' }).click();
  await expect(page.getByRole('heading', { name: 'Ready to cut' })).toBeVisible();
  await expect(page.locator('.kpi.good')).toContainText('0');
});

test('lost key lights up its doors and the smallest rekey closes the gap', async ({ page }) => {
  await openSample(page);
  await page.getByRole('button', { name: 'Lost keys' }).click();
  await page.locator('select').filter({ hasText: 'Choose a key copy' }).selectOption({ label: 'A-1 · Elena Morales' });
  await page.getByRole('button', { name: 'Lost', exact: true }).click();
  await page.getByRole('button', { name: 'Report lost' }).click();
  await expect(page.locator('.big.bad')).toHaveText('8');
  await expect(page.locator('.door.hot')).toHaveCount(8);
  await expect(page.getByText('smallest rekey', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Apply this rekey' }).click();
  await page.getByRole('button', { name: 'Apply rekey' }).click();
  await expect(page.getByText('Gap closed', { exact: true })).toBeVisible();
  await expect(page.locator('.door.hot')).toHaveCount(0);
  await page.getByRole('button', { name: 'Audit log' }).click();
  await expect(page.getByText(/Chain intact/)).toBeVisible();
});

test('draw a building, assign a role, propose and adopt tiers', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'New register' }).click();
  await page.getByPlaceholder('Site name').fill('Annex');
  await page.getByRole('button', { name: 'Create' }).click();

  const canvas = page.locator('.plan svg');
  const box = (await canvas.boundingBox())!;
  const at = (fx: number, fy: number) => ({ x: box.x + box.width * fx, y: box.y + box.height * fy });

  // Two rooms side by side.
  for (const [x0, x1] of [
    [0.3, 0.45],
    [0.5, 0.65],
  ]) {
    await page.keyboard.press('r');
    const a = at(x0, 0.35);
    const b = at(x1, 0.6);
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x, b.y, { steps: 6 });
    await page.mouse.up();
  }
  await expect(page.locator('.room')).toHaveCount(2);

  // A door on the bottom wall of each room.
  for (const fx of [0.375, 0.575]) {
    await page.keyboard.press('d');
    const p = at(fx, 0.6);
    await page.mouse.click(p.x, p.y);
  }
  await expect(page.locator('.door')).toHaveCount(2);

  // A role that needs only the first room.
  await page.getByRole('button', { name: 'Role', exact: true }).click();
  await page.locator('.role').first().dragTo(page.locator('.room').first());
  await expect(page.locator('.role').first()).toContainText('1 doors');

  await page.getByRole('navigation').getByRole('button', { name: 'Key tiers' }).click();
  await page.getByRole('button', { name: /Propose tiers/ }).last().click();
  await expect(page.getByText('Proposal — not adopted yet.')).toBeVisible();
  await page.getByRole('button', { name: 'Adopt' }).click();
  await page.getByRole('navigation').getByRole('button', { name: 'Chart & checks' }).click();
  await expect(page.locator('.kpi.good')).toContainText('no unintended access');
  await expect(page.locator('.issue.error')).toHaveCount(0);
  // A new site has no emergency role yet: Keytier says so.
  await expect(page.getByText('No emergency role holds the all-interior-doors key')).toBeVisible();
});

test('encrypted download opens again with the passphrase', async ({ page }) => {
  await openSample(page);
  const pass = 'a long test passphrase';
  await page.getByRole('button', { name: 'Download' }).click();
  await page.getByLabel('Passphrase', { exact: true }).fill(pass);
  await page.getByLabel('Repeat passphrase').fill(pass);
  const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Encrypt and download' }).click()]);
  const file = await download.path();
  expect(download.suggestedFilename()).toBe('cedar-hollow-elementary.keytier');

  await page.getByRole('button', { name: 'Close' }).click();
  const [chooser] = await Promise.all([page.waitForEvent('filechooser'), page.getByText('Open a register').click()]);
  await chooser.setFiles(file!);
  await page.getByLabel('Passphrase', { exact: true }).fill('wrong passphrase');
  await page.getByRole('button', { name: 'Unlock', exact: true }).click();
  await expect(page.getByText(/wrong passphrase/)).toBeVisible();

  const [again] = await Promise.all([page.waitForEvent('filechooser'), page.getByText('Open a register').click()]);
  await again.setFiles(file!);
  await page.getByLabel('Passphrase', { exact: true }).fill(pass);
  await page.getByRole('button', { name: 'Unlock', exact: true }).click();
  await expect(page.getByText('Register unlocked')).toBeVisible();
  await expect(page.locator('.proj')).toHaveText('Cedar Hollow Elementary');
});
