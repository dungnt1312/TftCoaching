// TftCoaching Bridge (Overwolf Electron). Headless: no window.
// Uses the GEP package bundled with ow-electron (no Overwolf client needed, like MetaTFT Standalone)
// to read the local player's own TFT board and forwards it to the desktop app at
// http://127.0.0.1:47811/gep in the same shape the app already understands:
//   info update  -> {"info": {<category>: {<key>: <value>}}}
//   game event   -> {"events": [{"name": <key>, "data": <value>}]}
//
// Riot / Overwolf rules: we never request `augments` (forbidden to display) nor `roster`,
// `match_stats`, `carousel`, `store`, `end_game`. The desktop app also drops opponent boards and
// other players' item benches that arrive inside `board` / `bench`.

const { app } = require('electron');
const fs = require('fs');
const path = require('path');

const BRIDGE_URL = 'http://127.0.0.1:47811/gep';
const FEATURES = ['game_flow', 'summoner_info', 'me', 'match_info', 'board', 'bench'];
const RETRY_MS = 3000;
const RESYNC_MS = 20000;
const LOG_FILE = path.join(__dirname, 'bridge.log');

let gep = null;
let tftGameId = null;
let resyncTimer = null;

function log(...parts) {
  const line = `[${new Date().toISOString()}] ${parts.map((p) => (typeof p === 'string' ? p : JSON.stringify(p))).join(' ')}`;
  console.log(line);
  fs.appendFile(LOG_FILE, line + '\n', () => {});
}

function post(message) {
  fetch(BRIDGE_URL, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(message) }).catch(() => {
    // Desktop app not running: drop; the periodic resync re-sends the full state.
  });
}

function isTft(name) {
  return /teamfight|tft/i.test(name || '');
}

/// Full current state (board, name, round) — sent on start and every RESYNC_MS.
async function postFullState() {
  if (!gep || tftGameId == null) return;
  try {
    const info = await gep.getInfo(tftGameId);
    // getInfo shape: {<category>: {<key>: value}} (possibly wrapped in .info/.res).
    const categories = (info && (info.info || info.res)) || info;
    if (categories && typeof categories === 'object') post({ info: categories });
  } catch (err) {
    log('getInfo failed', String(err));
  }
}

async function setFeatures(gameId) {
  try {
    await gep.setRequiredFeatures(gameId, FEATURES);
    log('features set for', gameId, FEATURES);
    await postFullState();
    clearInterval(resyncTimer);
    resyncTimer = setInterval(postFullState, RESYNC_MS);
  } catch (err) {
    log('setRequiredFeatures failed, retrying', String(err));
    setTimeout(() => tftGameId === gameId && setFeatures(gameId), RETRY_MS);
  }
}

function attachGep(pkg) {
  gep = pkg;
  gep.on('game-detected', (event, gameId, name) => {
    log('game-detected', gameId, name);
    if (!isTft(name)) return;
    event.enable();
    tftGameId = gameId;
    setFeatures(gameId);
  });
  gep.on('elevated-privileges-required', (_e, gameId, name) => {
    log('TFT runs as administrator: run the bridge as administrator too', gameId, name);
  });
  gep.on('new-info-update', (_e, gameId, data) => {
    if (gameId !== tftGameId || !data) return;
    if (process.env.BRIDGE_DEBUG) log('info', data);
    post({ info: { [data.category || data.feature]: { [data.key]: data.value } } });
  });
  gep.on('new-game-event', (_e, gameId, data) => {
    if (gameId !== tftGameId || !data) return;
    if (process.env.BRIDGE_DEBUG) log('event', data);
    post({ events: [{ name: data.key, data: data.value }] });
  });
  gep.on('game-exit', (_e, gameId) => {
    if (gameId !== tftGameId) return;
    log('game-exit', gameId);
    tftGameId = null;
    clearInterval(resyncTimer);
  });
  gep.on('error', (_e, gameId, error) => log('gep error', gameId, error));
}

app.whenReady().then(() => {
  log('bridge started');
  app.overwolf.packages.on('ready', (_e, packageName, version) => {
    log('package ready', packageName, version);
    if (packageName === 'gep') attachGep(app.overwolf.packages.gep);
  });
  app.overwolf.packages.on('failed-to-initialize', (_e, packageName) => log('package failed', packageName));
});

// Headless: keep running without windows.
app.on('window-all-closed', () => {});
