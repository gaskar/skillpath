// Drives one segment of the skillpath demo in Chromium at 1440x900 and records it.
//
//   node scripts/demo/record.mjs <main|timeout> <base-url> <video-dir>
//
// Normally run by scripts/demo/record.sh, which starts the matching server (fresh database,
// port 3100) and sets PLAYWRIGHT_MODULE to the global playwright install. To run it directly,
// set it yourself: PLAYWRIGHT_MODULE="$(npm root -g)/playwright" node scripts/demo/record.mjs ... Tooling only; the
// app itself has no JavaScript build. Scene times match docs/demo-script.md: each scene starts
// at its offset from the start of the video and the segment ends at its end time.
//
// Live agent turns take a variable time. The script waits for each reply to finish, then
// writes an ffmpeg filter (filter.txt) that speeds up only that wait so it fills its fixed slot
// in the final video. So the scene times hold whatever the reply latency was.
//
// The page gets two overlays, attached to <html> outside <body> so hydration is untouched:
// a caption at the bottom left and a dot that shows where the script clicks.

import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';

if (!process.env.PLAYWRIGHT_MODULE) {
  console.error('PLAYWRIGHT_MODULE is not set; use PLAYWRIGHT_MODULE="$(npm root -g)/playwright"');
  process.exit(2);
}
const require = createRequire(process.env.PLAYWRIGHT_MODULE + '/');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);

const [segment, base, videoDir] = process.argv.slice(2);
if (!segment || !base || !videoDir) {
  console.error('usage: record.mjs <main|timeout> <base-url> <video-dir>');
  process.exit(2);
}

const W = 1440;
const H = 900;

const overlay = () => {
  const draw = () => {
    if (!document.documentElement || document.getElementById('demo-caption')) return;
    const cap = document.createElement('div');
    cap.id = 'demo-caption';
    cap.style.cssText =
      'position:fixed;left:16px;bottom:16px;z-index:2147483647;max-width:560px;' +
      'padding:8px 12px;border-radius:8px;background:rgba(9,9,11,.86);color:#fafafa;' +
      'font:500 15px/1.35 ui-sans-serif,system-ui,-apple-system,sans-serif;' +
      'box-shadow:0 4px 16px rgba(0,0,0,.25);pointer-events:none;';
    cap.textContent = sessionStorage.getItem('demoCaption') || '';
    cap.hidden = !cap.textContent;
    const dot = document.createElement('div');
    dot.id = 'demo-cursor';
    dot.style.cssText =
      'position:fixed;z-index:2147483647;width:22px;height:22px;margin:-11px 0 0 -11px;' +
      'border-radius:50%;background:rgba(239,68,68,.35);border:2px solid rgba(239,68,68,.9);' +
      'left:-40px;top:-40px;pointer-events:none;transition:left .45s ease,top .45s ease,opacity .3s;';
    document.documentElement.append(cap, dot);
  };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', draw);
  } else {
    draw();
  }
  window.addEventListener('load', draw);
};

const browser = await chromium.launch();
const context = await browser.newContext({
  viewport: { width: W, height: H },
  deviceScaleFactor: 1,
  recordVideo: { dir: videoDir, size: { width: W, height: H } },
});
await context.addInitScript(overlay);
const page = await context.newPage();
const videoStart = Date.now();

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// t0: real time of the segment's 0 s mark. saved: real ms removed so far by sped-up waits.
let t0 = 0;
let saved = 0;
const waits = []; // { from, to, slot } in real seconds from t0
const at = async (sec) => {
  const wait = t0 + saved + sec * 1000 - Date.now();
  if (wait > 0) await sleep(wait);
  else if (wait < -300) console.warn(`  late by ${(-wait / 1000).toFixed(1)} s at ${sec} s`);
};

// Runs fn (a wait for a live reply) and gives it `slot` seconds of final video: a slower
// reply is sped up in post; a faster one is padded by holding on the result (pad) or left as
// it is (no pad, for page loads).
async function liveWait(slot, fn, pad = true) {
  const from = Date.now();
  await fn();
  const spent = Date.now() - from;
  if (pad && spent < slot * 1000) await sleep(slot * 1000 - spent);
  const to = Date.now();
  if (to - from <= slot * 1000) return;
  waits.push({ from: (from - t0) / 1000, to: (to - t0) / 1000, slot });
  saved += to - from - slot * 1000;
}

async function caption(text) {
  await page.evaluate((t) => {
    sessionStorage.setItem('demoCaption', t);
    const el = document.getElementById('demo-caption');
    if (el) {
      el.textContent = t;
      el.hidden = !t;
    }
  }, text);
}

