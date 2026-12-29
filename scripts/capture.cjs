#!/usr/bin/env node
// Screenshots and short videos of the web build on this VPS (headless Chromium, WebGPU via SwiftShader).
//
//   node scripts/capture.cjs shot  <webdir> <out.jpg>  [--seed N] [--at STEP] [--size 1280x720] [--query 'view=player&touch']
//   node scripts/capture.cjs video <webdir> <out.webm> [--seed N] [--frames 90] [--fps 30] [--size 854x480]
//         --cuts 'query1;query2;...' splits the frames over several views, rendered in parallel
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

const HOME = process.env.HOME;
const PW = process.env.PLAYWRIGHT_MODULE || `${HOME}/clones/Spacewars3/node_modules/playwright`;
const CHROME = process.env.CHROME ||
  `${HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`;
const FFMPEG = process.env.FFMPEG || `${HOME}/.cache/ms-playwright/ffmpeg-1013/ffmpeg-linux`;
const LIBS = `${HOME}/.local/opt/chromium-libs/usr/lib/x86_64-linux-gnu`;

const args = process.argv.slice(2);
if (args[0] === 'e2e') args.splice(2, 0, ''); // writes no file
const [mode, webdir, out, ...rest] = args;
if (!['shot', 'video', 'e2e'].includes(mode) || !webdir || !(out || mode === 'e2e')) {
  console.error(fs.readFileSync(__filename, 'utf8').split('\n').slice(1, 8).join('\n'));
  process.exit(2);
}
const opt = {};
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, '')] = rest[i + 1];
const seed = opt.seed || '1234';
const [w, h] = (opt.size || ({ shot: '1280x720', video: '854x480', e2e: '320x180' }[mode])).split('x').map(Number);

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

// Middle of a river with seed 1234 (x, y, z); the same in all parallel worlds.
const RIVER = '251,3,228';

// Play-through with real browser input, in independent parts that run side by side.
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

async function e2eMove(page) {
  const run_ = (n) => run(page, n);
  const dist = (a, b) => Math.hypot(a.pos[0] - b.pos[0], a.pos[2] - b.pos[2]);

  const start = await run_(5);
  check(Math.abs(start.pos[1] % 1) < 0.01 && start.mode === 'Walk', 'stands on the ground', start);

  await page.focus('#bricks');
  await page.keyboard.down('Space');
  await run_(1);
  await page.keyboard.up('Space');
  let top = 0;
  for (let i = 0; i < 14; i++) top = Math.max(top, (await run_(1)).pos[1] - start.pos[1]);
  check(top > 1.45 && top < 1.51, `jumps 1.5 m (${top.toFixed(3)})`, start);
  let s = await run_(12);
  check(Math.abs(s.pos[1] - start.pos[1]) < 0.01, 'lands again', s);

  await page.keyboard.down('KeyW');
  s = await run_(10);
  await page.keyboard.up('KeyW');
  check(dist(s, start) > 0.5, `walks (${dist(s, start).toFixed(2)} m)`, s);

  await page.keyboard.press('KeyF', { delay: 50 });
  s = await run_(2);
  check(s.mode === 'Fly', 'F switches to flying', s);
  await page.keyboard.press('KeyF', { delay: 50 });
  s = await run_(15);
  check(s.mode === 'Walk', 'F switches back to walking', s);
}

async function e2eMine(page) {
  const run_ = (n) => run(page, n);
  let s = await run_(3);
  // Hold a finger still on the ground right of the middle: mines the block there.
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, touchPoints) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints });
  await touch('touchStart', [{ x: w * 0.5, y: h * 0.8 }]);
  s = await run_(8);
  check(s.broken === 0, 'a short hold does not break the block', s);
  s = await run_(30);
  await touch('touchEnd', []);
  check(s.broken >= 1 && s.bag !== '', 'holding breaks the block and puts it into the bag', s);
  const before = s.broken;
  await touch('touchStart', [{ x: w * 0.5, y: h * 0.6 }]);
  await touch('touchMove', [{ x: w * 0.6, y: h * 0.6 }]);
  s = await run_(40);
  await touch('touchEnd', []);
  check(s.broken === before, 'dragging looks around and does not mine', s);
}

async function e2eBuild(page) {
  const run_ = (n) => run(page, n);
  const tap = await tapper(page);
  await command(page, 'give boat 5'); // one per slot
  let s = await command(page, 'give stone 2');
  check(s.gfx === '200020000', 'starts with the chosen graphics', s);
  await page.focus('#bricks');
  await page.keyboard.press('KeyG', { delay: 50 });
  await run_(2);
  const ui = JSON.parse(await page.evaluate(() => window.__bricksUi));
  await tap(...ui.gfx2);
  s = await tap(...ui.gfx3);
  check(s.gfx === '201120000' && s.placed === 0, 'graphics menu changes smoothing and glow', s);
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
  check(/^seed 77$/m.test(await text()) && count(fresh, 'stone') === 0, 'a new game with a chosen seed', fresh);
}

