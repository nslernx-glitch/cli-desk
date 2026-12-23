const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const term = new Terminal({ fontFamily: '"Cascadia Mono", Consolas, monospace', fontSize: 14, theme: { background: '#101214' } });
const fit = new FitAddon.FitAddon();
term.loadAddon(fit);
term.open(document.getElementById('term'));
const status = document.getElementById('status');
let session = 0;

async function start(mode) {
  const id = ++session;
  term.reset();
  fit.fit();
  try {
    await invoke('start', { id, mode, cols: term.cols, rows: term.rows });
  } catch (e) {
    term.writeln(String(e));
  }
  term.focus();
}

term.onData(data => invoke('write', { data }).catch(() => {}));
term.onResize(({ cols, rows }) => invoke('resize', { cols, rows }).catch(() => {}));
new ResizeObserver(() => fit.fit()).observe(document.getElementById('term'));

async function checkUpdate(manual) {
  if (manual) status.textContent = 'Checking…';
  try {
    const version = await invoke('check_update');
    if (!version) { if (manual) status.textContent = 'Up to date'; return; }
    status.textContent = '';
    if (confirm(`Version ${version} is available. Install and restart now?`)) {
      status.textContent = 'Downloading update…';
      await invoke('install_update');
    }
  } catch (e) {
    if (manual) status.textContent = 'Update check failed: ' + e;
  }
}

(async () => {
  await listen('pty-output', ({ payload }) => { if (payload.id === session) term.write(new Uint8Array(payload.data)); });
  await listen('pty-exit', ({ payload }) => { if (payload === session) term.writeln('\r\n[ended — pick a button above]'); });
  for (const b of document.querySelectorAll('[data-mode]')) b.onclick = () => start(b.dataset.mode);
  document.getElementById('update').onclick = () => checkUpdate(true);
  const installed = await invoke('kite_installed');
  document.getElementById('install').hidden = installed;
  if (installed) start('tui');
  else term.writeln('Kite CLI is not installed. Click "Install Kite CLI" to run the official installer from github.com/zerodha/kite-cli.');
  checkUpdate(false);
})();
