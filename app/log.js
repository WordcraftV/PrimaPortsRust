// PrimaPorts — journal de diagnostic : ce que fait l'application et ce qui a échoué, pour comprendre un problème
// après coup. Aucun nom d'appareil, de réseau ni d'utilisateur : seulement des nombres, des durées et des erreurs.
// Il reste sur le PC ; l'utilisateur l'enregistre lui-même depuis le menu « … ».
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');

const MAX_BYTES = 128 * 1024;   // deux fichiers de cette taille au plus : le journal en cours et le précédent
const CLOSED = 'arrêt normal';

class Log {
  constructor(dir) {
    this.file = path.join(dir, 'diagnostic.log');
    this.old = path.join(dir, 'diagnostic.old.log');
    const last = this.#content(this.file).trimEnd();
    /** La session précédente s'est terminée normalement (sinon : plantage, processus arrêté, extinction de Windows) */
    this.clean = !last || last.endsWith(CLOSED);
  }

  #content(f) { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } }

  /** Ajoute une ligne datée, sans le dossier personnel (il contient le nom de l'utilisateur) */
  write(message) {
    try {
      const home = os.homedir();
      let line = String(message).replace(/[\r\n]+/g, ' ');
      if (home.length > 3) line = line.split(home).join('~');
      try { if (fs.statSync(this.file).size > MAX_BYTES) fs.renameSync(this.file, this.old); } catch { /* pas encore de journal */ }
      fs.appendFileSync(this.file, `${new Date().toISOString()} ${line}\n`, 'utf8');
    } catch { /* disque plein ou protégé : tant pis pour le journal */ }
  }

  stop() { this.write(CLOSED); }
  read() { return this.#content(this.old) + this.#content(this.file); }
}

module.exports = { Log };