async function e2eCraft(page) {
  const tap = await tapper(page);
  const size = page.viewportSize();
  await command(page, 'set story 6'); // all recipes
  const press = async (name) => {
    let at;
    // A menu that has just opened is drawn one frame later.
    for (let i = 0; i < 5 && !at; i++) {
      if (i) await run(page, 1);
      at = JSON.parse(await page.evaluate(() => window.__bricksUi))[name];
    }
    if (!at) throw new Error(`FAILED: no button ${name}`);
    return tap(...at);
  };
  const make = async (item) => { await press(`recipe:${item}`); return press('craft'); };
  await command(page, 'give wood 6');
  await page.keyboard.press('KeyI', { delay: 50 });
  let s = await run(page, 2);
  check(s.open, 'I opens the bag', s);
  await press('recipe:planks');
  for (let i = 0; i < 5; i++) s = await press('craft');
  check(count(s, 'planks') === 20 && count(s, 'wood') === 1, 'makes planks', s);
  await make('stick');
  s = await make('workbench');
  check(count(s, 'workbench') === 1 && count(s, 'stick') === 4 && count(s, 'wood') === 0, 'makes a workbench', s);
  s = await make('wood_shovel');
  check(count(s, 'wood_shovel') === 0, 'tools need the workbench', s);
  const slot = s.bag.split(',').find((x) => x.includes('workbench')).split(':')[0];
  await press(`slot${slot}`);
  s = await press('slot0');
  check(s.bag.startsWith('0:workbench:1'), 'moves things in the bag', s);
  await page.keyboard.press('KeyI', { delay: 50 });
  await run(page, 2);
  await page.keyboard.press('Digit1', { delay: 50 });
  await run(page, 2);
  s = await tap(size.width / 2, size.height * 0.7);
  check(!s.open && s.placed === 1 && count(s, 'workbench') === 0, 'places the workbench', s);
  s = await tap(size.width / 2, size.height * 0.65);
  check(s.open && s.placed === 1, 'a tap on the workbench opens it', s);
  s = await make('wood_shovel');
  check(count(s, 'wood_shovel') === 1, 'makes a shovel at the workbench', s);
}

async function e2eLive(page) {
  const tap = await tapper(page);
  const size = page.viewportSize();
  const bush = [size.width * 0.52, size.height * 0.75]; // the left half is the stick
  const bed = [size.width * 0.66, size.height * 0.66];
  await command(page, 'set food 50');
  let s = await command(page, 'give berries 2');
  const hungry = s.food;
  s = await tap(...bed);
  check(s.food > hungry + 5 && count(s, 'berries') === 1, 'eats berries', s);
  s = await tap(...bed);
  await command(page, 'give berry_bush 1');
  s = await tap(...bush);
  check(s.placed === 1 && s.bag === '', 'plants a berry bush', s);
  s = await tap(...bush);
  check(count(s, 'berries') === 0, 'a new bush has no berries yet', s);
  await command(page, 'give bed 1');
  s = await tap(...bed);
  check(s.placed === 2 && s.bag === '', 'puts up a bed', s);
  await command(page, 'set time 12');
  s = await tap(...bed);
  check(s.hours > 11 && s.hours < 13, 'nobody sleeps at noon', s);
  await command(page, 'set time 22');
  s = await run(page, 30);
  check(s.unease > 0, `a night outside is uneasy (${s.unease})`, s);
  s = await tap(...bed);
  check(s.hours > 6 && s.hours < 7 && s.unease === 0, 'sleeps until the morning', s);
  s = await tap(...bush);
  check(count(s, 'berries') >= 2, 'the bush bears berries in the morning', s);
  await command(page, 'teleport 400 -300');
  s = await run(page, 2);
  check(Math.abs(s.pos[0] - 400) < 1 && Math.abs(s.pos[2] + 300) < 1, 'teleports', s);
  await command(page, 'world -1');
  s = await command(page, 'respawn');
  check(s.world === 0 && Math.abs(s.pos[0] - 400) > 10 && count(s, 'berries') >= 2, 'respawns at home with the bag', s);
}

// The recording is really playing: its position moves on.
const heard = async (page, id) => {
  await page.waitForFunction((file) => window.__voice?.src.endsWith(file) && window.__voice.currentTime > 0.2,
    `/voice/${id}.ogg`, { timeout: 30000 });
  console.log('ok: speaks', id);
};

