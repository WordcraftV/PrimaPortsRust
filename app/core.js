// PrimaPorts — moteur : collecte PowerShell, surveillance temps réel, journal et réglages.
'use strict';
const fs = require('fs');
const path = require('path');
const childProcess = require('child_process');
const { EventEmitter } = require('events');
const Ports = require('./ports');
const Alerts = require('./alerts');
const { Log } = require('./log');

// Chemin complet : jamais un « powershell.exe » trouvé dans le dossier courant ou le PATH
const POWERSHELL = path.win32.join(process.env.SystemRoot || process.env.windir || 'C:\\Windows',
  'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe');
const PS = ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File'];
const WEEK = 7 * 24 * 3600e3;
const DRAW_EVERY = 2 * 60e3;          // une mesure de consommation retenue toutes les 2 min au plus
const HISTORY_MAX = 500;
const FLAP_SAVE = 60e3;               // journal d'un appareil instable : écrit une fois par minute au plus, pas à chaque déconnexion
const SLOW = 5000;                    // une collecte plus longue est notée au journal de diagnostic
// Code du collecteur envoyé au worker (lu dans l'archive de l'application, protégée par Electron)
const SOURCES = ['Devices.cs', 'UsbTopology.cs', 'collect.ps1'];
// Seuls ces deux scripts sont lancés depuis le disque : leur copie est comparée à celle de l'archive
const LAUNCHERS = ['worker.ps1', 'watcher.ps1'];
const END = '<<<END>>>';

// Port actif = appareil réellement connecté et externe au PC. Le collecteur ne remonte déjà que ceux-là ;
// ce filtre reste comme garde-fou.
const isActive = d => d.status !== 'paired' && !(d.tags || []).some(t => t === 'internal' || t === 'virtual');
const stripBom = s => s.replace(/^\uFEFF/, '');
const fail = code => Object.assign(new Error(code), { code });

// Préférences modifiables depuis l'interface (valeur par défaut, validation)
const SHORTCUTS = ['CommandOrControl+Alt+P', 'CommandOrControl+Shift+P', 'Alt+Shift+P'];
const PREFS = {
  notify: [true, v => typeof v === 'boolean'],          // notifications Windows
  notifyPlug: [true, v => typeof v === 'boolean'],      // … pour les branchements / débranchements
  notifyAdvice: [true, v => typeof v === 'boolean'],    // … pour les conseils (appareil ralenti, prise trop sollicitée)
  advice: [true, v => typeof v === 'boolean'],          // conseils affichés dans la fenêtre
  wifiDetails: [false, v => typeof v === 'boolean'],    // nom et signal du Wi‑Fi (Windows 11 les lie à la localisation)
  keyboardAlert: [true, v => typeof v === 'boolean'],   // prévenir quand un appareil jamais vu se présente comme un clavier
  shortcut: [null, v => v === null || SHORTCUTS.includes(v)],   // raccourci global : désactivé par défaut
};
const MAX_NAME = 60, MAX_ENTRIES = 500;
const validId = id => typeof id === 'string' && id.length > 0 && id.length <= 512;
const validOutput = k => typeof k === 'string' && /^[0-9a-zA-Z]{1,32}$/.test(k);
const validTarget = to => to === 'other' || (typeof to === 'string' && /^(port|dock):./.test(to) && validId(to));
const MAX_SCREEN_W = 200;
const validWatts = w => typeof w === 'number' && Number.isFinite(w) && w >= 0 && w <= MAX_SCREEN_W;
// Débris de l'ancienne version ou fichier modifié à la main : on ne garde que ce qui est valide
function cleanSettings(s) {
  for (const [k, [def, ok]] of Object.entries(PREFS)) if (!(k in s) || !ok(s[k])) s[k] = def;
  const names = s.names && typeof s.names === 'object' && !Array.isArray(s.names) ? s.names : {};
  s.names = Object.fromEntries(Object.entries(names).filter(([id, n]) => validId(id) && typeof n === 'string' && n.trim() && n.length <= MAX_NAME).slice(0, MAX_ENTRIES));
  for (const k of ['muted', 'dismissed']) s[k] = (Array.isArray(s[k]) ? s[k] : []).filter(validId).slice(0, MAX_ENTRIES);
  // Sorties vidéo → prise (voir app/ports.js) et consommation mesurée des écrans
  const obj = v => v && typeof v === 'object' && !Array.isArray(v) ? v : {};
  s.outputs = Object.fromEntries(Object.entries(obj(s.outputs))
    .filter(([k, o]) => validOutput(k) && o && validTarget(o.to)).map(([k, o]) => [k, { to: o.to, user: o.user === true }]).slice(0, MAX_ENTRIES));
  s.measured = Object.fromEntries(Object.entries(obj(s.measured))
    .filter(([k, m]) => validId(k) && k.length <= 64 && m && validWatts(m.w)).map(([k, m]) => [k, { w: m.w, at: typeof m.at === 'string' ? m.at : '' }]).slice(0, MAX_ENTRIES));
  // Claviers déjà vus (voir app/alerts.js) ; null tant qu'aucune collecte n'a eu lieu
  s.keyboards = s.keyboards && typeof s.keyboards === 'object' && !Array.isArray(s.keyboards)
    ? Object.fromEntries(Object.entries(s.keyboards).filter(([k, n]) => validId(k) && Number.isInteger(n) && n > 0).map(([k, n]) => [k, Math.min(n, 100)]).slice(0, MAX_ENTRIES)) : null;
  return s;
}

