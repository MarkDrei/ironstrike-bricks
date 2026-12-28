#!/usr/bin/env node
// Screenshots and short videos of the web build on this VPS (headless Chromium, WebGPU via SwiftShader).
//
//   node scripts/capture.cjs shot  <webdir> <out.png>  [--seed N] [--at STEP] [--size 1280x720] [--query 'view=player&touch']
//   node scripts/capture.cjs video <webdir> <out.webm> [--seed N] [--frames 90] [--fps 30] [--size 854x480]
//
// <webdir> holds the wasm-bindgen output plus index.html (e.g. from scripts/fetch-web.sh).
// The game runs in test mode with manual stepping (?test&step=manual): time only advances when this
// script raises window.__bricksStep, so every image is reproducible however slow the renderer is.
// Videos are rendered frame by frame and encoded with Playwright's ffmpeg (JPEG frames -> VP9 WebM).

const http = require('http');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');

const HOME = process.env.HOME;
const PW = process.env.PLAYWRIGHT_MODULE || `${HOME}/clones/Spacewars3/node_modules/playwright`;
const CHROME = process.env.CHROME ||
  `${HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`;
const FFMPEG = process.env.FFMPEG || `${HOME}/.cache/ms-playwright/ffmpeg-1013/ffmpeg-linux`;
const LIBS = `${HOME}/.local/opt/chromium-libs/usr/lib/x86_64-linux-gnu`;

const [mode, webdir, out, ...rest] = process.argv.slice(2);
if (!['shot', 'video'].includes(mode) || !webdir || !out) {
  console.error(fs.readFileSync(__filename, 'utf8').split('\n').slice(1, 6).join('\n'));
  process.exit(2);
}
const opt = {};
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, '')] = rest[i + 1];
const seed = opt.seed || '1234';
const [w, h] = (opt.size || (mode === 'shot' ? '1280x720' : '854x480')).split('x').map(Number);

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

function serve(dir) {
  const server = http.createServer((req, res) => {
    const name = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const file = path.join(dir, name === '/' ? 'index.html' : name);
    if (!file.startsWith(path.resolve(dir)) || !fs.existsSync(file)) { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'content-type': TYPES[path.extname(file)] || 'application/octet-stream' });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok(server)));
}

function parseTitle(t) {
  const m = {};
  for (const part of t.split(' ').slice(1)) { const [k, v] = part.split('='); m[k] = v; }
  return { frame: +m.frame, step: +m.step, stepframe: +m.stepframe, ready: m.ready === '1', chunks: m.chunks };
}

async function state(page) {
  const err = await page.evaluate(() => window.__bricksError);
  if (err) throw new Error('page error: ' + err);
  const t = await page.title();
  return t.startsWith('bricks ') ? parseTitle(t) : null;
}

async function waitFor(page, what, test, timeoutMs = 240000) {
  const end = Date.now() + timeoutMs;
  for (;;) {
    const s = await state(page);
    if (s && test(s)) return s;
    if (Date.now() > end) throw new Error(`timeout waiting for ${what}; last state ${JSON.stringify(s)}`);
    await page.waitForTimeout(100);
  }
}

// Set the step and wait until it was taken and the frame after it has run (the step's frame is presented).
async function stepTo(page, step) {
  await page.evaluate((n) => { window.__bricksStep = n; }, step);
  await waitFor(page, `step ${step}`, (s) => s.step === step);
  const s = await state(page);
  await waitFor(page, `frames after step ${step}`, (x) => x.frame >= s.stepframe + 1);
}

(async () => {
  process.env.LD_LIBRARY_PATH = [LIBS, process.env.LD_LIBRARY_PATH].filter(Boolean).join(':');
  const { chromium } = require(PW);
  const server = await serve(path.resolve(webdir));
  const browser = await chromium.launch({
    executablePath: CHROME,
    args: ['--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader', '--enable-features=Vulkan',
      '--use-vulkan=swiftshader', '--use-angle=swiftshader'],
  });
  const started = Date.now();
  try {
    const page = await browser.newPage({ viewport: { width: w, height: h } });
    page.on('console', (m) => { if (['error', 'warning'].includes(m.type())) console.log(`[${m.type()}]`, m.text()); });
    page.on('pageerror', (e) => console.log('[pageerror]', e.message));
    const extra = opt.query ? '&' + opt.query : '';
    const url = `http://127.0.0.1:${server.address().port}/?test&step=manual&seed=${seed}${extra}`;
    await page.goto(url);
    const ready = await waitFor(page, 'world ready', (s) => s.ready);
    console.log(`ready after ${((Date.now() - started) / 1000).toFixed(1)} s (frame ${ready.frame}, chunks ${ready.chunks})`);

    if (mode === 'shot') {
      await stepTo(page, Number(opt.at || 1));
      await page.screenshot({ path: out });
      console.log('wrote', out);
    } else {
      const frames = Number(opt.frames || 90);
      const fps = Number(opt.fps || 30);
      const ff = spawn(FFMPEG, ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(fps),
        '-c:v', 'mjpeg', '-i', 'pipe:0', '-c:v', 'libvpx-vp9', '-b:v', '2M', '-deadline', 'realtime', '-cpu-used', '8', out],
      { stdio: ['pipe', 'inherit', 'inherit'] });
      let ffError = null;
      const done = new Promise((ok) => ff.on('close', (c) => { if (c !== 0) ffError = new Error('ffmpeg exit ' + c); ok(); }));
      ff.stdin.on('error', () => {});
      for (let i = 1; i <= frames; i++) {
        if (ffError) break;
        await stepTo(page, i);
        // Playwright's ffmpeg only decodes MJPEG, so frames go in as high-quality JPEG.
        ff.stdin.write(await page.screenshot({ type: 'jpeg', quality: 92 }));
        if (i % 10 === 0) console.log(`frame ${i}/${frames}`);
      }
      ff.stdin.end();
      await done;
      if (ffError) throw ffError;
      console.log('wrote', out);
    }
  } finally {
    await browser.close();
    server.close();
    console.log(`total ${((Date.now() - started) / 1000).toFixed(1)} s`);
  }
})().catch((e) => { console.error(e.message); process.exit(1); });