async function e2eFight(page) {
  const size = page.viewportSize();
  let s = await run(page, 60);
  check(s.beasts === 0, 'no creatures at home', s);
  await command(page, 'give stone_sword 1');
  s = await command(page, 'spawn golem');
  check(s.beasts === 1, 'a creature appears', s);
  // Hold a finger on it; it comes closer by itself.
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: size.width * 0.51, y: size.height * 0.55 }] });
  for (let i = 0; i < 20 && s.beasts; i++) s = await run(page, 10);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  check(s.beasts === 0 && count(s, 'granite') === 3 && s.broken === 0, `beats it (life ${s.life})`, s);
  s = await command(page, 'world -1');
  check(s.world === -1, 'goes to the first world below', s);
  await waitFor(page, 'the world below', (x) => x.chunks.split('/')[0] === x.chunks.split('/')[1]);
  for (let i = 0; i < 4; i++) await command(page, 'spawn golem');
  let hurt = false;
  for (let i = 0; i < 30 && s.world; i++) {
    s = await run(page, 10);
    hurt = hurt || s.life < 100;
  }
  check(hurt && s.world === 0 && s.life === 100 && count(s, 'stone_sword') === 1, 'dying is a bad dream and costs nothing', s);
  await heard(page, 'traum');
  await command(page, 'voice brief_1');
  await heard(page, 'brief_1');
  await page.keyboard.press('KeyP', { delay: 50 });
  await page.waitForFunction(() => window.__voice.paused, null, { timeout: 30000 });
  await page.keyboard.press('KeyP', { delay: 50 });
  await page.waitForFunction(() => !window.__voice.paused, null, { timeout: 30000 });
  console.log('ok: the voice stops during the pause');
}

async function e2eStory(page) {
  const tap = await tapper(page);
  const size = page.viewportSize();
  const ui = async () => JSON.parse(await page.evaluate(() => window.__bricksUi));
  let s = await run(page, 2);
  check(s.letters === 0 && s.place[0] !== 0, 'the first bottle waits at the bank', s);
  await page.keyboard.press('KeyI', { delay: 50 });
  await run(page, 2);
  let known = Object.keys(await ui()).filter((n) => n.startsWith('recipe:'));
  check(known.length === 2, 'only planks and sticks are known at first', known);
  await page.keyboard.press('KeyI', { delay: 50 });
  s = await run(page, 2);
  check(!s.open, 'I closes the bag', s);
  s = await command(page, `teleport ${s.place[0]} ${s.place[1]}`);
  s = await run(page, 3);
  check(s.letters === 1 && s.reading, 'finds the first letter and shows it', s);
  await heard(page, 'brief_1');
  await run(page, 1);
  await tap(...(await ui()).close);
  await page.waitForFunction(() => window.__voice.paused, null, { timeout: 30000 });
  await command(page, 'respawn');
  await command(page, 'give workbench 1');
  await run(page, 5);
  s = await tap(size.width / 2, size.height * 0.7);
  await run(page, 2);
  s = await run(page, 1);
  check(!s.reading && s.placed === 1 && s.place[0] !== 0, 'the workbench finishes the task, the next bottle appears', s);
  await tap(...(await ui()).quests);
  await run(page, 2);
  await tap(...(await ui()).letter0);
  s = await run(page, 1);
  check(s.reading && s.letters === 1, 'old letters can be read again', s);
  await tap(...(await ui()).close);
  // The ferryman: not there by day, comes up at dusk, greets, and says more after a tap.
  await command(page, 'set story 6');
  s = await run(page, 1);
  // In front of the player, who still looks in the direction of the start.
  await command(page, `teleport ${s.place[0] + 2.8} ${s.place[1] + 4.1}`);
  s = await run(page, 5);
  check(s.talks === 0, 'nobody waits by day', s);
  await command(page, 'set time 20');
  for (let i = 0; i < 6 && !s.talks; i++) s = await run(page, 30);
  check(s.talks === 1, 'the ferryman comes at dusk and greets', s);
  await heard(page, 'faehrmann_1');
  s = await tap(size.width / 2, size.height * 0.3);
  s = await run(page, 1);
  check(s.talks === 2, 'and says more after a tap', s);
  await heard(page, 'faehrmann_2');
}

