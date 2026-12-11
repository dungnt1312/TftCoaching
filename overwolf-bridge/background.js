// TftCoaching Bridge — Overwolf background page.
// Subscribes to TFT game events (GEP, game id 28164) and forwards the local player's own board,
// bench, items, level and round to the desktop app at http://127.0.0.1:47811/gep.
//
// Riot / Overwolf rules: we do NOT request `augments` (forbidden to display) nor `roster`,
// `match_stats`, `carousel` or `store`. The desktop app also drops opponent boards and other
// players' item benches that arrive inside the `board` / `bench` features.

const BRIDGE_URL = 'http://127.0.0.1:47811/gep';
const TFT_CLASS_ID = 28164;
const FEATURES = ['game_flow', 'summoner_info', 'me', 'match_info', 'board', 'bench'];
const RETRY_MS = 2000;
/// Full-state resend while TFT runs, so a desktop app (re)started mid-match catches up.
const RESYNC_MS = 20000;

let featuresSet = false;
let retryTimer = null;
let resyncTimer = null;

function post(message) {
  fetch(BRIDGE_URL, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(message),
  }).catch(() => {
    // Desktop app not running: drop the update, the next one will carry the full state again.
  });
}

function isTft(gameInfo) {
  return !!gameInfo && Math.floor(gameInfo.id / 10) === TFT_CLASS_ID;
}

function postFullState() {
  overwolf.games.events.getInfo((info) => {
    if (info && info.success && info.res) post({ info: info.res });
  });
}

function stopTimers() {
  clearTimeout(retryTimer);
  clearInterval(resyncTimer);
  retryTimer = null;
  resyncTimer = null;
}

// GEP refuses features until the game is fully up: retry (one timer at a time) until it accepts.
function setFeatures() {
  clearTimeout(retryTimer);
  retryTimer = null;
  overwolf.games.events.setRequiredFeatures(FEATURES, (result) => {
    if (!result.success) {
      featuresSet = false;
      retryTimer = setTimeout(setFeatures, RETRY_MS);
      return;
    }
    featuresSet = true;
    console.log('GEP features set:', result.supportedFeatures);
    postFullState();
    clearInterval(resyncTimer);
    resyncTimer = setInterval(postFullState, RESYNC_MS);
  });
}

overwolf.games.events.onInfoUpdates2.addListener((update) => {
  if (update && update.info) post({ info: update.info });
});

overwolf.games.events.onNewEvents.addListener((batch) => {
  if (batch && batch.events) post({ events: batch.events });
});

overwolf.games.onGameInfoUpdated.addListener((event) => {
  if (!event || !isTft(event.gameInfo)) return;
  if (!event.gameInfo.isRunning) {
    featuresSet = false;
    stopTimers();
    return;
  }
  if (event.runningChanged || event.gameChanged || (!featuresSet && !retryTimer)) setFeatures();
});

overwolf.games.getRunningGameInfo((gameInfo) => {
  if (isTft(gameInfo) && gameInfo.isRunning) setFeatures();
});
