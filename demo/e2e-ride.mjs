// What demo/e2e.mjs checks of the mountain bike ride, in the dialog it has opened.
import { verdict } from './lib/ride.mjs';

const RIDE = '.ride [data-decoder]';
const text = (page, selector) => page.textContent(`#speed-demo ${selector}`);
const field = (page, name) => page.$$eval(RIDE, (ps, f) => ps.map((p) => p.querySelector(`[data-f="${f}"]`).textContent), name);
export const settled = (page) => page.waitForFunction(() => document.querySelector('[data-demo-status]').textContent.startsWith('Done.'), null, { timeout: 120000 })
  .catch(async (error) => {
    const at = await page.evaluate(() => [document.hidden, ...['headline', 'status', 'toggle'].map((n) => document.querySelector(`[data-demo-${n}]`).textContent)]);
    throw new Error(`the run did not finish; hidden, headline, status, button: ${JSON.stringify(at)}`, { cause: error });
  });
const playing = (page) => page.waitForFunction((s) => [...document.querySelectorAll(s)]
  .every((p) => Number(p.querySelector('[data-f="done"]').textContent) >= 3), RIDE, { timeout: 60000 }).then(() => true, () => false);

// Both canvases hold a picture, not one flat colour.
const painted = (page) => page.$$eval(RIDE, (ps) => ps.every((p) => {
  const shot = document.createElement('canvas');
  shot.width = 64;
  shot.height = 36;
  const g = shot.getContext('2d');
  g.drawImage(p.querySelector('canvas'), 0, 0, 64, 36);
  const px = g.getImageData(0, 0, 64, 36).data;
  const reds = new Set();
  for (let i = 0; i < px.length; i += 4) if (px[i + 3] === 255) reds.add(px[i]);
  return p.classList.contains('painted') && reds.size > 50;
}));

const layout = (page) => page.evaluate(() => {
  const d = document.getElementById('speed-demo');
  const box = (el) => el.getBoundingClientRect();
  const shown = [...d.children].flatMap((el) => (el.matches('.ride') ? [...el.querySelectorAll('.ride-headline, .demo-pane')] : [el])).filter((el) => !el.hidden);
  const hit = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
  const bad = [];
  if (d.scrollWidth > d.clientWidth) bad.push('the dialog scrolls sideways');
  shown.forEach((a, i) => shown.slice(i + 1).forEach((b) => { if (hit(box(a), box(b))) bad.push(`${a.className} over ${b.className}`); }));
  const opaque = getComputedStyle(d).backgroundColor.match(/[\d.]+/g);
  if (opaque.length === 4 && Number(opaque[3]) < 1) bad.push('the page shows through the dialog');
  return bad;
});

/** The ride from its own start to the result, pausing once on the way. */
export async function checkRide(page, tag, check) {
  check(await page.isChecked('input[data-kind="ride"]'), `${tag} the ride is the first choice`);
  check(await playing(page), `${tag} both decoders play by themselves`);
  check((await text(page, '[data-demo-headline]')).startsWith('Side by side'), `${tag} both are painting while side by side`);
  check(await painted(page), `${tag} both panes show the ride`);
  const toggle = page.locator('[data-demo-toggle]');
  await toggle.click();
  await page.waitForTimeout(1000); // longer than one picture takes on a slow runner
  const held = await field(page, 'done');
  await page.waitForTimeout(700);
  check((await toggle.textContent()) === 'Play' && String(await field(page, 'done')) === String(held), `${tag} Pause holds both panes at ${held.join(' and ')}`);
  await toggle.click();
  await page.waitForFunction(([s, n]) => Number(document.querySelector(s).querySelector('[data-f="done"]').textContent) > n, [RIDE, Number(held[0])], { timeout: 20000 });
  await settled(page);
  const alone = (await field(page, 'alone')).map(Number);
  const said = await text(page, '[data-demo-headline]');
  const numbers = said.match(/([\d.]+) against ([\d.]+) pictures per second/)?.slice(1).map(Number);
  check(alone.every((n) => n > 0) && String(numbers) === String(alone), `${tag} the sentence gives the panes' figures: "${said}"`);
  // Figures well apart leave only one true sentence; near the 3% line rounding could go either way.
  const names = await page.$$eval(RIDE, (ps) => ps.map((p) => p.dataset.decoder));
  const ratio = alone[0] / alone[1];
  const kind = (s) => (s.includes('equally') ? 'equal' : s.includes('slower') ? 'slower' : 'faster');
  const expected = kind(verdict({ name: names[0], fps: alone[0] }, { name: names[1], fps: alone[1] }));
  check(Math.abs(Math.abs(ratio - 1) - 0.03) < 0.005 || kind(said) === expected, `${tag} it names the faster one (${expected})`);
  const bad = await layout(page);
  check(bad.length === 0, `${tag} nothing overlaps or shows through ${bad.join('; ')}`);
}

/** With reduced motion the ride waits for Play; a failed download says so; closing ends the workers. */
export async function checkRideEdges(browser, origin, tag, check) {
  const calm = await browser.newPage({ reducedMotion: 'reduce' });
  await calm.goto(`${origin}/`, { waitUntil: 'load' });
  await calm.click('#speed-demo-open');
  await calm.waitForSelector('.ride [data-decoder="heic-rs"].painted');
  await calm.waitForSelector('.ride [data-decoder="libheif-js"].painted');
  await calm.waitForTimeout(600);
  check((await text(calm, '[data-demo-toggle]')) === 'Play' && String(await field(calm, 'done')) === '–,–', `${tag} reduced motion: paused on the first picture`);
  await calm.click('[data-demo-toggle]');
  check(await playing(calm), `${tag} reduced motion: Play starts it`);
  const before = calm.workers().length;
  await calm.keyboard.press('Escape');
  await calm.waitForTimeout(300);
  check(before >= 2 && calm.workers().length === before - 2, `${tag} closing ends both workers (${before} to ${calm.workers().length})`);
  await calm.close();

  const broken = await browser.newPage();
  let refuse = true;
  await broken.route('**/demo/ride.pack', (route) => (refuse ? route.fulfill({ status: 503 }) : route.continue()));
  await broken.goto(`${origin}/`, { waitUntil: 'load' });
  await broken.click('#speed-demo-open');
  await broken.waitForFunction(() => document.querySelector('[data-demo-status]').textContent.startsWith('The demo could not load'));
  refuse = false;
  await broken.click('[data-demo-again]');
  check(await playing(broken), `${tag} a failed download says so, and Run again recovers`);
  await broken.close();
}