async function pointAt(locator) {
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  if (!box) return;
  const x = Math.round(box.x + Math.min(box.width / 2, 60));
  const y = Math.round(box.y + box.height / 2);
  await page.evaluate(([x, y]) => {
    const el = document.getElementById('demo-cursor');
    if (el) {
      el.style.opacity = '1';
      el.style.left = `${x}px`;
      el.style.top = `${y}px`;
    }
  }, [x, y]);
  await sleep(450);
}

async function click(locator) {
  await pointAt(locator);
  await locator.click();
  await page.waitForLoadState('networkidle').catch(() => {});
  await sleep(400);
  await page
    .evaluate(() => {
      const el = document.getElementById('demo-cursor');
      if (el) el.style.opacity = '0';
    })
    .catch(() => {});
}

// Loads a page. With the live agent a page can wait on a model call (the step note), so once
// the scene clock runs a load longer than 1 s is sped up to 1 s in post.
async function go(path) {
  const load = () => page.goto(base + path, { waitUntil: 'networkidle' });
  if (t0) await liveWait(1, load, false);
  else await load();
}

async function scrollTo(locator) {
  await locator.evaluate((el) => el.scrollIntoView({ behavior: 'smooth', block: 'center' }));
  await sleep(700);
}

async function scrollTop() {
  await page.evaluate(() => window.scrollTo({ top: 0, behavior: 'smooth' }));
  await sleep(500);
}

// The docked Tutor column (shown at 1440 px wide).
const tutor = () => page.locator('aside').filter({ has: page.locator('#tutor-text-docked') });

async function sendToTutor(text) {
  const box = page.locator('#tutor-text-docked');
  await pointAt(box);
  await box.click();
  await box.fill('');
  await box.pressSequentially(text, { delay: 28 });
  await sleep(200);
  await click(tutor().getByRole('button', { name: 'Send' }));
}

const threadItems = () => tutor().locator('ol[aria-label="Tutor thread"] > li');

// Sends a message and waits (up to 60 s) until the reply is stored: the in-flight reply is
// gone and the thread holds the message and its answer.
async function askTutor(text, slot) {
  const before = await threadItems().count();
  await sendToTutor(text);
  await liveWait(slot, async () => {
    const deadline = Date.now() + 120000;
    while (Date.now() < deadline) {
      const live = await tutor().locator('[data-slot="tutor-live"]').count();
      if (!live && (await threadItems().count()) >= before + 2) return;
      await sleep(250);
    }
    throw new Error(`no finished reply to "${text}" after 120 s`);
  });
}

// Opens a step from the path map. A client-side click on a map link changes the URL but not
// the step card (only a full load does), so point at the link and then load its address.
async function openStep(name) {
  const link = page.getByRole('link', { name }).first();
  const href = await link.getAttribute('href');
  await pointAt(link);
  await go(href);
  const n = href.match(/step=(\d+)/)[1];
  await page.locator(`#step-${n}`).waitFor();
  return n;
}

// ---------------------------------------------------------------------------------------
// Segments. Times are seconds from the start of the final video (see docs/demo-script.md).
// The whole video is 88 s: main 0-74, timeout 74-88.

const SEGMENTS = {
  main: { start: 0, end: 74 },
  timeout: { start: 74, end: 88 },
};

