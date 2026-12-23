// PrimaPorts — journal de diagnostic : ce que fait l'application et ce qui a échoué, pour comprendre un problème
// après coup. Aucun nom d'appareil, de réseau ni d'utilisateur : seulement des nombres, des durées et des erreurs.
// Il reste sur le PC ; l'utilisateur l'enregistre lui-même depuis le menu « … ».
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');

const MAX_BYTES = 128 * 1024;   // deux fichiers de cette taille au plus : le journal en cours et le précédent
const CLOSED = 'arrêt normal';

/** Noms à ne jamais laisser dans le journal : l'utilisateur, son dossier, le PC. Trois lettres au moins : plus courts, ce serait n'importe quel mot. */
function privateNames() {
  const get = f => { try { return f() || ''; } catch { return ''; } };
  const names = [get(() => os.userInfo().username), get(() => path.win32.basename(os.homedir())), get(() => os.hostname()), process.env.USERNAME, process.env.COMPUTERNAME]
    .filter(n => n && n.length >= 3);
  // Dans une adresse « file:/// », les espaces deviennent %20. Le nom le plus long d'abord : « Jean Dupont » avant « Jean »
  return [...new Set(names.flatMap(n => [n, encodeURI(n)]))].sort((a, b) => b.length - a.length);
}

/** Retire d'une ligne ce qui désigne l'utilisateur, sous toutes les formes que Windows lui donne */
function scrub(line, names = privateNames()) {
  const word = n => new RegExp(`(?<![\\p{L}\\p{N}])${n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\p{L}\\p{N}])`, 'giu');
  const hidden = line
    // « C:\Users\Jean Dupont », « file:///C:/Users/Jean%20Dupont » : jusqu'au premier caractère interdit dans un nom de dossier
    .replace(/([\\/]users[\\/]+)[^\\/:*?"<>|]+/gi, '$1~')
    // Nom court de Windows : « JEANDU~1 »
    .replace(/([\\/])[^\\/:*?"<>|~]{1,6}~\d[^\\/:*?"<>|]*/g, '$1~');
  return names.reduce((t, n) => t.replace(word(n), '~'), hidden);
}

class Log {
  constructor(dir) {
    this.file = path.join(dir, 'diagnostic.log');
    this.old = path.join(dir, 'diagnostic.old.log');
    const last = this.#content(this.file).trimEnd();
    /** La session précédente s'est terminée normalement (sinon : plantage, processus arrêté, extinction de Windows) */
    this.clean = !last || last.endsWith(CLOSED);
  }

  #content(f) { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } }

  /** Ajoute une ligne datée, sans rien qui désigne l'utilisateur */
  write(message) {
    try {
      const line = scrub(String(message).replace(/[\r\n]+/g, ' '));
      try { if (fs.statSync(this.file).size > MAX_BYTES) fs.renameSync(this.file, this.old); } catch { /* pas encore de journal */ }
      fs.appendFileSync(this.file, `${new Date().toISOString()} ${line}\n`, 'utf8');
    } catch { /* disque plein ou protégé : tant pis pour le journal */ }
  }

  stop() { this.write(CLOSED); }
  /** Nettoyé aussi à la lecture : des lignes ont pu être écrites par une version qui masquait moins bien */
  read() {
    const names = privateNames();
    return (this.#content(this.old) + this.#content(this.file)).split('\n').map(l => scrub(l, names)).join('\n');
  }
}

module.exports = { Log, scrub };