// Disque USB que Windows peut éjecter : l'appareil vient du collecteur, jamais de l'interface
const ejectable = d => d.category === 'storage' && typeof d.eject === 'string' && /^USB\\[^\r\n]{1,500}$/i.test(d.eject);

// Contenu d'un fichier de données, s'il est intact (une coupure de courant peut le laisser vide ou rempli de zéros)
function parseFile(file) {
  try { const v = JSON.parse(stripBom(fs.readFileSync(file, 'utf8'))); return v && typeof v === 'object' ? v : undefined; }
  catch { return undefined; }
}

class Core extends EventEmitter {
  /**
   * @param {object} o
   * @param {string} o.collectorDir  sources du collecteur (dans app.asar une fois l'application publiée)
   * @param {string} [o.scriptDir]   copie sur disque de worker.ps1 / watcher.ps1 (resources/collector)
   * @param {string} o.dataDir       journal et réglages
   * @param {Function} [o.spawn]     remplaçable pour les tests
   * @param {number} [o.timeoutMs]   durée maximale d'une collecte
   */
  constructor({ collectorDir, scriptDir = collectorDir, dataDir, spawn = childProcess.spawn, timeoutMs = 30000 }) {
    super();
    this.collectorDir = collectorDir;
    this.scriptDir = scriptDir;
    this.dataDir = dataDir;
    this.spawnProcess = spawn;
    this.timeoutMs = timeoutMs;
    this.historyFile = path.join(dataDir, 'history.json');
    this.settingsFile = path.join(dataDir, 'settings.json');
    fs.mkdirSync(dataDir, { recursive: true });
    this.log = new Log(dataDir);
    this.on('error', e => this.log.write(`erreur : ${(e && e.message) || e}`));
    this.counts = '';           // dernier compte d'appareils et de prises noté au journal

    this.snapshot = null;
    // Journal des versions 1.0 (textes en français) : le chargeur passe au format traduisible
    const history = this.#read(this.historyFile, []);
    this.history = (Array.isArray(history) ? history : []).map(e => e.id === 'POWER:AC' && !e.nameKey
      ? { ...e, nameKey: 'charger', connection: 'ac', port: { type: 'power' } } : e);
    const settings = this.#read(this.settingsFile, {});
    this.settings = cleanSettings({ chargerW: null, draws: [], lang: 'auto', ...(settings && typeof settings === 'object' ? settings : {}) });
    if (!Array.isArray(this.settings.draws)) this.settings.draws = [];
    this.inflight = null;
    this.again = false;
    this.stopped = false;
    this.fatal = null;          // collecteur modifié : on n'exécute plus rien
    this.worker = null;
    this.workerStarts = 0;
    this.watcher = null;
    this.timers = new Set();
    this.writes = new Map();    // fichier → dernière version pas encore écrite
    this.writing = new Set();
    this.wipes = new Set();     // fichiers effacés par l'utilisateur : la copie de secours l'est aussi
    this.windowOpen = true;     // fenêtre fermée, les détails du Wi‑Fi ne sont pas lus
    this.wifiMode = 'allowed';  // dernier réglage envoyé au worker
    this.closed = false;
    this.watch = new Alerts.Watch();
    this.hidden = new Set();    // conseils passagers masqués : jusqu'à la fin de l'épisode, jamais enregistrés
    this.historySaved = 0;      // dernière écriture du journal
    this.leaving = [];          // disques que l'utilisateur vient d'éjecter : il le sait, leur départ n'est pas notifié
  }

