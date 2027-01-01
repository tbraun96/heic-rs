// End-to-end check of the built site's live hero and speed demo in a browser, served with the
// site's own headers (CSP, Trusted Types). Run after GeoHarness has built the site into site-dist: node demo/e2e.mjs
// Usage: node demo/e2e.mjs bundled|chrome|webkit|firefox   (Playwright's own Chromium, WebKit or
// Firefox, or the installed Google Chrome: GitHub's ubuntu-latest is newer than Playwright 1.59
// ships browsers for, and carries Chrome; the other engines are run by hand).
// Fails on: any demo download before the click, the hero loading before the load event, a CSP
// violation or console error, a dialog that is not labelled, does not trap focus or close on Esc,
// a run that does not finish, a blank pane, or any axe violation with the dialog open; and on what
// e2e-ride.mjs says of the mountain bike ride.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium, firefox, webkit } from 'playwright';
import { checkRide, checkRideEdges, settled } from './e2e-ride.mjs';
import { serve } from './lib/serve.mjs';

const dist = join(import.meta.dirname, '../site-dist');
const axe = readFileSync(join(import.meta.dirname, 'node_modules/axe-core/axe.min.js'), 'utf8');
const failures = [];
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) failures.push(what); };
const DEMO_ONLY = /\/demo\/(modal\.mjs|(ride|photo)-session\.mjs|ride\.pack|lib\/(runner|ride|pack|transport)|worker-libheif\.mjs|libheif)/;

const BROWSERS = { bundled: [chromium, {}], chrome: [chromium, { channel: 'chrome' }], webkit: [webkit, {}], firefox: [firefox, {}] };
const chosen = BROWSERS[process.argv[2]];
if (chosen === undefined) throw new Error('usage: node demo/e2e.mjs bundled|chrome|webkit|firefox');
const server = await serve(dist);
const browser = await chosen[0].launch(chosen[1]);
try {
  for (const [scheme, width] of [['dark', 1440], ['light', 390]]) {
    const page = await browser.newPage({ viewport: { width, height: 900 }, colorScheme: scheme });
    const problems = [];
    page.on('console', (m) => { if (m.type() === 'error') problems.push(m.text()); });
    page.on('pageerror', (e) => problems.push(String(e)));
    const requests = [];
    page.on('request', (r) => requests.push({ url: r.url() }));
    await page.addInitScript(() => document.addEventListener('securitypolicyviolation',
      (e) => console.error(`CSP violation: ${e.violatedDirective} ${e.blockedURI}`)));
    await page.goto(`${server.origin}/`, { waitUntil: 'load' });
    const tag = `${scheme} ${width}px:`;
    const decoded = await page.waitForFunction(() => /^Decoded in your browser by heic-rs in [\d.]+ ms$/
      .test(document.querySelector('[data-hero-caption]').textContent), null, { timeout: 30000 }).then(() => true, () => false);
    check(decoded, `${tag} hero caption says the decode time: "${await page.textContent('[data-hero-caption]')}"`);
    const early = await page.evaluate(() => {
      const loadStart = performance.getEntriesByType('navigation')[0].loadEventStart;
      // The page's own entries (the worker's wasm is the worker's): hero.mjs and what it imports.
      const hero = performance.getEntriesByType('resource').filter((e) => /\/demo\/(hero|lib\/spawn)\.mjs$/.test(e.name));
      return hero.length < 2 ? ['the hero code never loaded'] : hero.filter((e) => e.startTime < loadStart).map((e) => e.name);
    });
    check(early.length === 0, `${tag} the hero's code loads only after the load event ${early.join(' ')}`);
    check(!requests.some((r) => DEMO_ONLY.test(r.url)), `${tag} nothing of the demo downloaded before the click`);

    const opener = page.locator('#speed-demo-open');
    await opener.click();
    const dialog = page.locator('#speed-demo');
    await page.waitForFunction(() => document.getElementById('speed-demo').open, null, { timeout: 10000 }).catch(() => {});
    check(await dialog.evaluate((d) => d.open && d.getAttribute('role') === 'dialog'
      && document.getElementById(d.getAttribute('aria-labelledby'))?.textContent === 'Live speed demo'), `${tag} dialog open, role=dialog, labelled`);
    let inside = true;
    for (let i = 0; i < 12; i++) {
      await page.keyboard.press(i % 2 ? 'Shift+Tab' : 'Tab');
      await page.keyboard.press('Tab');
      inside &&= await page.evaluate(() => document.getElementById('speed-demo').contains(document.activeElement));
    }
    check(inside, `${tag} focus stays inside the dialog`);
    await checkRide(page, tag, check);
    await page.locator('input[data-kind="photo"]').first().check();
    check(await page.evaluate(() => document.querySelector('.ride').hidden && !document.querySelector('.photo').hidden), `${tag} the photo comparison is the second choice`);
    await settled(page);
    const panes = await page.$$eval('.photo [data-decoder]', (ps) => ps.map((p) => {
      const c = p.querySelector('canvas');
      const px = c.getContext('2d').getImageData(c.width >> 1, c.height >> 1, 1, 1).data;
      return { painted: p.classList.contains('painted') && c.width > 4 && px[3] === 255,
        numbers: ['start', 'first', 'median'].every((f) => /^[\d.]+ ms$/.test(p.querySelector(`[data-f="${f}"]`).textContent)) };
    }));
    check(panes.length === 2 && panes.every((p) => p.painted), `${tag} both panes painted`);
    check(panes.every((p) => p.numbers), `${tag} both panes show download + start-up, first decode and median`);
    const violations = await axeWithDialogOpen(scheme, width);
    check(violations.length === 0, `${tag} axe with the dialog open: ${violations.length} violations ${violations.join('; ')}`);
    await page.keyboard.press('Escape');
    check(await page.evaluate(() => !document.getElementById('speed-demo').open
      && document.activeElement === document.getElementById('speed-demo-open')), `${tag} Esc closes, focus returns to the button`);
    check(problems.length === 0, `${tag} no console errors or CSP violations ${problems.join('; ')}`);
    await page.close();
  }
  await checkRideEdges(browser, server.origin, 'ride:', check);
} finally {
  await browser.close();
  server.close();
}
// axe evaluates code the site's CSP rightly refuses: it runs in its own context
// with CSP bypassed, on a finished run, so the checks above still see the real policy.
async function axeWithDialogOpen(scheme, width) {
  const context = await browser.newContext({ viewport: { width, height: 900 }, colorScheme: scheme, bypassCSP: true });
  const page = await context.newPage();
  await page.goto(`${server.origin}/`, { waitUntil: 'load' });
  await page.locator('#speed-demo-open').click();
  await settled(page);
  await page.evaluate(`${axe};0`);
  const result = await page.evaluate(() => axe.run(document, { resultTypes: ['violations'] }));
  await context.close();
  return result.violations.map((v) => `${v.id} ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`);
}

if (failures.length > 0) {
  console.error(`${failures.length} check(s) failed`);
  process.exit(1);
}
