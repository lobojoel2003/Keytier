// Regenerates the README screenshots from the web build.
//   npm run build:web && npm run preview &   then   npm run screenshots
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';

const out = new URL('../../docs/images/', import.meta.url).pathname;
const base = process.env.KEYTIER_URL ?? 'http://localhost:4173/';
mkdirSync(out, { recursive: true });

const browser = await chromium.launch(process.env.PW_CHROMIUM_PATH ? { executablePath: process.env.PW_CHROMIUM_PATH } : {});
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
const shot = async (name) => {
  await page.waitForTimeout(450);
  await page.screenshot({ path: `${out}${name}.png` });
  console.log('wrote', name);
};
const nav = (name) => page.getByRole('navigation').getByRole('button', { name }).click();
const quiet = () => page.addStyleTag({ content: '.toasts{display:none!important}' });

await page.goto(base);
await shot('welcome');
await page.getByText('Explore the sample school').click();
await page.getByText('key–lock pairs clear').waitFor();
await quiet();

// Floor plan with a role selected, then with key tiers overlaid.
await page.locator('.role', { hasText: 'Grades K–2 team' }).click();
await shot('floor-plan-roles');
await page.keyboard.press('Escape');
await page.getByRole('main').getByRole('button', { name: 'Key tiers' }).click();
await shot('floor-plan-tiers');

await nav('Key tiers');
await page.getByLabel('Reveal bittings').check();
await shot('tiers');

await nav('Chart & checks');
await shot('checks');
await page.getByRole('button', { name: 'Pinning', exact: true }).click();
await shot('pinning');

await nav('Register');
await page.getByText('Elena Morales').click();
await shot('register');

await page.getByLabel('Reveal bittings').uncheck().catch(() => {});
await nav('Lost keys');
await page.locator('select').filter({ hasText: 'Choose a key copy' }).selectOption({ label: 'A-1 · Elena Morales' });
await page.getByRole('button', { name: 'Lost', exact: true }).click();
await page.getByRole('button', { name: 'Report lost' }).click();
await page.locator('.big.bad').waitFor();
await page.waitForTimeout(900);
await shot('lost-key');
await page.getByRole('button', { name: 'Apply this rekey' }).click();
await page.getByRole('button', { name: 'Apply rekey' }).click();
await page.getByText('Gap closed', { exact: true }).waitFor();
await shot('gap-closed');

await nav('Audit log');
await shot('audit');
await browser.close();
