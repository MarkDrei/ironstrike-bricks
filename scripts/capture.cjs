#!/usr/bin/env node
// Screenshots and short videos of the web build on this VPS (headless Chromium, WebGPU via SwiftShader).
//
//   node scripts/capture.cjs shot  <webdir> <out.jpg>  [--seed N] [--at STEP] [--size 1280x720] [--query 'view=player&touch']
//   node scripts/capture.cjs video <webdir> <out.webm> [--seed N] [--frames 90] [--fps 30] [--size 854x480]
//         --cuts 'query1;query2;...' splits the frames over several views, rendered in parallel
//   node scripts/capture.cjs bench <webdir> [--query ...] [--frames 4]  cost of one frame: processor time and draw calls
//   node scripts/capture.cjs e2e   <webdir>              plays the game with real input events, exits 1 on failure
//
// <webdir> holds the wasm-bindgen output plus index.html (e.g. from scripts/fetch-web.sh).
// The game runs in test mode with manual stepping (?test&step=manual): time only advances when this
// script raises window.__bricksStep, so every image is reproducible however slow the renderer is.
// Videos are rendered frame by frame and encoded with Playwright's ffmpeg (JPEG frames -> VP9 WebM).

const http = require('http');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');

const WINDOWS = process.platform === 'win32';
const HOME = process.env.HOME || require('os').homedir();
const PW = process.env.PLAYWRIGHT_MODULE ||
  `${WINDOWS ? 'C:/MDD/Clones' : `${HOME}/clones`}/Spacewars3/node_modules/playwright`;
const CHROME = process.env.CHROME || WINDOWS && 'C:/Program Files/Google/Chrome/Application/chrome.exe' ||
  `${HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`;
const FFMPEG = process.env.FFMPEG || WINDOWS && 'ffmpeg' || `${HOME}/.cache/ms-playwright/ffmpeg-1013/ffmpeg-linux`;
const LIBS = `${HOME}/.local/opt/chromium-libs/usr/lib/x86_64-linux-gnu`;

const args = process.argv.slice(2);
if (['e2e', 'bench'].includes(args[0])) args.splice(2, 0, ''); // writes no file
const [mode, webdir, out, ...rest] = args;
if (!['shot', 'video', 'e2e', 'bench'].includes(mode) || !webdir || (!out && ['shot', 'video'].includes(mode))) {
  console.error(fs.readFileSync(__filename, 'utf8').split('\n').slice(1, 9).join('\n'));
  process.exit(2);
}
const opt = {};
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, '')] = rest[i + 1];
const seed = opt.seed || '1234';
const [w, h] = (opt.size || ({ shot: '1280x720', video: '854x480', e2e: '320x180', bench: '480x216' }[mode])).split('x').map(Number);

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.ogg': 'audio/ogg' };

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
  return { frame: +m.frame, step: +m.step, stepframe: +m.stepframe, ready: m.ready === '1', chunks: m.chunks,
    pos: (m.pos || '').split(',').map(Number), mode: m.mode, world: +m.world, broken: +m.broken,
    placed: +m.placed, block: +m.block, gfx: m.gfx, saves: +m.saves, boat: +m.boat,
    bag: m.bag || '', open: m.open === '1',
    food: +m.food, unease: +m.unease, hours: +m.hours,
    life: +m.life, beasts: +m.beasts,
    letters: +m.letters, talks: +m.talks, reading: m.reading === '1', place: (m.place || '').split(',').map(Number) };
}

async function state(page) {
  const err = page.crash || await page.evaluate(() => window.__bricksError);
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
    await page.waitForTimeout(20);
  }
}

// What only a browser can show: drawing, sound, stored games, real input. The rules of the game are
// tested much faster in crates/bricks_game/src/tests.rs. The parts are independent and run side by side.
// Every check throws on failure.
const check = (ok, what, s) => {
  if (!ok) throw new Error(`FAILED: ${what} ${JSON.stringify(s)}`);
  console.log('ok:', what);
};
// Take n steps and return the state after the last one (no need to wait for its picture).
const run = async (page, n) => {
  const step = (await state(page)).step + n;
  await page.evaluate((v) => { window.__bricksStep = v; }, step);
  return waitFor(page, `step ${step}`, (s) => s.step === step);
};

// Draw the 3D view from now on. Pages start without it, because that is several times faster. The
// first frames may still miss parts whose shaders are being prepared.
const show = async (page) => {
  await page.evaluate(() => { window.__bricksBlind = 0; });
  const { frame } = await state(page);
  await waitFor(page, 'the first pictures', (s) => s.frame >= frame + 5);
};