async function e2eSwim(page) {
  const run_ = (n) => run(page, n);
  await page.focus('#bricks');
  await page.keyboard.press('KeyF', { delay: 50 });
  let s = await run_(45);
  check(s.mode === 'Walk' && s.pos[1] > -1.9 && s.pos[1] < -0.9, `floats in the river (${s.pos[1]})`, s);
  await page.keyboard.down('ShiftLeft');
  s = await run_(20);
  await page.keyboard.up('ShiftLeft');
  check(s.pos[1] < -2.5, `dives (${s.pos[1]})`, s);
  await run_(45);
  // Tab completes "sp" to "spawn " and "b" to "boat "; typed letters must not trigger game keys.
  await page.keyboard.press('/');
  await page.keyboard.type('sp', { delay: 30 });
  await page.keyboard.press('Tab');
  await page.keyboard.type('b', { delay: 30 });
  await page.keyboard.press('Tab');
  s = await run_(2);
  check(s.mode === 'Walk' && s.boat === 0, 'typing in the console does not control the game', s);
  await page.keyboard.press('Enter');
  s = await run_(2);
  check(s.boat === 1, 'the console spawns a boat', s);
  await page.keyboard.press('KeyB', { delay: 50 });
  const start = await run_(2);
  check(start.mode === 'Boat' && start.pos[1] > 0, 'boards the boat from the water', start);
  await page.keyboard.down('KeyW');
  s = await run_(45);
  await page.keyboard.up('KeyW');
  const way = Math.hypot(s.pos[0] - start.pos[0], s.pos[2] - start.pos[2]);
  check(way > 2, `rows (${way.toFixed(1)} m)`, s);
  await page.keyboard.press('KeyE', { delay: 50 });
  const there = await run_(2);
  check(there.world === 1 && there.mode === 'Boat' && Math.hypot(there.pos[0] - s.pos[0], there.pos[2] - s.pos[2]) < 1,
    'crosses to the next world at the same place', there);
  await waitFor(page, 'the other world to be built', (x) => x.chunks.split('/')[0] === x.chunks.split('/')[1]);
  await page.keyboard.press('KeyQ', { delay: 50 });
  s = await run_(2);
  check(s.world === 0, 'and back home', s);
  await page.keyboard.press('KeyB', { delay: 50 });
  s = await run_(2);
  check(s.mode === 'Walk', 'leaves the boat', s);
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
    let errors = 0;
    // Opens the game with these extra parameters and waits until the world is built.
    const open = async (query, [width, height] = [w, h]) => {
      const page = await browser.newPage({ viewport: { width, height }, hasTouch: mode === 'e2e' || /tap/.test(opt.do) });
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
        window.Audio = class extends Audio { constructor(src) { super(src); window.__voice = this; } };
      });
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
      // Longest first, so the three workers finish at about the same time.
      const all = [
        [e2eFight, 'view=player&gfx=221120', [600, 300]],
        [e2eCraft, 'view=player&gfx=221120', [800, 400]],
        [e2eSave, 'view=player&gfx=221120&save'],
        [e2eSwim, `view=player&gfx=221120&cam=${RIVER},0,0`],
        [e2eLive, 'view=player&gfx=221120', [800, 400]],
        [e2eStory, 'view=player&gfx=221120', [800, 400]],
        [e2eBuild, 'view=player&gfx=20002'],
        [e2eMine, 'view=player&gfx=221120'],
        [e2eMove, 'view=player&gfx=221120'],
      ];
      // --only e2eCraft,e2eMine plays just these.
      const parts = all.filter(([part]) => !opt.only || opt.only.split(',').includes(part.name));
      const worker = async () => {
        while (parts.length) {
          const [part, query, size] = parts.shift();
          const page = await open(query, size);
          await part(page, page.load);
          await page.close();
        }
      };
      await Promise.all([worker(), worker(), worker()]);
    } else if (mode === 'shot') {
      const page = await open(opt.query || '');
      // --do 'give wood 9;KeyI;tap 450 300': console commands, keys, taps and
      // 'wait <steps>' before the picture.
      for (const step of (opt.do || '').split(';').filter(Boolean)) {
        if (/^[A-Z]/.test(step)) {
          await page.keyboard.press(step, { delay: 50 });
          await run(page, 1);
        } else if (step.startsWith('wait ')) await run(page, Number(step.slice(5)));
        else if (step.startsWith('tap ')) await (await tapper(page))(...step.split(' ').slice(1).map(Number));
        else await command(page, step);
      }
      const images = await grab(page, Number(opt.at || 1));
      fs.writeFileSync(out, Buffer.from(images.pop().split(',')[1], 'base64'));
    } else {
      // Views render side by side; the frames are encoded in order afterwards.
      const cuts = (opt.cuts || opt.query || '').split(';');
      const perCut = Math.ceil(Number(opt.frames || 90) / cuts.length);
      const frames = [];
      const render = async (n) => {
        const page = await open(cuts[n]);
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
    console.log(mode === 'e2e' ? 'e2e passed' : `wrote ${out}`);
  } finally {
    await browser.close();
    server.close();
    console.log(`total ${((Date.now() - started) / 1000).toFixed(1)} s`);
  }
})().catch((e) => { console.error(e.message); process.exit(1); });