  // ---------------------------------------------------------------- fichiers (écriture atomique)
  #read(file, fallback) {
    for (const f of [file, file + '.tmp', file + '.bak']) {
      const v = parseFile(f);
      if (v !== undefined) return v;
    }
    return fallback;
  }

  // Écrit dans un fichier temporaire, attend que le disque l'ait vraiment enregistré, puis le renomme : ni un arrêt
  // brutal ni une coupure de courant ne laissent un JSON tronqué. La version précédente, si elle est intacte, est
  // gardée (.bak) ; un arrêt entre les deux renommages laisse la copie temporaire, complète, qui est relue.
  // Les écritures d'un même fichier sont mises en file ; seule la dernière version compte.
  #write(file, data) {
    if (this.closed) return;
    this.writes.set(file, JSON.stringify(data, null, 1));
    if (this.writing.has(file)) return;
    this.writing.add(file);
    (async () => {
      let json;
      while (!this.closed && (json = this.writes.get(file)) !== undefined) {
        const wipe = this.wipes.has(file);
        try {
          const f = await fs.promises.open(file + '.tmp', 'w');
          try { await f.writeFile(json, 'utf8'); await f.sync().catch(() => {}); } finally { await f.close(); }
          // L'arrêt a déjà tout écrit : ne pas remettre une version plus ancienne
          if (this.closed) { await fs.promises.unlink(file + '.tmp').catch(() => {}); break; }
          this.#swap(file + '.tmp', file, wipe);
        } catch {
          // Renommage refusé (antivirus qui tient le fichier…) : écriture directe
          try { if (!this.closed) await fs.promises.writeFile(file, json, 'utf8'); } catch { /* disque indisponible */ }
        }
        if (this.writes.get(file) === json) this.writes.delete(file);
      }
      this.writing.delete(file);
    })();
  }

  // Met la nouvelle version en place (d'un seul tenant : l'arrêt ne peut pas passer au milieu)
  #swap(tmp, file, wipe) {
    const bak = file + '.bak';
    if (!wipe && parseFile(file) !== undefined) { try { fs.renameSync(file, bak); } catch { /* sans copie de secours */ } }
    fs.renameSync(tmp, file);
    if (wipe) { fs.rmSync(bak, { force: true }); this.wipes.delete(file); }
  }

  // À l'arrêt : la dernière version de chaque fichier est écrite tout de suite (même si une écriture était en cours)
  #flush() {
    this.closed = true;
    for (const [file, json] of this.writes) {
      const tmp = file + '.exit.tmp';
      try { fs.writeFileSync(tmp, json, { encoding: 'utf8', flush: true }); this.#swap(tmp, file, this.wipes.has(file)); }
      catch { try { fs.writeFileSync(file, json, 'utf8'); } catch { /* disque indisponible */ } }
    }
    this.writes.clear();
  }

  #saveHistory() { this.#write(this.historyFile, this.history); }
  #saveSettings() { this.#write(this.settingsFile, this.settings); }

  // ---------------------------------------------------------------- cycle de vie
  start() {
    this.#startWorker();
    this.#startWatcher();
    this.refresh().catch(e => this.emit('error', e));
  }

  stop() {
    this.stopped = true;
    if (this.history[0]?.flap) this.#saveHistory();   // dernier état d'un appareil instable, pas encore écrit
    for (const t of this.timers) clearTimeout(t);
    this.timers.clear();
    for (const p of [this.worker, this.watcher]) {
      try { p?.stdin?.end(); } catch { /* déjà fermé */ }
      try { p?.kill(); } catch { /* déjà arrêté */ }
    }
    this.#flush();
  }

  #later(fn, ms) {
    if (this.stopped) return null;   // plus aucune relance une fois arrêté
    const t = setTimeout(() => { this.timers.delete(t); fn(); }, ms);
    this.timers.add(t);
    return t;
  }

  // ---------------------------------------------------------------- processus PowerShell
  // Vérifie que le script lancé depuis le disque est identique à celui de l'archive de l'application
  #launcher(name) {
    const onDisk = path.join(this.scriptDir, name);
    if (path.resolve(this.scriptDir) !== path.resolve(this.collectorDir)) {
      const a = fs.readFileSync(path.join(this.collectorDir, name));
      const b = fs.readFileSync(onDisk);
      if (!a.equals(b)) throw fail('collector-tampered');
    }
    return onDisk;
  }

  // Lance un processus et rappelle onEnd une seule fois, qu'il se termine ou n'ait jamais démarré
  #spawn(script, onEnd) {
    const p = this.spawnProcess(POWERSHELL, [...PS, this.#launcher(script)], {
      windowsHide: true,
      stdio: ['pipe', 'pipe', 'ignore'],   // stderr jamais lu : ne pas le laisser se remplir
    });
    let ended = false;
    const end = err => { if (!ended) { ended = true; onEnd(err); } };
    p.on('error', end);
    p.on('exit', () => end());
    p.stdin.on('error', () => { /* processus disparu : géré par « exit » */ });
    return p;
  }

  #tamper(e) {
    if (e.code !== 'collector-tampered') return false;
    this.fatal = e;
    this.emit('error', e);
    return true;
  }

  #startWorker(failures = 0) {
    if (this.stopped || this.fatal) return;
    let sources;
    try {
      // Le code est lu ici (archive protégée) puis transmis au worker : PowerShell ne le relit jamais sur disque
      sources = SOURCES.map(f => Buffer.from(stripBom(fs.readFileSync(path.join(this.collectorDir, f), 'utf8')), 'utf8').toString('base64'));
    } catch (e) { this.emit('error', e); return; }

    let w;
    const state = { buf: '', pending: [], ok: false };
    try {
      w = this.#spawn('worker.ps1', err => {
        state.pending.splice(0).forEach(p => { clearTimeout(p.timer); p.reject(fail('collector-stopped')); });
        if (this.worker === w) this.worker = null;
        if (!this.stopped) this.log.write(`collecteur arrêté (${state.ok ? 'il répondait' : "sans avoir répondu"})`);
        if (err) this.emit('error', err);
        // Relance de plus en plus espacée si le collecteur s'arrête sans cesse (1 s, 2 s, 4 s… 30 s max)
        const n = state.ok ? 0 : failures + 1;
        this.#later(() => this.#startWorker(n), Math.min(30000, 1000 * 2 ** Math.max(0, n - 1)));
      });
    } catch (e) {
      if (!this.#tamper(e)) { this.emit('error', e); this.#later(() => this.#startWorker(failures + 1), 5000); }
      return;
    }
    w.state = state;
    this.worker = w;
    w.stdin.write(sources.join('\n') + '\n');
    this.wifiMode = 'allowed';   // réglage de départ du worker
    this.#syncWifi();
    // Après une relance, on n'attend pas le prochain cycle pour rafraîchir l'affichage
    if (this.workerStarts++ > 0) this.refresh().catch(() => {});
    w.stdout.setEncoding('utf8');
    w.stdout.on('data', chunk => {
      state.buf += chunk;
      let i;
      while ((i = state.buf.indexOf(END)) !== -1) {
        const raw = stripBom(state.buf.slice(0, i).trim());
        state.buf = state.buf.slice(i + END.length).replace(/^\r?\n/, '');
        const p = state.pending.shift();
        if (!p) continue;
        clearTimeout(p.timer);
        try { p.resolve(JSON.parse(raw)); state.ok = true; } catch { p.reject(fail('collector-unreadable')); }
      }
    });
  }

  #startWatcher(failures = 0) {
    if (this.stopped || this.fatal) return;
    let w;
    const born = Date.now();
    try {
      w = this.watcher = this.#spawn('watcher.ps1', () => {
        if (this.watcher === w) this.watcher = null;
        const n = Date.now() - born > 60000 ? 0 : failures + 1;
        this.#later(() => this.#startWatcher(n), Math.min(60000, 2000 * 2 ** Math.max(0, n - 1)));
      });
    } catch (e) {
      if (!this.#tamper(e)) this.#later(() => this.#startWatcher(failures + 1), 10000);
      return;
    }
    w.stdout.setEncoding('utf8');
    w.stdout.on('data', d => {
      if (!d.includes('change')) return;
      clearTimeout(this.debounce);
      this.debounce = setTimeout(() => this.refresh().catch(() => {}), 1200);
      // Après un changement d'alimentation, Windows met quelques secondes à mesurer la puissance
      if (d.includes('power')) this.#later(() => this.refresh().catch(() => {}), 8000);
    });
  }

  // Nom et signal du Wi‑Fi : jamais fenêtre fermée ; sinon si Windows l'a déjà autorisé, ou si l'utilisateur l'a demandé
  #syncWifi() {
    const mode = !this.windowOpen ? 'off' : this.settings.wifiDetails ? 'asked' : 'allowed';
    if (mode === this.wifiMode || !this.worker?.stdin?.writable) return false;
    this.wifiMode = mode;
    this.worker.stdin.write('wifi ' + mode + '\n');
    return true;
  }
  setWindowOpen(open) {
    this.windowOpen = !!open;
    if (this.#syncWifi() && open) this.refresh().catch(() => {});
  }

  /** Version portable : déclare PrimaPorts à Windows, qui ignore sinon ses notifications */
  registerNotifications() {
    if (this.worker?.stdin?.writable) this.worker.stdin.write('register\n');
  }

  #collect() { return this.#ask('collect'); }

  // Débit en direct : compteurs de toutes les connexions réseau (l'interface le demande chaque seconde, fenêtre ouverte)
  async netStats() {
    const r = await this.#ask('netstats');
    if (r && r.error) throw new Error(String(r.error));
    return (Array.isArray(r) ? r : []).filter(x => x && typeof x.id === 'string').map(x => ({
      id: x.id, rx: Number(x.rx) || 0, tx: Number(x.tx) || 0, linkMbps: Number(x.linkMbps) || 0,
      ...(Number.isFinite(x.signal) ? { signal: x.signal } : {}),
    }));
  }

  // Envoie une commande au worker ; il répond par un JSON suivi de la ligne de fin, dans l'ordre des demandes
  #ask(line) {
    return new Promise((resolve, reject) => {
      if (this.fatal) return reject(this.fatal);
      const w = this.worker;
      if (!w || w.exitCode != null || w.killed || !w.stdin.writable) return reject(fail('collector-unavailable'));
      const p = { resolve, reject };
      // PowerShell ou WMI bloqué : on abandonne et on relance le collecteur plutôt que d'attendre indéfiniment
      p.timer = setTimeout(() => {
        const i = w.state.pending.indexOf(p);
        if (i !== -1) w.state.pending.splice(i, 1);
        reject(fail('collector-timeout'));
        this.log.write(`« ${line.split(' ')[0]} » sans réponse après ${this.timeoutMs} ms`);
        try { w.kill(); } catch { /* déjà arrêté */ }
      }, this.timeoutMs);
      w.state.pending.push(p);
      w.stdin.write(line + '\n');
    });
  }

  // ---------------------------------------------------------------- instantanés
  refresh() {
    if (this.inflight) { this.again = true; return this.inflight; }
    const t = Date.now();
    this.inflight = this.#collect().then(next => {
      if (!next || typeof next !== 'object') throw fail('collector-unreadable');
      if (next.error) throw new Error(String(next.error));
      next.devices = (Array.isArray(next.devices) ? next.devices : []).filter(isActive);
      next.ports = Array.isArray(next.ports) ? next.ports : [];
      // Au journal : seulement ce qui change, ou une collecte anormalement longue
      const counts = `${next.devices.length} appareils, ${next.ports.length} prises`, took = Date.now() - t;
      if (counts !== this.counts || took > SLOW) { this.log.write(`collecte : ${counts}, ${took} ms`); this.counts = counts; }
      // Écrans USB‑C reliés à leur prise (avec les sorties vidéo déjà connues), puissance par prise, conseils
      Ports.enrich(next, { outputs: this.settings.outputs, measured: this.settings.measured });
      this.#learn(next.learned || []);
      const moved = this.#followMoved(next);
      this.#applyNames(next);
      next.power = this.#enrichPower(next.power || {});
      // Au branchement, Windows annonce le secteur quelques secondes avant que la batterie cesse de se vider : ce premier
      // relevé ne dit rien du chargeur
      if (this.snapshot && !this.snapshot.power?.onAC) next.power.drainW = null;
      const events = this.snapshot ? Core.diff(this.snapshot, next) : [];
      for (const e of events) {
        const i = this.leaving.indexOf(e.id);
        if (i === -1) continue;
        this.leaving.splice(i, 1);
        if (e.type === 'removed') e.quiet = true;
      }
      // Chargeur trop faible, déconnexions à répétition, nouveau clavier
      const { alerts, known } = this.watch.step(next, events, this.settings.keyboards, Date.now());
      delete next.keyboards;   // identifiants complets : pour le moteur seulement
      if (known) { this.settings.keyboards = known; this.#saveSettings(); }
      for (const k of this.hidden) if (!next.advice.some(a => a.key === k)) this.hidden.delete(k);   // épisode terminé
      for (const a of alerts) this.log.write(`alerte : ${a.kind} ${a.cause || ''}`.trim());           // jamais de nom d'appareil
      const rewritten = this.#record(events, alerts, next.generatedAt);
      this.snapshot = next;
      this.emit('snapshot', { snapshot: next, events, alerts, ...(moved ? { prefs: this.prefs } : {}), ...(rewritten ? { history: this.history } : {}) });
      return next;
    }).finally(() => {
      this.inflight = null;
      if (this.again) { this.again = false; this.refresh().catch(() => {}); }
    });
    return this.inflight;
  }

  // Ajoute les événements au journal. Un appareil qui se déconnecte sans arrêt n'y laisse que deux lignes, le constat et
  // son dernier état : sans cela, il chasserait tout le reste. Vrai si le journal a changé autrement que par des ajouts.
  #record(events, alerts, time) {
    const loose = alerts.filter(a => a.kind === 'loose').map(a => events.find(e => e.id === a.deviceId)).filter(Boolean)
      .map(({ flap: _episode, ...e }) => ({ ...e, type: 'loose', time }));
    const lines = [...events, ...loose];
    if (!lines.length) return false;
    const before = this.history.length;
    for (const e of events) if (e.flap) this.history = this.history.filter(h => h.id !== e.id || h.flap !== e.flap);
    const rewritten = loose.length > 0 || this.history.length !== before;
    this.history = lines.concat(this.history).slice(0, HISTORY_MAX);
    const now = Date.now(), since = now - this.historySaved;
    if (!lines.every(e => e.flap) || since < 0 || since >= FLAP_SAVE) { this.#saveHistory(); this.historySaved = now; }
    return rewritten;
  }

  static diff(prev, next) {
    const before = new Map(prev.devices.map(d => [d.id, d]));
    const after = new Map(next.devices.map(d => [d.id, d]));
    // L'événement garde de quoi afficher la prise dans n'importe quelle langue, même après débranchement
    const ports = new Map([...prev.ports, ...next.ports].map(p => [p.id, p]));
    const ev = (type, d) => {
      const p = ports.get(d.portRef);
      return {
        time: next.generatedAt, type, id: d.id, name: d.name, nameKey: d.nameKey, alias: d.alias, category: d.category, connection: d.connection,
        port: p ? { type: p.type, usb3: p.usb3, n: p.n } : d.portType ? { type: d.portType } : null,
        ...(d.dock ? { dock: d.dock } : {}),
      };
    };
    // Wi‑Fi et réseau mobile vont et viennent seuls (veille, changement de réseau) : ce n'est pas un branchement
    const quiet = d => d.connection === 'wifi' || d.connection === 'cellular';
    return [
      ...[...after].filter(([id, d]) => !quiet(d) && !before.has(id)).map(([, d]) => ev('added', d)),
      ...[...before].filter(([id, d]) => !quiet(d) && !after.has(id)).map(([, d]) => ev('removed', d)),
    ];
  }

  // ---------------------------------------------------------------- alimentation
  // Windows ne donne ni la puissance du chargeur (saisie par l'utilisateur) ni la consommation du PC sur
  // secteur : on retient les consommations mesurées sur batterie pour l'estimer.
  #enrichPower(p, record = true) {
    if (p.wear) { Object.assign(p, Alerts.wear(p.wear)); delete p.wear; }   // santé et cycles de la batterie
    const draws = this.settings.draws;
    const last = draws[draws.length - 1];
    if (record && !p.onAC && p.drawW > 0 && (!last || Date.now() - last.at >= DRAW_EVERY)) {
      this.settings.draws = [...draws, { w: p.drawW, at: Date.now() }].slice(-20);
      this.#saveSettings();
    }
    const recent = this.settings.draws.filter(d => Date.now() - d.at < WEEK).map(d => d.w).sort((a, b) => a - b);
    p.chargerW = this.settings.chargerW;
    if (recent.length) {
      p.pcEstimateW = Math.round(recent[Math.floor(recent.length / 2)] * 10) / 10;   // médiane
      p.pcEstimateAt = new Date(this.settings.draws[this.settings.draws.length - 1].at).toISOString();
    }
    return p;
  }

  setChargerW(w) {
    if (w !== null && !(Number.isFinite(w) && w >= 5 && w <= 300)) throw new Error('charger-range');
    this.settings.chargerW = w;
    this.#saveSettings();
    if (this.snapshot) {
      this.snapshot.power = this.#enrichPower(this.snapshot.power, false);
      this.emit('snapshot', { snapshot: this.snapshot, events: [] });
    }
    return w;
  }

  setLang(lang) {
    if (!['auto', 'fr', 'en'].includes(lang)) throw new Error('Unsupported language: ' + lang);
    this.settings.lang = lang;
    this.#saveSettings();
    return lang;
  }

  // ---------------------------------------------------------------- préférences, noms, éjection
  get prefs() {
    const { names, muted } = this.settings, dismissed = [...this.settings.dismissed, ...this.hidden];
    const outputs = Object.fromEntries(Object.entries(this.settings.outputs).filter(([, o]) => o.user).map(([k, o]) => [k, o.to]));
    return { ...Object.fromEntries(Object.keys(PREFS).map(k => [k, this.settings[k]])), names, muted, dismissed, outputs };
  }

  setPref(key, value) {
    if (!Object.hasOwn(PREFS, key) || !PREFS[key][1](value)) throw fail('invalid-pref');
    this.settings[key] = value;
    this.#saveSettings();
    if (key === 'wifiDetails') { this.#syncWifi(); this.refresh().catch(() => {}); }
    return this.prefs;
  }

  // Surnom d'un appareil (texte vide : nom d'origine)
  setName(id, name) {
    if (!validId(id) || typeof name !== 'string') throw fail('invalid-name');
    const n = name.replace(/[\x00-\x1f\x7f]+/g, ' ').trim();
    if (n.length > MAX_NAME) throw fail('invalid-name');
    const names = { ...this.settings.names };
    if (n) names[id] = n; else delete names[id];
    if (Object.keys(names).length > MAX_ENTRIES) throw fail('invalid-name');
    this.settings.names = names;
    this.#saveSettings();
    this.#republish();
    return this.prefs;
  }

  // Mémorise les sorties vidéo reconnues sur un indice sûr (jamais à la place d'un choix de l'utilisateur)
  #learn(learned) {
    let changed = false;
    const outputs = { ...this.settings.outputs };
    for (const [key, to] of learned) {
      if (!validOutput(key) || !validTarget(to)) continue;
      const cur = Object.hasOwn(outputs, key) ? outputs[key] : null;
      if (cur && (cur.user || cur.to === to)) continue;
      if (!cur && Object.keys(outputs).length >= MAX_ENTRIES) continue;
      outputs[key] = { to, user: false };
      changed = true;
    }
    if (changed) { this.settings.outputs = outputs; this.#saveSettings(); }
  }

  // L'utilisateur indique où passe une sortie vidéo (null : laisser PrimaPorts deviner) ; prise d'effet à la collecte suivante
  setOutput(key, to) {
    if (!validOutput(key) || (to != null && !validTarget(to))) throw fail('invalid-output');
    const outputs = { ...this.settings.outputs };
    if (to == null) delete outputs[key];
    else {
      if (!Object.hasOwn(outputs, key) && Object.keys(outputs).length >= MAX_ENTRIES) throw fail('invalid-output');
      outputs[key] = { to, user: true };
    }
    this.settings.outputs = outputs;
    this.#saveSettings();
    this.refresh().catch(() => {});
    return this.prefs;
  }

  // Consommation d'un modèle d'écran mesurée sur batterie (null : l'oublier) ; prise d'effet à la collecte suivante
  setMeasured(model, w) {
    if (!validId(model) || model.length > 64 || (w != null && !validWatts(w))) throw fail('invalid-measure');
    const measured = { ...this.settings.measured };
    if (w == null) delete measured[model];
    else {
      if (!Object.hasOwn(measured, model) && Object.keys(measured).length >= MAX_ENTRIES) throw fail('invalid-measure');
      measured[model] = { w: Math.round(w * 10) / 10, at: new Date().toISOString() };
    }
    this.settings.measured = measured;
    this.#saveSettings();
    this.refresh().catch(() => {});
    return this.prefs;
  }

  // Alimentation à l'instant : l'interface l'appelle chaque seconde pendant la mesure de la consommation d'un écran
  async powerNow() {
    const r = await this.#ask('power');
    if (r && r.error) throw new Error(String(r.error));
    const drawW = Number(r && r.drawW);
    return { onAC: !!(r && r.onAC), hasBattery: !!(r && r.hasBattery), drawW: Number.isFinite(drawW) && drawW > 0 ? Math.round(drawW * 10) / 10 : null };
  }

  #toggle(list, id, on) {
    if (!validId(id)) throw fail('invalid-id');
    const set = new Set(this.settings[list]);
    on ? set.add(id) : set.delete(id);
    if (set.size > MAX_ENTRIES) throw fail('invalid-id');
    this.settings[list] = [...set];
    this.#saveSettings();
    return this.prefs;
  }
  setMuted(id, on) { return this.#toggle('muted', id, !!on); }        // plus de notification pour cet appareil
  // Conseil masqué. Un constat passager (déconnexions, nouveau clavier) ne l'est que pour cette fois.
  dismissAdvice(key) {
    if (!/^(loose|keyboard):/.test(key)) return this.#toggle('dismissed', key, true);
    if (this.snapshot?.advice?.some(a => a.key === key)) this.hidden.add(key);
    return this.prefs;
  }
  restoreAdvice() { this.hidden.clear(); this.settings.dismissed = []; this.#saveSettings(); return this.prefs; }
  /** Conseil affiché : réglage correspondant actif, conseil pas masqué */
  shown(a) {
    return (a.kind === 'keyboard' ? this.settings.keyboardAlert : this.settings.advice) && !this.settings.dismissed.includes(a.key) && !this.hidden.has(a.key);
  }

  // Appareil sans numéro de série branché sur une autre prise : son surnom et son silence le suivent. Seulement sans
  // ambiguïté : un seul appareil de ce modèle branché, encore inconnu à cette place, et un seul réglage pour ce modèle.
  #followMoved(snap) {
    const present = new Map();
    for (const d of snap.devices) {
      const m = Alerts.unserializedModel(d.id);
      if (m) present.set(m, [...(present.get(m) || []), d.id]);
    }
    const former = (keys, model, id) => {
      const same = keys.filter(k => Alerts.unserializedModel(k) === model);
      return same.length === 1 && same[0] !== id ? same[0] : null;
    };
    let moved = false;
    for (const [model, ids] of present) {
      if (ids.length !== 1) continue;
      const id = ids[0];
      const named = former(Object.keys(this.settings.names), model, id);
      if (named) {
        const { [named]: name, ...names } = this.settings.names;
        this.settings.names = { ...names, [id]: name };
        moved = true;
      }
      const muted = former(this.settings.muted, model, id);
      if (muted) { this.settings.muted = [...this.settings.muted.filter(x => x !== muted), id]; moved = true; }
    }
    if (moved) this.#saveSettings();
    return moved;
  }

  #applyNames(snap) {
    for (const d of snap.devices) {
      if (this.settings.names[d.id]) d.alias = this.settings.names[d.id]; else delete d.alias;
    }
  }
  #republish() {
    if (!this.snapshot) return;
    this.#applyNames(this.snapshot);
    this.emit('snapshot', { snapshot: this.snapshot, events: [] });
  }

  /**
   * Disques à proposer dans le menu de l'icône, avec leurs lettres (« E: ») : un seul par appareil USB (un lecteur de cartes
   * en montre plusieurs, éjectés ensemble).
   */
  drives() {
    const out = new Map();
    for (const d of (this.snapshot?.devices || []).filter(ejectable)) {
      const letters = (d.info || []).filter(([k, v]) => k === 'volume' && v?.letter).map(([, v]) => v.letter);
      if (out.has(d.eject)) out.get(d.eject).letters.push(...letters);
      else out.set(d.eject, { device: d, letters });
    }
    return [...out.values()];
  }

  /**
   * Éjecte un disque USB de l'instantané courant. L'interface ne donne que l'identifiant de l'appareil :
   * l'appareil USB réellement éjecté vient du collecteur, jamais d'ailleurs.
   * @returns {{ ok: boolean, code: number, veto: number, vetoName: string }}
   */
  async eject(id) {
    const d = this.snapshot?.devices.find(x => x.id === id);
    if (!d || !ejectable(d)) throw fail('eject-unknown');
    const r = await this.#ask('eject ' + Buffer.from(d.eject, 'utf8').toString('base64'));
    if (!r || typeof r !== 'object' || r.error) throw fail('collector-unreadable');
    // Le disque disparaît : on n'attend pas l'événement Windows pour mettre l'affichage à jour
    this.log.write(`éjection : code ${Number(r.code)}, refus ${Number(r.veto) || 0}`);
    if (r.code === 0) {
      this.leaving.push(...(this.snapshot?.devices || []).filter(x => x.eject === d.eject).map(x => x.id));   // une autre éjection attend peut-être la même collecte
      this.#later(() => this.refresh().catch(() => {}), 600);
    }
    return { ok: r.code === 0, code: Number(r.code), veto: Number(r.veto) || 0, vetoName: String(r.vetoName || '') };
  }

  clearHistory() {
    this.history = [];
    this.wipes.add(this.historyFile);
    this.#saveHistory();
    return [];
  }
}

module.exports = { Core, POWERSHELL, SHORTCUTS };