async function main() {
  // Scene 1 (0:00-0:06): Skill profile.
  await go('/profile');
  t0 = Date.now();
  await caption('1 / Skill profile: Sam, TypeScript dev. Goal: Stack Rust.');
  await sleep(2200);
  await scrollTo(page.getByRole('heading', { name: 'Skills' }).first());

  // Scene 2 (0:06-0:17): Gap analysis, remove one gap and add one.
  await at(6);
  await go('/gaps');
  await caption('2 / Gaps from the skill graph. Remove: Macros.');
  await sleep(1000);
  const macros = page.locator('tr', { hasText: 'concept:macros' });
  await scrollTo(macros);
  await click(macros.getByRole('button', { name: /Remove/ }));
  await at(11.5);
  const select = page.getByLabel('Gap to add');
  await scrollTo(select);
  await caption('2 / Add: Docker. Each edit makes a new path version.');
  await pointAt(select);
  await select.selectOption({ label: 'Docker' });
  await sleep(400);
  await click(page.getByRole('button', { name: 'Add gap' }));
  await scrollTo(page.locator('tr', { hasText: 'Docker' }).first());

  // Scene 3 (0:17-0:25): Learning path.
  await at(17);
  await go('/path');
  await caption('3 / Learning path: prerequisites first, known steps skipped.');
  await sleep(2300);
  const union = await openStep(/Union types versus enums/);
  await caption('3 / Each step: TypeScript vs Rust, its kind, a check.');
  await sleep(1000);
  await page.mouse.wheel(0, 380);

  // Scene 4 (0:25-0:43): Progress check, next step, then a path change with the diff.
  await at(25);
  const check = `/path/steps/${union}/check`;
  await pointAt(page.locator(`a[href="${check}"]`));
  await go(check);
  await caption('4 / Progress check: answer, graded. Step done.');
  await click(page.getByLabel('Compile error: non-exhaustive patterns'));
  await click(page.getByRole('button', { name: 'Check answer' }));
  await at(31);
  await go('/');
  await caption('4 / Home shows progress and the next step.');
  await at(34);
  await go('/gaps');
  await caption('4 / Change the path: remove Lifetimes (v4).');
  const lifetimes = page.locator('tr', { hasText: 'concept:lifetimes' });
  await scrollTo(lifetimes);
  await click(lifetimes.getByRole('button', { name: /Remove/ }));
  await at(38);
  await go('/path/versions?from=3&to=4');
  await caption('4 / Version diff: kept, dropped. The done step carries over.');

  // Scene 5 (0:43-1:14): the Tutor with the live agent: an off-topic request declined, tool
  // rows and an agent answer, then a proposal from a plain request, accepted.
  await at(43);
  await go('/path');
  await openStep(/Ownership and moves/);
  await caption('5 / Scoped agent: off-topic requests are declined.');
  await askTutor('What is the weather now?', 2);
  await at(49.5);
  await caption('5 / In scope: the Tutor asks Claude, which calls read-only tools.');
  await askTutor('How is ownership different from JS references?', 6);
  await caption('5 / The answer is labelled source: agent.');
  await at(61);
  await caption('5 / Ask for a change: it comes back as a proposal.');
  await askTutor('Put Macros back on my path.', 4);
  const accept = tutor().getByRole('button', { name: 'Accept' }).last();
  if (!(await accept.count())) {
    console.warn('  the agent made no proposal; falling back to /add-gap concept:macros');
    await askTutor('/add-gap concept:macros', 1);
  }
  await at(70);
  await caption('5 / Nothing changes until Accept: path v5.');
  await click(accept);
  await at(SEGMENTS.main.end);
}

async function timeout() {
  // Scene 6 (1:14-1:28): the agent's failure path on the same step.
  const { start, end } = SEGMENTS.timeout;
  await go('/path?step=5');
  t0 = Date.now() - start * 1000;
  await caption('6 / LLM failure (AGENT_FAULT=timeout): graph answer, chip Agent offline.');
  const notice = page.getByText('did not answer in 20 s');
  await scrollTo(notice.first());
  await at(start + 5);
  await caption('6 / The chat degrades too: graph answer, notice, Retry.');
  await sendToTutor('Why does my match not compile?');
  await at(end);
}

if (segment === 'main') await main();
else if (segment === 'timeout') await timeout();
else throw new Error(`unknown segment ${segment}`);

const segmentEnd = Date.now();
await context.close();
await browser.close();

// For record.sh: seconds of lead-in before the first scene (to trim), and filter.txt, the
// ffmpeg filter that cuts the segment to its slot and speeds up each live wait to its slot.
// The timeout segment shifts t0 back by its start time, so add it back.
// realEnd is where the recording really is, so a late scene makes the video longer (and
// record.sh refuses a video over 90 s) instead of being cut off.
const { start, end } = SEGMENTS[segment];
const lead = (t0 - videoStart) / 1000 + start;
const realEnd = (segmentEnd - t0) / 1000 - start;
const pieces = [];
let pos = 0;
for (const w of waits) {
  pieces.push({ from: pos, to: w.from, speed: 1 });
  pieces.push({ from: w.from, to: w.to, speed: (w.to - w.from) / w.slot });
  pos = w.to;
}
pieces.push({ from: pos, to: realEnd, speed: 1 });
const parts = pieces
  .filter((p) => p.to - p.from > 0.001)
  .map(
    (p, i) =>
      `[0:v]trim=start=${p.from.toFixed(3)}:end=${p.to.toFixed(3)},` +
      `setpts=(PTS-STARTPTS)/${p.speed.toFixed(4)}[p${i}]`,
  );
const filter =
  parts.join(';\n') +
  ';\n' +
  parts.map((_, i) => `[p${i}]`).join('') +
  `concat=n=${parts.length}:v=1:a=0,scale=${W}:${H}:flags=lanczos,fps=30,format=yuv420p[out]`;
writeFileSync(join(videoDir, 'lead.txt'), lead.toFixed(3));
writeFileSync(join(videoDir, 'filter.txt'), filter);
for (const w of waits) {
  console.log(`  live wait ${(w.to - w.from).toFixed(1)} s shown in ${w.slot} s`);
}
const length = realEnd - saved / 1000;
if (length > end - start + 0.3) console.warn(`  segment runs ${length.toFixed(1)} s, planned ${end - start} s`);
console.log(`segment ${segment}: done, lead ${lead.toFixed(3)} s, length ${length.toFixed(1)} s`);
