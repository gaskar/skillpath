// Drives one segment of the skillpath demo in Chromium at 1440x900 and records it.
//
//   node scripts/demo/record.mjs <offline|timeout|badjson> <base-url> <video-dir>
//
// Normally run by scripts/demo/record.sh, which starts the matching server (fresh database,
// port 3100) and sets PLAYWRIGHT_MODULE to the global playwright install. To run it directly,
// set it yourself: PLAYWRIGHT_MODULE="$(npm root -g)/playwright" node scripts/demo/record.mjs ... Tooling only; the
// app itself has no JavaScript build. Scene times match docs/demo-script.md: each scene starts
// at its offset from the start of the video and the segment ends at its end time.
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
  console.error('usage: record.mjs <offline|timeout|badjson> <base-url> <video-dir>');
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
let t0 = 0;
const at = async (sec) => {
  const wait = t0 + sec * 1000 - Date.now();
  if (wait > 0) await sleep(wait);
  else if (wait < -300) console.warn(`  late by ${(-wait / 1000).toFixed(1)} s at ${sec} s`);
};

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
  await sleep(550);
}

async function click(locator) {
  await pointAt(locator);
  await locator.click();
  await page.waitForLoadState('networkidle').catch(() => {});
  await sleep(600);
  await page
    .evaluate(() => {
      const el = document.getElementById('demo-cursor');
      if (el) el.style.opacity = '0';
    })
    .catch(() => {});
}

async function go(path) {
  await page.goto(base + path, { waitUntil: 'networkidle' });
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
  await box.pressSequentially(text, { delay: 45 });
  await sleep(300);
  await click(tutor().getByRole('button', { name: 'Send' }));
}

// ---------------------------------------------------------------------------------------
// Segments. Times are seconds from the start of the final video (see docs/demo-script.md).

async function offline() {
  // Beat 1 (0:00-0:25): Skill profile.
  await go('/profile');
  t0 = Date.now();
  await caption('1 / Skill profile: Sam, a TypeScript developer. Goal: Stack Rust. Stored in SQLite.');
  await sleep(4000);
  await scrollTo(page.getByRole('heading', { name: 'Skills' }).first());
  await sleep(4500);
  await pointAt(page.getByRole('button', { name: 'Save profile' }));
  await at(14);
  await caption('1 / Profiles are stored: a second one can be created and switched to.');
  await scrollTop();
  await click(page.getByRole('link', { name: 'New profile' }).first());
  await sleep(3500);

  // Beat 2 (0:25-0:50): Gap analysis, remove one gap and add one.
  await at(25);
  await go('/gaps');
  await caption('2 / Gap analysis from skills.json: head start first, then 17 gaps.');
  await sleep(5000);
  const macros = page.locator('tr', { hasText: 'concept:macros' });
  await scrollTo(macros);
  await caption('2 / Remove a gap: Macros. Every gap edit creates a new path version.');
  await click(macros.getByRole('button', { name: /Remove/ }));
  await sleep(2500);
  await at(37);
  const select = page.getByLabel('Gap to add');
  await scrollTo(select);
  await caption('2 / Add a gap from the skill graph: Docker.');
  await pointAt(select);
  await select.selectOption({ label: 'Docker' });
  await sleep(1200);
  await click(page.getByRole('button', { name: 'Add gap' }));
  await sleep(1500);
  await scrollTo(page.locator('tr', { hasText: 'Docker' }).first());

  // Beat 3 (0:50-1:10): Learning path.
  await at(50);
  await go('/path');
  await caption('3 / Learning path: prerequisites first. Known concepts are skipped with the reason.');
  await sleep(5000);
  await click(page.getByRole('link', { name: /Union types versus enums/ }).first());
  await caption('3 / Each step: what you know in TypeScript, what differs in Rust, its kind and a check.');
  await sleep(2500);
  await page.mouse.wheel(0, 380);
  await sleep(4000);

  // Beat 4 (1:10-1:45): Progress check, then a path change with carry-over.
  await at(70);
  await click(page.getByRole('link', { name: 'Answer the check question' }).first());
  await caption('4 / Progress check: answer the step check, graded from the transfer table.');
  await sleep(2500);
  await click(page.getByLabel('Compile error: non-exhaustive patterns'));
  await click(page.getByRole('button', { name: 'Check answer' }));
  await sleep(4000);
  await at(80);
  await go('/');
  await caption('4 / The step is done; the home screen shows what comes next.');
  await sleep(4500);
  await at(87);
  await go('/gaps');
  await caption('4 / Change the path: remove Lifetimes. That makes path v4.');
  const lifetimes = page.locator('tr', { hasText: 'concept:lifetimes' });
  await scrollTo(lifetimes);
  await click(lifetimes.getByRole('button', { name: /Remove/ }));
  await sleep(1500);
  await at(94);
  await go('/path/versions?from=3&to=4');
  await caption('4 / Version diff: kept, dropped, inserted. The completed step carries over.');
  await sleep(3500);
  await page.mouse.wheel(0, 300);

  // Beat 5 (1:45-2:20): the Tutor chat, offline.
  await at(105);
  await go('/path');
  await click(page.getByRole('link', { name: /Ownership and moves/ }).first());
  await caption('5 / Agent feature: the Tutor. No API key tonight, so it answers from the graph.');
  await sleep(1500);
  await sendToTutor('How is ownership different from JS references?');
  await sleep(6000);
  await at(119);
  await caption('5 / Tool calls show as rows. A slash command proposes a path change as a dry run.');
  await sendToTutor('/add-gap concept:macros');
  await sleep(4500);
  await at(130);
  await caption('5 / Nothing changes until Accept. Accept creates path v5.');
  await click(tutor().getByRole('button', { name: 'Accept' }).last());
  await sleep(4500);
  await at(140);
}