// Type a console command, e.g. "give stone 5".
const command = async (page, text) => {
  await page.focus('#bricks');
  await page.keyboard.press('/');
  await page.keyboard.type(text, { delay: 15 });
  await page.keyboard.press('Enter');
  return run(page, 1);
};
const tapper = async (page) => {
  const cdp = await page.context().newCDPSession(page);
  return async (x, y) => {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await run(page, 1);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    return run(page, 1);
  };
};
// How many of an item are in the bag.
const count = (s, item) => s.bag.split(',').map((x) => x.split(':')).filter((x) => x[1] === item)
  .reduce((n, x) => n + Number(x[2]), 0);

async function e2eBuild(page) {
  const run_ = (n) => run(page, n);
  const tap = await tapper(page);
  await command(page, 'give boat 5'); // one per slot
  let s = await command(page, 'give stone 2');
  check(s.gfx === '20002000000', 'starts with the chosen graphics', s);
  await page.focus('#bricks');
  await page.keyboard.press('KeyG', { delay: 50 });
  await run_(2);
  const ui = JSON.parse(await page.evaluate(() => window.__bricksUi));
  await tap(...ui.gfx2);
  s = await tap(...ui.gfx3);
  check(s.gfx === '20112000000' && s.placed === 0, 'graphics menu changes smoothing and glow', s);
  await page.keyboard.press('KeyG', { delay: 50 });
  await run_(2);

  await page.keyboard.press('Digit3', { delay: 50 });
  s = await run_(2);
  check(s.block === 2, 'key 3 selects the third block', s);
  // Slots are 5 % of the width plus 2 px wide; this is the sixth.
  s = await tap(w / 2 + (w * 0.05 + 2), h - 6 - w * 0.025);
  check(s.block === 5 && s.placed === 0, 'tapping a slot selects it and builds nothing', s);
  s = await tap(w / 2, h * 0.8);
  check(s.placed === 1 && s.broken === 0 && count(s, 'stone') === 1, 'a tap on the ground places a block from the bag', s);

  // Numbers as in Sound::ALL.
  const heard = await page.evaluate(() => window.bricksAudio.count);
  check(heard[10] === 1 && heard[15] >= 2, 'placing and buttons make sounds', heard);
  // One sound is computed per frame, so the last ones need a moment.
  let around = {};
  for (let i = 0; i < 60 && !(around[32] > 0 && around[35] > 0); i++) {
    await run(page, 1);
    around = await page.evaluate(() => window.bricksAudio.loops);
  }
  check(around[32] > 0 && around[35] > 0, 'the river and the fires can be heard', around);

  await page.keyboard.press('KeyP', { delay: 50 });
  await page.waitForTimeout(5000); // frames that were already on their way
  const asleep = await state(page);
  await page.waitForTimeout(3000);
  s = await state(page);
  check(s.frame === asleep.frame, `renders nothing while paused (frame ${s.frame})`, s);
  s = await tap(w / 2, h * 0.7);
  check(s.placed === 1 && s.step > asleep.step, 'a tap resumes without building', s);
}

// Take one step per rendered frame and copy the canvas right after it (Playwright's screenshots
// need several extra frames each). JPEG, because Playwright's ffmpeg only decodes MJPEG.
const grab = (page, count) => page.evaluate((count) => new Promise((ok) => {
  const canvas = document.getElementById('bricks');
  const list = [];
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (draw) => raf((t) => {
    if (list.length === count) return;
    const before = window.__bricksStep || 0;
    window.__bricksStep = before + 1;
    draw(t);
    if (document.title.includes(` step=${before + 1} `)) list.push(canvas.toDataURL('image/jpeg', 0.92));
    else window.__bricksStep = before; // no game frame in this callback
    if (list.length === count) ok(list);
  });
}), count);

// --do 'give wood 9;KeyI;tap 450 300': console commands, keys, taps (place or name of a button), 'hold mouse' and
// 'wait <steps>' before the picture or video; 'pull x y x y' holds a finger and moves it, without letting go.
// --save <file> starts from this saved game.
async function act(page) {
  for (const step of (opt.do || '').split(';').filter(Boolean)) {
    if (/^[A-Z]/.test(step)) {
      await page.keyboard.press(step, { delay: 50 });
      await run(page, 1);
    } else if (step.startsWith('wait ')) await run(page, Number(step.slice(5)));
    else if (step.startsWith('pull ')) {
      const [x, y, x1, y1] = step.split(' ').slice(1).map(Number);
      const cdp = await page.context().newCDPSession(page);
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      await run(page, 12);
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x1, y: y1 }] });
      await run(page, 2);
    } else if (step === 'hold mouse') await page.mouse.down();
    else if (/^tap \D/.test(step)) await (await tapper(page))(...(await page.evaluate((name) => JSON.parse(window.__bricksUi)[name], step.slice(4))));
    else if (step.startsWith('tap ')) await (await tapper(page))(...step.split(' ').slice(1).map(Number));
    else await command(page, step);
  }
}