async function fault(kind) {
  // Beat 6 (2:20-2:40) and beat 7 (2:40-2:58): the agent's failure paths on the same step.
  const start = kind === 'timeout' ? 140 : 160;
  const end = kind === 'timeout' ? 160 : 178;
  await go('/');
  t0 = Date.now() - start * 1000;
  await caption(
    kind === 'timeout'
      ? '6 / Restarted with AGENT_FAULT=timeout: the agent never answers.'
      : '7 / Restarted with AGENT_FAULT=badjson: the agent answers malformed JSON.',
  );
  await sleep(2500);
  await go('/path?step=5');
  await caption(
    kind === 'timeout'
      ? '6 / Same step: the graph answer, a labelled timeout notice, and the chip says Agent offline.'
      : '7 / One repair retry, then the graph answer with a could-not-read line. No error page.',
  );
  const notice = page.getByText(
    kind === 'timeout' ? 'did not answer in 20 s' : 'could not be read, even after one retry',
  );
  await scrollTo(notice.first());
  await at(start + 11);
  if (kind === 'timeout') {
    await caption('6 / The Tutor chat degrades the same way: graph answer, notice and Retry.');
    await sendToTutor('Why does my match not compile?');
  } else {
    await caption('Offline first: every capability works with no key; agent failures stay labelled.');
  }
  await at(end);
}

if (segment === 'offline') await offline();
else if (segment === 'timeout' || segment === 'badjson') await fault(segment);
else throw new Error(`unknown segment ${segment}`);

await context.close();
await browser.close();
// For record.sh: seconds of lead-in before the first scene (to trim) and the segment length.
// The fault segments shift t0 back by their start time, so add it back.
const shift = segment === 'timeout' ? 140 : segment === 'badjson' ? 160 : 0;
const length = segment === 'offline' ? 140 : segment === 'timeout' ? 20 : 18;
const lead = ((t0 - videoStart) / 1000 + shift).toFixed(3);
writeFileSync(join(videoDir, 'lead.txt'), lead);
writeFileSync(join(videoDir, 'length.txt'), String(length));
console.log(`segment ${segment}: done, lead ${lead} s, length ${length} s`);