// Processor seconds used so far by our browser's processes of one type (independent of other load on the machine).
// "gpu-process" is the software renderer: it stands for the graphics card of a weak device.
const used = (type) => {
  const all = {};
  for (const pid of fs.readdirSync('/proc').filter((d) => /^\d+$/.test(d))) {
    try {
      const f = fs.readFileSync(`/proc/${pid}/stat`, 'utf8').split(') ').pop().split(' ');
      all[pid] = { parent: f[1], ticks: Number(f[11]) + Number(f[12]), line: fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8') };
    } catch { /* the process has ended */ }
  }
  const ours = (pid) => pid === String(process.pid) || (all[pid] ? ours(all[pid].parent) : false);
  return Object.keys(all).filter((pid) => all[pid].line.includes(`--type=${type}`) && ours(pid))
    .reduce((sum, pid) => sum + all[pid].ticks, 0) / 100;
};

// Counts what the game asks of the graphics card.
const countDraws = () => {
  const n = window.__draws = { passes: {}, buffers: 0 };
  const wrap = (proto, name, f) => { const old = proto[name]; proto[name] = function (...a) { f.call(this, ...a); return old.apply(this, a); }; };
  const begin = GPUCommandEncoder.prototype.beginRenderPass;
  GPUCommandEncoder.prototype.beginRenderPass = function (d) {
    const pass = begin.call(this, d);
    pass.__n = n.passes[d.label || '?'] ??= [0, 0, 0];
    pass.__n[0]++;
    return pass;
  };
  wrap(GPURenderPassEncoder.prototype, 'draw', function (v, i = 1) { this.__n[1]++; this.__n[2] += v * i; });
  wrap(GPURenderPassEncoder.prototype, 'drawIndexed', function (v, i = 1) { this.__n[1]++; this.__n[2] += v * i; });
  wrap(GPURenderPassEncoder.prototype, 'drawIndexedIndirect', function () { this.__n[1]++; });
  wrap(GPUQueue.prototype, 'writeBuffer', (b, o, data, from, size) => { n.buffers += size ?? data.byteLength; });
};

async function bench(page) {
  const measure = async (what, frames = Number(opt.frames || 4)) => {
    await run(page, 1);
    await page.evaluate(() => { window.__draws.passes = {}; window.__draws.buffers = 0; });
    const [cpu, gpu, first] = [used('renderer'), used('gpu-process'), (await state(page)).frame];
    await run(page, frames);
    const n = (await state(page)).frame - first;
    const ms = (now, before) => Math.round((now - before) * 1000 / n);
    console.log(`${what}: page ${ms(used('renderer'), cpu)} ms, graphics ${ms(used('gpu-process'), gpu)} ms per frame (${n} frames)`);
    return n;
  };
  await measure('without 3D', 20);
  await show(page);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Profiler.enable');
  await cdp.send('Profiler.setSamplingInterval', { interval: 200 });
  await cdp.send('Profiler.start');
  const n = await measure('with 3D');
  const { profile } = await cdp.send('Profiler.stop');
  const { passes, buffers } = await page.evaluate(() => window.__draws);
  console.log(`uploads ${Math.round(buffers / n / 1024)} KB per frame`);
  for (const [label, [count, draws, vertices]] of Object.entries(passes)) {
    console.log(`  ${label}: ${(count / n).toFixed(1)} passes, ${(draws / n).toFixed(0)} draws, ${Math.round(vertices / n)} vertices`);
  }
  // Where the page spends its time, by function.
  const self = {};
  const names = Object.fromEntries(profile.nodes.map((node) => [node.id, node.callFrame.functionName || '?']));
  profile.samples.forEach((id, i) => { self[names[id]] = (self[names[id]] || 0) + profile.timeDeltas[i] / 1000 / n; });
  const busy = Object.entries(self).filter(([name]) => !['(idle)', '(program)'].includes(name)).reduce((sum, [, ms]) => sum + ms, 0);
  console.log(`page busy ${busy.toFixed(1)} ms per frame`);
  for (const [name, ms] of Object.entries(self).sort((a, b) => b[1] - a[1]).slice(0, Number(opt.top || 12))) {
    console.log(`  ${ms.toFixed(2)} ms ${name.slice(0, 150)}`);
  }
}

// Letters and dreams are really spoken; ends in the gloomy world with a creature to draw.
async function e2eVoice(page) {
  // Without waiting for the narrator.
  await command(page, 'set story 0');
  let s = await run(page, 2);
  await command(page, `teleport ${s.place[0]} ${s.place[1]}`);
  // The bottle is opened first.
  s = await run(page, 115);
  check(s.letters === 1 && s.reading, 'finds the first letter and shows it', s);
  await heard(page, 'brief_1');
  await page.keyboard.press('Escape', { delay: 50 });
  await run(page, 1);
  await page.waitForFunction(() => window.__voice.paused, null, { timeout: 30000 });
  await command(page, 'voice traum');
  await heard(page, 'traum');
  await page.keyboard.press('KeyP', { delay: 50 });
  await page.waitForFunction(() => window.__voice.paused, null, { timeout: 30000 });
  await page.keyboard.press('KeyP', { delay: 50 });
  await page.waitForFunction(() => !window.__voice.paused, null, { timeout: 30000 });
  console.log('ok: the voice stops for closed letters and during the pause');
  await command(page, 'world -1');
  s = await command(page, 'spawn golem');
  check(s.world === -1 && s.beasts >= 1, 'goes below', s);
  await waitFor(page, 'the world below', (x) => x.chunks.split('/')[0] === x.chunks.split('/')[1]);
}

async function e2eSave(page, load) {
  const run_ = (n) => run(page, n);
  await page.focus('#bricks');
  await page.keyboard.down('KeyW');
  await run_(20);
  await page.keyboard.up('KeyW');
  await command(page, 'give stone 7');
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: w / 2, y: h * 0.8 }] });
  await run_(2);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  const before = await run_(34);
  check(before.placed === 1 && before.saves > 0, 'saves a second after building', before);
  const text = () => page.evaluate(() => localStorage.getItem('welt-1234'));
  // Chunks and their blocks (4 characters each) are saved in any order.
  const edits = (t) => t.split('\n').filter((l) => l.startsWith('edits')).map((l) => {
    const at = l.lastIndexOf(' ') + 1;
    return l.slice(0, at) + l.slice(at).match(/.{4}/g).sort().join('');
  }).sort().join();
  const saved = await text();
  await load();
  const after = await run(page, 1);
  check(Math.hypot(after.pos[0] - before.pos[0], after.pos[2] - before.pos[2]) < 0.2, 'reload keeps the position', after);
  check(count(after, 'stone') === 6, 'reload keeps the bag', after);
  check(/^skill running (?!0$)/m.test(saved), 'walking was practised and saved', after);
  await page.evaluate(() => localStorage.removeItem('welt-1234'));
  const again = await run(page, 310);
  check(again.saves > 0 && edits(saved).length > 10 && edits(await text()) === edits(saved),
    'reload keeps the blocks', again);
  await page.keyboard.press('/');
  await page.keyboard.type('new 77', { delay: 15 });
  // The page loads again by itself and starts without steps.
  const loaded = page.waitForEvent('load', { timeout: 60000 });
  await page.keyboard.press('Enter');
  await loaded;
  const fresh = await waitFor(page, 'a new game', (x) => x.ready && x.step === 0);
  const slot = await page.evaluate(() => localStorage.getItem(localStorage.getItem('aktuell-1234')));
  check(/^seed 77$/m.test(slot) && count(fresh, 'stone') === 0, 'a new game with a chosen seed', fresh);
  check(/^seed 1234$/m.test(await text()), 'and the old one stays', fresh);
}

// The recording is really playing: its position moves on.
const heard = async (page, id) => {
  await page.waitForFunction((file) => window.__voice?.src.endsWith(file) && window.__voice.currentTime > 0.2,
    `/voice/${id}.ogg`, { timeout: 30000 });
  console.log('ok: speaks', id);
};

(async () => {
  process.env.LD_LIBRARY_PATH = [LIBS, process.env.LD_LIBRARY_PATH].filter(Boolean).join(':');
  const { chromium } = require(PW);
  const server = await serve(path.resolve(webdir));
  const browser = await chromium.launch({
    executablePath: CHROME,
    args: ['--mute-audio', '--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader', '--enable-features=Vulkan',
      '--use-vulkan=swiftshader', '--use-angle=swiftshader'],
  });
  const started = Date.now();
  try {
    let errors = 0;
    // Opens the game with these extra parameters and waits until the world is built.
    const open = async (query, [width, height] = [w, h]) => {
      const page = await browser.newPage({ viewport: { width, height }, hasTouch: mode === 'e2e' || /tap|pull/.test(opt.do) });
      page.on('console', (m) => {
        // Bevy logs its errors as plain console lines that start with "%cERROR".
        const error = m.type() === 'error' || m.text().startsWith('%cERROR');
        if (error) errors++;
        if (error || m.type() === 'warning') console.log(`[${m.type()}]`, m.text().slice(0, 500));
      });
      page.on('pageerror', (e) => {
        if (!e.message.includes('Using exceptions for control flow')) { errors++; page.crash = e.message; }
        console.log('[pageerror]', e.message);
      });
      // Keeps the last voice for the checks.
      await page.addInitScript(() => {
        window.__bricksBlind = 1;
        window.Audio = class extends Audio { constructor(src) { super(src); window.__voice = this; } };
      });
      if (mode === 'bench') await page.addInitScript(countDraws);
      if (opt.save) {
        const text = fs.readFileSync(opt.save, 'utf8');
        await page.addInitScript(([k, v]) => localStorage.setItem(k, v), [`welt-${seed}`, text]);
      }
      page.load = async () => {
        await page.goto(`http://127.0.0.1:${server.address().port}/?test&step=manual&seed=${seed}&${query}`);
        await waitFor(page, 'world ready', (s) => s.ready);
      };
      await page.load();
      console.log(`ready after ${((Date.now() - started) / 1000).toFixed(1)} s`);
      return page;
    };

    if (mode === 'e2e') {
      // Short view distance: these parts check numbers, not pictures.
      // All parts end with drawn frames, so broken shaders are noticed; this one draws all the time.
      const drawn = (part) => ({ [part.name]: async (page, load) => { await show(page); await part(page, load); } })[part.name];
      const all = [
        [drawn(e2eBuild), 'view=player&gfx=20002'],
        [e2eSave, 'view=player&gfx=221120&save'],
        [e2eVoice, 'view=player&gfx=221120', [800, 400]],
      ];
      // --only e2eSave,e2eVoice plays just these.
      const parts = all.filter(([part]) => !opt.only || opt.only.split(',').includes(part.name));
      const worker = async () => {
        while (parts.length) {
          const [part, query, size] = parts.shift();
          const page = await open(query, size);
          await part(page, page.load);
          await show(page);
          await page.close();
        }
      };
      await Promise.all([worker(), worker(), worker()]);
    } else if (mode === 'bench') {
      const page = await open(opt.query || 'view=player');
      await act(page);
      await bench(page);
    } else if (mode === 'shot') {
      const page = await open(opt.query || '');
      await act(page);
      if (opt.at > 1) await run(page, opt.at - 1);
      await show(page);
      const images = await grab(page, 1);
      fs.writeFileSync(out, Buffer.from(images.pop().split(',')[1], 'base64'));
    } else {
      // Views render side by side; the frames are encoded in order afterwards.
      const cuts = (opt.cuts || opt.query || '').split(';');
      const perCut = Math.ceil(Number(opt.frames || 90) / cuts.length);
      const frames = [];
      const render = async (n) => {
        const page = await open(cuts[n]);
        await act(page);
        await show(page);
        frames[n] = await grab(page, perCut);
        await page.close();
      };
      // Three pages at a time: more would not fit next to the other services on the VPS.
      let next = 0;
      const worker = async () => { while (next < cuts.length) await render(next++); };
      await Promise.all([worker(), worker(), worker()]);
      // --keep 80,95 also writes these frames as pictures next to the video.
      for (const n of (opt.keep || '').split(',').filter(Boolean)) {
        fs.writeFileSync(`${out}.${n}.jpg`, Buffer.from(frames.flat()[n].split(',')[1], 'base64'));
      }
      const ff = spawn(FFMPEG, ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', opt.fps || '30',
        '-c:v', 'mjpeg', '-i', 'pipe:0', '-c:v', 'libvpx-vp9', '-b:v', '2M', '-deadline', 'realtime', '-cpu-used', '8', out],
      { stdio: ['pipe', 'inherit', 'inherit'] });
      ff.stdin.on('error', () => {});
      ff.stdin.end(Buffer.concat(frames.flat().map((f) => Buffer.from(f.split(',')[1], 'base64'))));
      const code = await new Promise((ok) => ff.on('close', ok));
      if (code !== 0) throw new Error('ffmpeg exit ' + code);
    }
    if (errors) throw new Error(`FAILED: ${errors} error(s) in the browser console`);
    console.log(mode === 'e2e' ? 'e2e passed' : mode === 'bench' ? '' : `wrote ${out}`);
  } finally {
    await browser.close();
    server.close();
    console.log(`total ${((Date.now() - started) / 1000).toFixed(1)} s`);
  }
})().catch((e) => { console.error(e.message); process.exit(1); });
