// RustPorts — textes et mise en forme, en français et en anglais.
// Les textes du menu de l'icône et des notifications sont repris dans `crates/core/src/text.rs`.
(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  else root.I18N = factory();
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  // Nom de l'application : « {product} » dans les textes. La version Electron, elle, s'appelle PrimaPorts.
  const PRODUCT = 'RustPorts';

  const STRINGS = {
    fr: {
      locale: 'fr-FR',
      'app.tagline': 'Ports actifs du PC',
      'bar.live': 'En direct', 'bar.liveTitle': 'Mise à jour en temps réel', 'bar.analyzing': 'Analyse du PC…',
      'bar.refresh': 'Réanalyser (F5)', 'bar.more': "Plus d'options", 'bar.themeLight': 'Thème clair', 'bar.themeDark': 'Thème sombre',
      'menu.export': 'Exporter', 'menu.csv': 'Tableur (.csv)', 'menu.json': 'Données (.json)', 'menu.txt': 'Rapport texte (.txt)',
      'menu.copy': 'Copier le rapport', 'menu.login': 'Lancer au démarrage de {os}', 'menu.login@linux': 'Lancer au démarrage du PC', 'menu.login@macos': 'Lancer à l’ouverture de session',
      'menu.customize': 'Personnaliser l’apparence…', 'bar.customize': 'Personnaliser l’apparence',
      'style.title': 'Personnaliser', 'style.subtitle': 'Les changements s’appliquent tout de suite.', 'style.close': 'Fermer',
      'style.presets': 'Styles prêts à l’emploi', 'style.customized': 'Style personnalisé',
      'style.preset.prima': 'Prima', 'style.preset.prima.d': 'Le style d’origine',
      'style.preset.office': 'Bureau', 'style.preset.office.d': 'Bleu sur ardoise, compact',
      'style.preset.neon': 'Néon', 'style.preset.neon.d': 'Noir absolu et couleurs vives',
      'style.preset.retro': 'Rétro', 'style.preset.retro.d': 'Orange, police machine, coins carrés',
      'style.preset.candy': 'Bonbon', 'style.preset.candy.d': 'Rose, emoji, tout en rondeur',
      'style.preset.night': 'Nuit', 'style.preset.night.d': 'Indigo sur ardoise sombre',
      'style.mode': 'Mode', 'style.mode.auto': 'Automatique', 'style.mode.light': 'Clair', 'style.mode.dark': 'Sombre',
      'style.accent': 'Couleur d’accent', 'style.accent.green': 'Vert', 'style.accent.blue': 'Bleu', 'style.accent.indigo': 'Indigo',
      'style.accent.violet': 'Violet', 'style.accent.pink': 'Rose', 'style.accent.red': 'Rouge', 'style.accent.orange': 'Orange',
      'style.accent.teal': 'Turquoise', 'style.accent.custom': 'Couleur libre',
      'style.ambiance': 'Ambiance', 'style.ambiance.paper': 'Papier', 'style.ambiance.paper.d': 'Gris chaud, doux pour les yeux',
      'style.ambiance.neutral': 'Neutre', 'style.ambiance.neutral.d': 'Gris purs', 'style.ambiance.slate': 'Ardoise', 'style.ambiance.slate.d': 'Gris bleuté',
      'style.ambiance.black': 'Noir absolu', 'style.ambiance.black.d': 'Blanc pur ou noir profond (écrans OLED)',
      'style.icons': 'Pack d’icônes', 'style.icons.outline': 'Contour', 'style.icons.outline.d': 'Traits fins, sobre',
      'style.icons.duo': 'Duo', 'style.icons.duo.d': 'Teinté de la couleur d’accent', 'style.icons.color': 'Couleurs',
      'style.icons.color.d': 'Une couleur par type d’appareil', 'style.icons.emoji': 'Emoji', 'style.icons.emoji.d': 'Ludique',
      'style.logo': 'Pack de logo', 'style.logo.hint': 'Utilisé aussi pour l’icône près de l’horloge et dans la barre des tâches.', 'style.logo.hint@macos': 'Utilisé aussi dans le Dock et la barre des menus.',
      'style.logo.classic': 'Classique', 'style.logo.badge': 'Pastille', 'style.logo.outline': 'Contour', 'style.logo.trident': 'Trident USB',
      'style.shape': 'Forme et texte', 'style.corners': 'Coins', 'style.corners.square': 'Carrés', 'style.corners.soft': 'Doux',
      'style.corners.round': 'Arrondis', 'style.corners.pill': 'Très ronds', 'style.density': 'Densité',
      'style.density.comfortable': 'Confortable', 'style.density.compact': 'Compacte', 'style.font': 'Police',
      'style.font.system': 'Système', 'style.font.technical': 'Technique', 'style.font.mono': 'Machine',
      'style.reset': 'Revenir au style d’origine', 'style.done': 'Terminé',
      'menu.diagnostic': 'Fichier de diagnostic (.txt)', 'menu.diagnosticHint': 'À joindre quand vous signalez un problème : journal technique et état du PC, toujours anonyme',
      'diag.title': 'Diagnostic de {product} {version}', 'diag.log': 'JOURNAL', 'diag.snapshot': 'ÉTAT DU PC (ANONYME)', 'diag.none': '(vide)',
      'menu.anonymize': 'Exports anonymes', 'menu.anonymizeHint': 'Retire le nom du PC, les numéros de série, les adresses MAC et Bluetooth, et les noms des téléphones, des appareils Bluetooth, des écrans sans fil, des sorties audio et des volumes',
      'menu.switchLang': 'Switch to English',
      'ports.title': 'Prises du PC', 'ports.used': '{n} prise USB utilisée sur {total}', 'ports.usedMany': '{n} prises USB utilisées sur {total}',
      'ports.none': 'Aucune prise utilisée', 'ports.noneHint': 'Branchez un appareil : sa prise apparaîtra ici.',
      'ports.dpAlt': 'DisplayPort par USB‑C', 'ports.hub': 'Hub USB', 'ports.unknown': 'Appareil USB',
      'bar.lastScan': 'dernière analyse à {time}',
      'ev.scanned': 'Analyse terminée', 'ev.scannedOne': '{n} appareil connecté · {time}', 'ev.scannedMany': '{n} appareils connectés · {time}',
      'port.dp-usb4': 'DisplayPort (USB4 / Thunderbolt)', 'port.usb-display': 'Écran USB (DisplayLink)',
      'info.note.usbc-dp-alt': 'Branché en DisplayPort par cette prise USB‑C (mode alternatif)',
      'info.note.usbc-dp-probable': 'Très probablement branché en DisplayPort par cette prise USB‑C (mode alternatif)',
      'info.note.usbc-usb4': 'DisplayPort transporté par USB4 / Thunderbolt sur cette prise USB‑C',
      'info.supply': 'Alimentation', 'info.supply.usbc-pd': 'Un écran portable sans alimentation tire son courant du PC : {os} ne donne pas cette puissance, mais {product} la mesure sur batterie (bouton ci-dessous). Un écran branché sur secteur ne consomme rien sur le PC, et peut même le recharger par USB‑C : c’est alors visible dans le panneau Alimentation.',
      'info.byHub': 'fournie par le hub, qui a sa propre alimentation',
      'info.portPower': 'Puissance de la prise (max déclaré)',
      'ports.wireless': 'Sans fil', 'ports.many': '{n} appareils', 'ports.toBattery': '{w} W vers la batterie', 'ports.ac': 'Secteur',
      'ports.analog': 'Audio analogique', 'ports.wired': 'Réseau filaire', 'ports.videoOut': 'Sortie vidéo',
      'dev.title': 'Appareils connectés · {n}', 'dev.search': 'Rechercher', 'dev.searchLabel': 'Rechercher un appareil',
      'dev.details': 'Détails de {name}', 'dev.empty': 'Rien de branché', 'dev.emptyHint': 'Branchez un appareil : il apparaîtra ici.',
      'dev.noResult': 'Aucun résultat', 'dev.noResultHint': 'Rien ne correspond à « {q} ».', 'dev.maxPower': 'Puissance maximale déclarée',
      'dev.battery': "Batterie de l'appareil", 'dev.error': 'Analyse impossible',
      'err.collector-timeout': '{os} met trop de temps à répondre ; le collecteur redémarre.',
      'err.collector-stopped': 'Le collecteur s’est arrêté ; il redémarre.',
      'err.collector-unavailable': 'Le collecteur démarre ou redémarre ; réessayez dans quelques secondes.',
      'err.collector-unreadable': 'Réponse illisible du collecteur.',
      'err.collector-tampered': 'Les fichiers de {product} ont été modifiés : analyse bloquée par sécurité. Réinstallez l’application.',
      'power.title': 'Alimentation', 'power.onAC': 'Sur secteur', 'power.charging': 'Sur secteur · en charge', 'power.onBattery': 'Sur batterie',
      'power.drawCap': 'consommés par le PC en ce moment (mesure réelle)', 'power.measuring': 'Mesure en cours…',
      'power.estCap': 'tirés du chargeur en ce moment (estimation)', 'power.liveCap': 'tirés du chargeur en ce moment', 'power.of': 'sur {w} W',
      'power.chargeCap': 'entrent dans la batterie (recharge seule)', 'power.fullCap': 'Batterie pleine : la recharge est au repos.',
      'power.hint': "Pour connaître la consommation du PC, débranchez le chargeur une dizaine de secondes : {product} la mesure et s'en sert ensuite comme estimation sur secteur.",
      'power.noBattery': 'Ce PC n’a pas de batterie : {os} ne peut pas mesurer sa consommation.', 'power.ups': 'Ce PC fixe est sur onduleur : sa consommation ne se mesure que pendant une coupure de courant.', 'power.pc': 'PC ≈ {w} W', 'power.recharge': 'Recharge {w} W', 'power.margin': 'Marge {w} W',
      'power.charger': 'Chargeur', 'power.chargerMax': '{w} W max', 'power.announced': 'annoncés par le chargeur', 'power.edit': 'Modifier', 'power.set': 'Indiquer sa puissance',
      'power.unplugged': 'Débranché', 'power.rechargeRow': 'Recharge batterie', 'power.idle': 'Au repos',
      'power.pcRow': 'PC (estimé)', 'power.pcNow': 'Consommation', 'power.pcLive': 'PC {w} W', 'power.measuredOn': 'mesuré sur batterie, {when}', 'power.measuredNow': 'mesuré à l’instant par le Mac', 'power.notMeasured': 'Pas encore mesuré',
      'power.usbRow': 'Appareils USB (max déclaré)', 'power.battery': 'Batterie', 'power.energy': 'Énergie stockée',
      'power.health': 'Santé', 'power.health.good': 'bonne', 'power.health.fair': 'correcte', 'power.health.poor': 'fatiguée',
      'power.healthOf': 'de la capacité d’origine', 'power.cycles': 'Cycles de charge',
      'power.draining': 'La batterie se vide de {w} W', 'power.fromBattery': 'La batterie en fournit {w} W',
      'power.voltage': 'Tension', 'power.runtime': 'Autonomie estimée', 'power.chargerInput': 'Puissance du chargeur en watts',
      'power.save': 'OK', 'power.cancel': 'Annuler', 'power.range': 'Puissance attendue entre 5 et 300 W.',
      'log.title': 'Activité', 'log.clear': 'Effacer', 'log.empty': 'Branchez ou débranchez un appareil : il apparaîtra ici.', 'log.export': 'Exporter', 'log.search': 'Rechercher dans l’activité', 'log.filter': 'Événements affichés', 'log.all': 'Tout', 'log.noResult': 'Aucun événement ne correspond.',
      'export.logCols': ['Date', 'Événement', 'Appareil', 'Type', 'Prise'], 'log.yesterday': 'hier, {time}', 'log.date': '{date}, {time}',
      'ev.added': 'Branché', 'ev.removed': 'Débranché', 'ev.loose': 'Déconnexions à répétition', 'ev.exported': 'Exporté', 'ev.copied': 'Rapport copié', 'ev.clipboard': 'Presse-papiers',
      'cat.storage': 'Stockage', 'cat.display': 'Écran', 'cat.keyboard': 'Clavier', 'cat.mouse': 'Souris', 'cat.gamepad': 'Manette', 'cat.audio': 'Audio',
      'cat.camera': 'Caméra', 'cat.phone': 'Téléphone', 'cat.network': 'Réseau', 'cat.printer': 'Imprimante', 'cat.power': 'Alimentation',
      'cat.usb': 'Périphérique',
      'name.charger': 'Chargeur secteur', 'name.mains': 'Alimentation secteur', 'name.jackOut': 'Casque ou enceintes', 'name.jackIn': 'Micro', 'name.usbTether': 'Partage de connexion du téléphone (USB)',
      'name.dock': 'Station d’accueil USB‑C', 'name.dockUsb': 'Station d’accueil USB', 'name.dockTb': 'Station d’accueil Thunderbolt',
      'name.adapter': 'Adaptateur multiport USB‑C', 'cat.dock': 'Station d’accueil', 'port.thunderbolt': 'Thunderbolt',
      'info.dock': 'Branché sur', 'info.contents': 'Contenu', 'info.controller': 'Contrôleur USB',
      'info.note.usbc-dock': 'Relié à la station d’accueil (DisplayPort par USB‑C)',
      'info.note.dock-tb': 'Relié à la station d’accueil Thunderbolt',
      'info.note.usbc-or-dock': 'En DisplayPort, sur la station d’accueil ou directement sur le PC : {os} ne dit pas lequel. Indiquez-le dans « Branché sur » ci-dessous, {product} s’en souviendra.',
      'info.note.usbc-which': 'En DisplayPort par une des prises USB‑C du PC (mode alternatif) : {os} ne dit pas laquelle. Indiquez-la dans « Branché sur » ci-dessous, {product} s’en souviendra.',
      'info.note.usbc-dp-known': 'Branché en DisplayPort par cette prise USB‑C (sortie vidéo déjà reconnue)',
      'info.note.usbc-dp-user': 'Branché par cette prise USB‑C (indiqué par vous)',
      'info.note.pc-port': 'Branché sur une prise DisplayPort ou HDMI du PC (indiqué par vous)',
      'info.note.usbc-input': 'L’écran dit recevoir l’image par son entrée USB‑C : il est sans doute branché sur une prise USB‑C du PC. Indiquez laquelle dans « Branché sur » ci-dessous, {product} s’en souviendra.',
      'info.mode': 'Affichage', 'info.input': 'Entrée utilisée par l’écran',
      'info.measured': 'Consommation mesurée', 'info.measuredValue': 'environ {w} W, tirés du PC (mesurée le {date})',
      'out.label': 'Branché sur', 'out.auto': 'Automatique ({product} devine)', 'out.port': 'Directement sur la prise {port}',
      'out.dock': 'La station d’accueil « {name} » ({port})', 'out.portDock': 'Directement sur la prise {port} : la « station » est le hub de l’écran',
      'out.absent': 'Une prise que {os} ne voit plus', 'out.dockGone': 'La station d’accueil de la prise {port} (débranchée)',
      'out.other': 'Une prise DisplayPort ou HDMI du PC',
      'out.help@linux': 'Linux ne dit pas toujours par quelle prise passe l’image. Si celle affichée n’est pas la bonne, indiquez-la une fois : {product} la reconnaîtra ensuite pour tout écran branché au même endroit.', 'out.help@macos': '{os} ne dit pas toujours par quelle prise passe l’image. Si celle affichée n’est pas la bonne, indiquez-la une fois : {product} la reconnaîtra ensuite pour tout écran branché au même endroit.',
      'out.help': '{os} ne dit pas par quelle prise passe l’image : indiquez-la une fois, {product} la reconnaîtra ensuite pour tout écran branché au même endroit.',
      'act.measure': 'Mesurer sa consommation', 'act.remeasure': 'Mesurer à nouveau',
      'me.title': 'Consommation de {name}', 'me.intro': '{os} ne donne pas la puissance qu’un écran tire du PC. {product} la mesure sur batterie : consommation du PC avec l’écran, puis sans. Comptez une minute et demie.',
      'me.step.battery': 'Sur batterie', 'me.step.with': 'Avec l’écran', 'me.step.without': 'Sans l’écran',
      'me.battery': 'Débranchez le chargeur du PC : {os} ne mesure la consommation que sur batterie.',
      'me.replug': 'Branchez l’écran pour commencer.', 'me.settle': 'Mesure dans un instant… Laissez le PC au repos.',
      'me.with': 'Mesure avec l’écran branché… Ne touchez à rien.', 'me.unplug': 'Débranchez maintenant l’écran (laissez le chargeur débranché).',
      'me.without': 'Mesure sans l’écran… Ne touchez à rien.', 'me.pc': 'Le PC consomme {w} W',
      'me.done': 'Votre écran consomme environ {w} W, tirés du PC.', 'me.none': 'L’écran ne tire presque rien du PC : il a sans doute sa propre alimentation.',
      'me.note': 'Mesure indicative : elle comprend le travail de la carte graphique pour cet écran. Vous pouvez rebrancher l’écran et le chargeur.',
      'me.fail': '{os} ne donne pas la consommation de la batterie de ce PC : mesure impossible.', 'me.cancel': 'Annuler', 'me.close': 'Fermer',
      'dock.displays': '{n} écran', 'dock.displaysMany': '{n} écrans', 'dock.devices': '{n} appareil', 'dock.devicesMany': '{n} appareils',
      'dock.empty': 'Rien de branché dessus', 'dock.noPort': 'Prise Thunderbolt du PC',
      'port.magsafe': 'MagSafe', 'port.sd': 'Carte SD', 'name.sdCard': 'Carte SD', 'name.disk': 'Disque externe',
      'name.virtualDisplay': 'Écran sans fil (AirPlay, Sidecar)', 'port.place.left': 'à gauche', 'port.place.right': 'à droite', 'port.place.back': 'à l’arrière',
      'port.place.front': 'à l’avant', 'port.place.top': 'en haut', 'port.place.bottom': 'en bas', 'port.place.middle': 'au milieu', 'port.place.left-back': 'à gauche, vers l’écran', 'port.place.left-front': 'à gauche, vers vous', 'port.place.right-back': 'à droite, vers l’écran',
      'port.place.right-front': 'à droite, vers vous', 'mac.about': 'À propos de {product}', 'mac.settings': 'Réglages…', 'mac.hide': 'Masquer {product}',
      'mac.hideOthers': 'Masquer les autres', 'mac.showAll': 'Tout afficher', 'mac.quit': 'Quitter {product}', 'mac.edit': 'Édition',
      'mac.undo': 'Annuler', 'mac.redo': 'Rétablir', 'mac.cut': 'Couper', 'mac.copy': 'Copier',
      'mac.paste': 'Coller', 'mac.selectAll': 'Tout sélectionner', 'mac.window': 'Fenêtre', 'mac.minimize': 'Placer dans le Dock',
      'mac.zoom': 'Réduire/agrandir', 'mac.fullscreen': 'Plein écran', 'mac.close': 'Fermer', 'mac.misplaced': 'Rangez {product} dans Applications',
      'mac.misplacedBody': 'Glissez {product} dans le dossier Applications, puis ouvrez‑le depuis ce dossier : il pourra se lancer à l’ouverture de session.',
      'mac.notifyBlocked': 'Bloquées par macOS. Autorisez {product} dans Réglages Système → Notifications.',
      'port.n': ' n°{n}', 'port.power': "Prise d'alimentation", 'port.jack': 'Jack 3,5 mm', 'port.ethernet': 'Ethernet (RJ45)',
      'port.ethernet-usb': 'Ethernet (USB)', 'port.wifi': 'Wi‑Fi', 'port.cellular': 'Réseau mobile', 'port.usb-tether': 'Partage de connexion (USB)',
      'port.bluetooth-pan': 'Partage de connexion (Bluetooth)', 'port.wireless-display': 'Écran sans fil', 'port.video': 'Vidéo', 'port.ac': 'Secteur',
      'port.upTo': 'jusqu’à {v}', 'port.atLeast': '{v} ou plus',
      'info.port': 'Prise', 'info.speed': 'Vitesse négociée', 'info.power': 'Puissance demandée', 'info.powerValue': '{w} W max ({ma} mA sous 5 V)',
      'info.selfPowered': 'Alimentation propre (secteur ou batterie)', 'info.battery': 'Batterie', 'info.usbId': 'Identifiant',
      'info.functions': 'Fonctions', 'info.driver': 'Pilote', 'info.state': 'État', 'info.state.ok': 'Fonctionne correctement', 'info.state.blocked': 'Bloqué par le système : appareil non autorisé',
      'info.state.err': 'Erreur {n}', 'info.via': 'Via', 'info.capacity': 'Capacité', 'info.media': 'Type',
      'info.media.removable': 'Amovible', 'info.media.external': 'Disque externe', 'info.media.fixed': 'Fixe', 'info.serial': 'N° série',
      'info.volume': 'Volume {letter}', 'info.volumeValue': '{fs} · {free} libres sur {size} ({used} % utilisé)',
      'info.model': 'Modèle', 'info.diagonal': 'Diagonale', 'info.made': 'Fabriqué', 'info.madeValue': '{year}, semaine {week}',
      'info.note': 'Remarque', 'info.note.usbc-dp': 'Via la prise USB‑C (DisplayPort alternatif) ou un port DisplayPort',
      'info.btAddress': 'Adresse', 'info.audio': 'Audio', 'info.role': 'Rôle', 'info.role.in': 'Entrée (micro)', 'info.role.out': 'Sortie',
      'info.iface': 'Interface', 'info.mac': 'Adresse MAC', 'info.rate': 'Vitesse de la liaison',
      'info.wifi.ask': 'Nom et signal masqués : {os} les réserve aux applications autorisées à utiliser la localisation', 'info.wifi.ask@macos': 'Nom masqué : {os} le réserve aux applications autorisées à utiliser la localisation',
      'info.wifi.denied': 'Nom et signal refusés par {os}. Pour les afficher : Paramètres → Confidentialité et sécurité → Localisation, puis autorisez les applications de bureau', 'info.wifi.denied@macos': 'Nom refusé par {os}. Pour l’afficher : Réglages Système → Confidentialité et sécurité → Service de localisation, puis activez {product}',
      'act.wifi': 'Afficher le nom et le signal', 'act.wifi@macos': 'Afficher le nom', 'act.wifi.hint': '{os} peut vous demander d’autoriser la localisation. {product} ne lit que le réseau Wi‑Fi en cours, jamais votre position.',
      'info.ssid': 'Réseau Wi‑Fi', 'info.signal': 'Signal', 'info.signal.4': 'excellent', 'info.signal.3': 'bon', 'info.signal.2': 'moyen', 'info.signal.1': 'faible',
      'info.wifiGen': 'Norme', 'info.band': 'Bande', 'info.channel': 'Canal', 'info.txRate': 'Vitesse de la liaison (envoi)',
      'net.live': 'Débit en direct', 'net.down': 'Reçu', 'net.up': 'Envoyé', 'net.peak': 'Pointe sur une minute', 'net.wait': 'Mesure du débit…',
      'net.graph': 'Débit reçu et envoyé sur la dernière minute', 'info.charge': 'Recharge de la batterie',
      'info.charge.full': 'Batterie pleine, maintien', 'info.windowsId': 'Identifiant {os}', 'info.windowsId@linux': 'Identifiant interne', 'info.windowsId@macos': 'Identifiant interne',
      'size.units': ['o', 'Ko', 'Mo', 'Go', 'To'],
      'start.former': 'PrimaPorts est encore ouvert. Quittez‑le : clic droit sur son icône près de l’horloge, puis « Quitter ». Cliquez ensuite sur OK : {product} reprendra vos réglages, votre activité et votre schéma du PC.',
      'tray.open': 'Ouvrir {product}', 'tray.refresh': 'Réanalyser', 'tray.eject': 'Éjecter {name}', 'tray.login': 'Lancer au démarrage de {os}', 'tray.login@linux': 'Lancer au démarrage du PC', 'tray.login@macos': 'Lancer à l’ouverture de session', 'tray.quit': 'Quitter',
      'tray.tooltip': '{product} — {n} port actif', 'tray.tooltipMany': '{product} — {n} ports actifs',
      'notif.stillRunning': '{product} reste actif', 'notif.stillRunningBody': 'Il continue de surveiller vos ports depuis la zone de notification.', 'notif.stillRunningBody@macos': 'Il continue de surveiller vos ports depuis la barre des menus, en haut de l’écran.',
      'notif.stillRunningNoTray': 'Il continue de surveiller vos ports. Pour rouvrir sa fenêtre, relancez {product} depuis le menu des applications.',
      'export.report': '{product} — {name}', 'export.generated': 'Généré le {date}', 'export.ports': 'PRISES', 'export.free': 'libre',
      'export.devices': 'APPAREILS CONNECTÉS', 'export.power': 'ALIMENTATION', 'export.batteryAt': 'batterie {p} %',
      'export.recharge': 'Recharge : {w} W', 'export.draw': 'Consommation : {w} W', 'export.health': 'Santé de la batterie : {p} % de la capacité d’origine', 'export.cycles': 'Cycles de charge : {n}', 'export.usb': 'Appareils USB (max déclaré) : {w} W',
      'export.cols': ['Appareil', 'Type', 'Marque', 'Prise', 'Vitesse', 'Puissance (W)', 'Batterie (%)', 'Identifiant'],
      'export.filter.csv': 'Tableur CSV', 'export.filter.json': 'Données JSON', 'export.filter.txt': 'Texte',
      'menu.settings': 'Paramètres…', 'menu.settings@macos': 'Réglages…', 'menu.quit': 'Quitter {product}', 'bar.settings': 'Paramètres', 'bar.settings@macos': 'Réglages',
      'win.minimize': 'Réduire', 'win.maximize': 'Agrandir', 'win.close': 'Fermer ({product} reste près de l’horloge)',
      'tab.appearance': 'Apparence', 'tab.general': 'Paramètres', 'tab.general@macos': 'Réglages',
      'set.notif': 'Notifications', 'set.notify': 'Notifications {os}', 'set.notify@linux': 'Notifications du bureau', 'set.notify.d': 'Quand la fenêtre est cachée ou en arrière-plan.',
      'set.notifyPlug': 'Branchements et débranchements', 'set.notifyAdvice': 'Conseils (appareil ralenti, chargeur trop faible…)',
      'set.muted': 'Appareils silencieux', 'set.muted.none': 'Aucun. Coupez les notifications d’un appareil depuis sa fiche.', 'set.unmute': 'Réactiver',
      'set.advice': 'Conseils', 'set.advice.show': 'Afficher les conseils',
      'set.advice.d': 'Prise, câble ou hub qui ralentit un appareil ; prise qui doit fournir trop de courant ; écran en dessous de sa définition ou de sa fréquence ; chargeur trop faible ; appareil qui se déconnecte sans arrêt.',
      'set.advice.restore': 'Réafficher les conseils masqués ({n})',
      'set.security': 'Sécurité', 'set.keyboard': 'Prévenir quand un nouveau clavier est branché',
      'set.keyboard.d': 'Une clé USB piégée peut se faire passer pour un clavier et taper à votre place. {product} vous prévient, sans rien bloquer.',
      'set.shortcut': 'Raccourci clavier', 'set.shortcut.on': 'Ouvrir {product} depuis n’importe où',
      'set.shortcut.d': 'Le raccourci affiche ou cache la fenêtre, même quand {product} est dans la zone de notification.', 'set.shortcut.d@macos': 'Le raccourci affiche ou cache la fenêtre, même quand {product} est dans la barre des menus.',
      'set.shortcut.none': 'Ce bureau (Wayland) ne laisse pas une application réserver un raccourci. Créez-le dans ses réglages, avec cette commande : {cmd}',
      'set.startup': 'Démarrage',
      'err.shortcut-taken': 'Ce raccourci est déjà utilisé par un autre programme : choisissez-en un autre.',
      'err.eject-unknown': 'Ce disque n’est plus branché.', 'err.invalid-name': 'Nom trop long (60 caractères au plus).',
      'adv.title': 'Conseils', 'adv.dismiss': 'Masquer ce conseil',
      'adv.speed': 'Peut aller plus vite',
      'adv.speed.usb2-port': '{name} fonctionne à {rate} alors qu’il est compatible {cap} : la prise {port} est en USB 2.',
      'adv.speed.hub': '{name} fonctionne à {rate} alors qu’il est compatible {cap} : le hub sur lequel il est branché le ralentit.',
      'adv.speed.dock': '{name} fonctionne à {rate} alors qu’il est compatible {cap} : la station d’accueil le limite. Une prise USB 3 du PC lui ferait gagner du temps.',
      'adv.speed.cable': '{name} fonctionne à {rate} alors qu’il est compatible {cap} : le câble ou l’adaptateur est sans doute en USB 2.',
      'adv.speed.gen1': '{name} fonctionne à {rate} alors qu’il est compatible {cap} : la prise ou le câble le limitent.',
      'adv.speed.unknown': '{name} fonctionne à {rate} alors qu’il est compatible {cap}.',
      'adv.speed.better': 'À brancher plutôt sur la prise {port}.',
      'adv.screen': 'Écran sous-employé',
      'adv.screen.size': '{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À régler dans Paramètres → Système → Affichage.',
      'adv.screen.size@linux': '{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À changer dans les réglages d’affichage du bureau.', 'adv.screen.size@macos': '{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À changer dans Réglages Système → Moniteurs.',
      'adv.screen.hz@linux': '{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À changer dans les réglages d’affichage du bureau.', 'adv.screen.hz@macos': '{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À changer dans Réglages Système → Moniteurs.',
      'adv.screen.hz': '{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À régler dans Paramètres → Système → Affichage → Affichage avancé.',
      'adv.charger': 'Chargeur trop faible',
      'adv.charger.text': 'La batterie se vide d’environ {w} W alors que le PC est branché. Essayez le chargeur d’origine ou un plus puissant, un autre câble ou une autre prise. C’est normal si vous avez limité la charge de la batterie.',
      'adv.loose': 'Déconnexions à répétition',
      'adv.loose.cable': '{name} : {n} déconnexions en dix minutes. Sans doute un faux contact : essayez un autre câble ou une autre prise. Ses notifications sont en pause.',
      'adv.loose.radio': '{name} : {n} déconnexions en dix minutes. Sa pile est peut‑être faible, ou l’appareil trop loin du PC. Ses notifications sont en pause.',
      'adv.loose.charger': '{name} : {n} coupures en dix minutes. Vérifiez que la fiche est bien enfoncée et que le câble n’est pas abîmé. Ses notifications sont en pause.',
      'adv.loose.one': 'Un autre appareil de la même prise fait pareil : le hub ou son câble est sans doute en cause.',
      'adv.loose.many': '{n} autres appareils de la même prise font pareil : le hub ou son câble est sans doute en cause.',
      'adv.keyboard': 'Nouveau clavier',
      'adv.keyboard.text': '{name} se présente comme un clavier et n’avait jamais été branché ici. Il peut donc taper à votre place : si ce n’est ni votre clavier, ni votre souris, ni un récepteur sans fil, débranchez‑le.',
      'adv.power': 'Prise très sollicitée',
      'adv.power.text': 'Les appareils branchés sur {port} demandent jusqu’à {w} W, plus que les {max} W qu’elle garantit. Si l’un d’eux se déconnecte tout seul, utilisez un hub alimenté.',
      'act.rename': 'Renommer', 'act.rename.label': 'Nom de l’appareil', 'act.rename.reset': 'Nom d’origine',
      'act.save': 'OK', 'act.cancel': 'Annuler', 'act.mute': 'Couper les notifications', 'act.unmute': 'Réactiver les notifications',
      'act.eject': 'Éjecter', 'act.ejecting': 'Éjection…', 'dev.muted': 'Notifications coupées', 'info.originalName': 'Nom d’origine', 'info.advice': 'Conseil',
      'ej.ok': 'Peut être débranché', 'ej.okBody': '{name} peut être retiré en toute sécurité.', 'ej.busy': 'Éjection impossible',
      'ej.busyApp': '{app} utilise encore ce disque. Fermez-le puis réessayez.',
      'ej.busyAny': 'Un programme utilise encore ce disque. Fermez les fichiers ouverts puis réessayez.',
      'ej.gone': 'Le disque est déjà débranché.', 'ej.failed': '{os} refuse d’éjecter ce disque pour le moment.',
      'map.list': 'Liste des prises', 'map.map': 'Schéma du PC', 'map.edit': 'Placer', 'map.done': 'Terminé',
      'map.left': 'Gauche', 'map.back': 'Arrière', 'map.right': 'Droite', 'map.front': 'Avant', 'map.unplaced': 'À placer',
      'map.hint': 'Glissez chaque prise sur le côté du PC où elle se trouve. Au clavier : flèches pour choisir le côté, Suppr pour la retirer.',
      'map.empty': 'Placez les prises de votre PC pour les retrouver d’un coup d’œil.', 'map.start': 'Placer les prises',
      'map.free': 'libre', 'map.short.power': 'Secteur', 'map.short.jack': 'Jack', 'map.short.ethernet': 'RJ45', 'map.short.video': 'Vidéo',
      'map.where.left': 'à gauche', 'map.where.back': 'à l’arrière', 'map.where.right': 'à droite', 'map.where.front': 'à l’avant',
    },
    en: {
      locale: 'en-US',
      'app.tagline': 'Active PC ports',
      'bar.live': 'Live', 'bar.liveTitle': 'Real-time updates', 'bar.analyzing': 'Scanning your PC…',
      'bar.refresh': 'Rescan (F5)', 'bar.more': 'More options', 'bar.themeLight': 'Light theme', 'bar.themeDark': 'Dark theme',
      'menu.export': 'Export', 'menu.csv': 'Spreadsheet (.csv)', 'menu.json': 'Data (.json)', 'menu.txt': 'Text report (.txt)',
      'menu.copy': 'Copy report', 'menu.login': 'Start with {os}', 'menu.login@linux': 'Start when I log in', 'menu.login@macos': 'Open at login',
      'menu.customize': 'Customize appearance…', 'bar.customize': 'Customize appearance',
      'style.title': 'Customize', 'style.subtitle': 'Changes apply right away.', 'style.close': 'Close',
      'style.presets': 'Ready-made styles', 'style.customized': 'Custom style',
      'style.preset.prima': 'Prima', 'style.preset.prima.d': 'The original look',
      'style.preset.office': 'Office', 'style.preset.office.d': 'Blue on slate, compact',
      'style.preset.neon': 'Neon', 'style.preset.neon.d': 'Pure black and bright colors',
      'style.preset.retro': 'Retro', 'style.preset.retro.d': 'Orange, typewriter font, square corners',
      'style.preset.candy': 'Candy', 'style.preset.candy.d': 'Pink, emoji, all rounded',
      'style.preset.night': 'Night', 'style.preset.night.d': 'Indigo on dark slate',
      'style.mode': 'Mode', 'style.mode.auto': 'Automatic', 'style.mode.light': 'Light', 'style.mode.dark': 'Dark',
      'style.accent': 'Accent color', 'style.accent.green': 'Green', 'style.accent.blue': 'Blue', 'style.accent.indigo': 'Indigo',
      'style.accent.violet': 'Violet', 'style.accent.pink': 'Pink', 'style.accent.red': 'Red', 'style.accent.orange': 'Orange',
      'style.accent.teal': 'Teal', 'style.accent.custom': 'Any color',
      'style.ambiance': 'Ambiance', 'style.ambiance.paper': 'Paper', 'style.ambiance.paper.d': 'Warm grey, easy on the eyes',
      'style.ambiance.neutral': 'Neutral', 'style.ambiance.neutral.d': 'Pure greys', 'style.ambiance.slate': 'Slate', 'style.ambiance.slate.d': 'Bluish grey',
      'style.ambiance.black': 'Pure black', 'style.ambiance.black.d': 'Pure white or deep black (OLED screens)',
      'style.icons': 'Icon pack', 'style.icons.outline': 'Outline', 'style.icons.outline.d': 'Thin lines, understated',
      'style.icons.duo': 'Duo', 'style.icons.duo.d': 'Tinted with the accent color', 'style.icons.color': 'Colors',
      'style.icons.color.d': 'One color per device type', 'style.icons.emoji': 'Emoji', 'style.icons.emoji.d': 'Playful',
      'style.logo': 'Logo pack', 'style.logo.hint': 'Also used for the tray icon and the taskbar.', 'style.logo.hint@macos': 'Also used in the Dock and the menu bar.',
      'style.logo.classic': 'Classic', 'style.logo.badge': 'Badge', 'style.logo.outline': 'Outline', 'style.logo.trident': 'USB trident',
      'style.shape': 'Shape and text', 'style.corners': 'Corners', 'style.corners.square': 'Square', 'style.corners.soft': 'Soft',
      'style.corners.round': 'Rounded', 'style.corners.pill': 'Extra round', 'style.density': 'Density',
      'style.density.comfortable': 'Comfortable', 'style.density.compact': 'Compact', 'style.font': 'Font',
      'style.font.system': 'System', 'style.font.technical': 'Technical', 'style.font.mono': 'Typewriter',
      'style.reset': 'Back to the original style', 'style.done': 'Done',
      'menu.diagnostic': 'Diagnostic file (.txt)', 'menu.diagnosticHint': 'Attach it when reporting a problem: technical log and state of the PC, always anonymous',
      'diag.title': '{product} {version} diagnostics', 'diag.log': 'LOG', 'diag.snapshot': 'STATE OF THE PC (ANONYMOUS)', 'diag.none': '(empty)',
      'menu.anonymize': 'Anonymous exports', 'menu.anonymizeHint': 'Removes the PC name, serial numbers, MAC and Bluetooth addresses, and the names of phones, Bluetooth devices, wireless displays, audio outputs and volumes',
      'menu.switchLang': 'Passer en français',
      'ports.title': 'PC ports', 'ports.used': '{n} of {total} USB ports in use', 'ports.usedMany': '{n} of {total} USB ports in use',
      'ports.none': 'No port in use', 'ports.noneHint': 'Plug in a device: its port will show up here.',
      'ports.dpAlt': 'DisplayPort over USB‑C', 'ports.hub': 'USB hub', 'ports.unknown': 'USB device',
      'bar.lastScan': 'last scan at {time}',
      'ev.scanned': 'Scan complete', 'ev.scannedOne': '{n} connected device · {time}', 'ev.scannedMany': '{n} connected devices · {time}',
      'port.dp-usb4': 'DisplayPort (USB4 / Thunderbolt)', 'port.usb-display': 'USB display (DisplayLink)',
      'info.note.usbc-dp-alt': 'Connected as DisplayPort through this USB‑C port (alternate mode)',
      'info.note.usbc-dp-probable': 'Most likely connected as DisplayPort through this USB‑C port (alternate mode)',
      'info.note.usbc-usb4': 'DisplayPort carried over USB4 / Thunderbolt on this USB‑C port',
      'info.supply': 'Power', 'info.supply.usbc-pd': 'A portable display with no power supply draws its power from the PC: {os} does not report it, but {product} measures it on battery (button below). A mains-powered display draws nothing from the PC, and may even charge it over USB‑C: this then shows up in the Power panel.',
      'info.byHub': 'supplied by the hub, which has its own power',
      'info.portPower': 'Port power (declared max)',
      'ports.wireless': 'Wireless', 'ports.many': '{n} devices', 'ports.toBattery': '{w} W to the battery', 'ports.ac': 'Mains power',
      'ports.analog': 'Analog audio', 'ports.wired': 'Wired network', 'ports.videoOut': 'Video output',
      'dev.title': 'Connected devices · {n}', 'dev.search': 'Search', 'dev.searchLabel': 'Search for a device',
      'dev.details': '{name} details', 'dev.empty': 'Nothing plugged in', 'dev.emptyHint': 'Plug in a device: it will show up here.',
      'dev.noResult': 'No results', 'dev.noResultHint': 'Nothing matches “{q}”.', 'dev.maxPower': 'Maximum declared power',
      'dev.battery': 'Device battery', 'dev.error': 'Scan failed',
      'err.collector-timeout': '{os} is taking too long to answer; the collector is restarting.',
      'err.collector-stopped': 'The collector stopped; it is restarting.',
      'err.collector-unavailable': 'The collector is starting; try again in a few seconds.',
      'err.collector-unreadable': 'Unreadable answer from the collector.',
      'err.collector-tampered': '{product} files have been modified: scanning is blocked for safety. Please reinstall the app.',
      'power.title': 'Power', 'power.onAC': 'On AC power', 'power.charging': 'On AC power · charging', 'power.onBattery': 'On battery',
      'power.drawCap': 'used by the PC right now (measured)', 'power.measuring': 'Measuring…',
      'power.estCap': 'drawn from the charger right now (estimate)', 'power.liveCap': 'drawn from the charger right now', 'power.of': 'of {w} W',
      'power.chargeCap': 'going into the battery (charging only)', 'power.fullCap': 'Battery full: charging is idle.',
      'power.hint': "To find out how much power your PC uses, unplug the charger for about ten seconds: {product} measures it and then uses it as an estimate on AC power.",
      'power.noBattery': 'This PC has no battery: {os} cannot measure its consumption.', 'power.ups': 'This desktop PC is on a UPS: its consumption can only be measured during a power cut.', 'power.pc': 'PC ≈ {w} W', 'power.recharge': 'Charging {w} W', 'power.margin': 'Headroom {w} W',
      'power.charger': 'Charger', 'power.chargerMax': '{w} W max', 'power.announced': 'announced by the charger', 'power.edit': 'Edit', 'power.set': 'Set its wattage',
      'power.unplugged': 'Unplugged', 'power.rechargeRow': 'Battery charging', 'power.idle': 'Idle',
      'power.pcRow': 'PC (estimated)', 'power.pcNow': 'Consumption', 'power.pcLive': 'PC {w} W', 'power.measuredOn': 'measured on battery, {when}', 'power.measuredNow': 'measured right now by the Mac', 'power.notMeasured': 'Not measured yet',
      'power.usbRow': 'USB devices (declared max)', 'power.battery': 'Battery', 'power.energy': 'Stored energy',
      'power.health': 'Health', 'power.health.good': 'good', 'power.health.fair': 'fair', 'power.health.poor': 'worn',
      'power.healthOf': 'of the original capacity', 'power.cycles': 'Charge cycles',
      'power.draining': 'The battery is losing {w} W', 'power.fromBattery': 'The battery supplies {w} W of it',
      'power.voltage': 'Voltage', 'power.runtime': 'Estimated runtime', 'power.chargerInput': 'Charger wattage',
      'power.save': 'OK', 'power.cancel': 'Cancel', 'power.range': 'Expected between 5 and 300 W.',
      'log.title': 'Activity', 'log.clear': 'Clear', 'log.empty': 'Plug or unplug a device: it will show up here.', 'log.export': 'Export', 'log.search': 'Search the activity', 'log.filter': 'Events shown', 'log.all': 'All', 'log.noResult': 'No matching event.',
      'export.logCols': ['Date', 'Event', 'Device', 'Type', 'Port'], 'log.yesterday': 'yesterday, {time}', 'log.date': '{date}, {time}',
      'ev.added': 'Plugged in', 'ev.removed': 'Unplugged', 'ev.loose': 'Keeps disconnecting', 'ev.exported': 'Exported', 'ev.copied': 'Report copied', 'ev.clipboard': 'Clipboard',
      'cat.storage': 'Storage', 'cat.display': 'Display', 'cat.keyboard': 'Keyboard', 'cat.mouse': 'Mouse', 'cat.gamepad': 'Controller', 'cat.audio': 'Audio',
      'cat.camera': 'Camera', 'cat.phone': 'Phone', 'cat.network': 'Network', 'cat.printer': 'Printer', 'cat.power': 'Power',
      'cat.usb': 'Device',
      'name.charger': 'AC charger', 'name.mains': 'Mains power', 'name.jackOut': 'Headphones or speakers', 'name.jackIn': 'Microphone', 'name.usbTether': 'Phone tethering (USB)',
      'name.dock': 'USB‑C dock', 'name.dockUsb': 'USB dock', 'name.dockTb': 'Thunderbolt dock',
      'name.adapter': 'USB‑C multiport adapter', 'cat.dock': 'Dock', 'port.thunderbolt': 'Thunderbolt',
      'info.dock': 'Plugged into', 'info.contents': 'Contents', 'info.controller': 'USB controller',
      'info.note.usbc-dock': 'Connected through the dock (DisplayPort over USB‑C)',
      'info.note.dock-tb': 'Connected through the Thunderbolt dock',
      'info.note.usbc-or-dock': 'Over DisplayPort, through the dock or straight into the PC: {os} does not say which. Set it in “Plugged into” below and {product} will remember.',
      'info.note.usbc-which': 'Over DisplayPort through one of the PC’s USB‑C ports (alternate mode): {os} does not say which. Set it in “Plugged into” below and {product} will remember.',
      'info.note.usbc-dp-known': 'Connected as DisplayPort through this USB‑C port (video output already recognized)',
      'info.note.usbc-dp-user': 'Connected through this USB‑C port (set by you)',
      'info.note.pc-port': 'Connected to a DisplayPort or HDMI port of the PC (set by you)',
      'info.note.usbc-input': 'The display says it gets its picture from its USB‑C input: it is probably plugged into a USB‑C port of the PC. Set which one in “Plugged into” below and {product} will remember.',
      'info.mode': 'Mode', 'info.input': 'Input used by the display',
      'info.measured': 'Measured consumption', 'info.measuredValue': 'about {w} W, drawn from the PC (measured on {date})',
      'out.label': 'Plugged into', 'out.auto': 'Automatic ({product} guesses)', 'out.port': 'Straight into the {port} port',
      'out.dock': 'The “{name}” dock ({port})', 'out.portDock': 'Straight into the {port} port: the “dock” is the display’s hub',
      'out.absent': 'A port {os} no longer sees', 'out.dockGone': 'The dock on the {port} port (unplugged)',
      'out.other': 'A DisplayPort or HDMI port of the PC',
      'out.help@linux': 'Linux does not always say which port carries the picture. If the one shown is wrong, set it once and {product} will recognize it for any display plugged into the same place.', 'out.help@macos': '{os} does not always say which port carries the picture. If the one shown is wrong, set it once and {product} will recognize it for any display plugged into the same place.',
      'out.help': '{os} does not say which port carries the picture: set it once and {product} will recognize it for any display plugged into the same place.',
      'act.measure': 'Measure its consumption', 'act.remeasure': 'Measure again',
      'me.title': '{name}: consumption', 'me.intro': '{os} does not report the power a display draws from the PC. {product} measures it on battery: the PC’s consumption with the display, then without. It takes about a minute and a half.',
      'me.step.battery': 'On battery', 'me.step.with': 'With the display', 'me.step.without': 'Without the display',
      'me.battery': 'Unplug the PC’s charger: {os} only measures consumption on battery.',
      'me.replug': 'Plug the display in to start.', 'me.settle': 'Measuring in a moment… Leave the PC idle.',
      'me.with': 'Measuring with the display plugged in… Do not touch anything.', 'me.unplug': 'Now unplug the display (keep the charger unplugged).',
      'me.without': 'Measuring without the display… Do not touch anything.', 'me.pc': 'The PC draws {w} W',
      'me.done': 'Your display draws about {w} W from the PC.', 'me.none': 'The display draws almost nothing from the PC: it probably has its own power supply.',
      'me.note': 'Indicative measurement: it includes the graphics work for this display. You can plug the display and the charger back in.',
      'me.fail': '{os} does not report this PC’s battery consumption: no measurement possible.', 'me.cancel': 'Cancel', 'me.close': 'Close',
      'dock.displays': '{n} display', 'dock.displaysMany': '{n} displays', 'dock.devices': '{n} device', 'dock.devicesMany': '{n} devices',
      'dock.empty': 'Nothing plugged in', 'dock.noPort': 'PC Thunderbolt port',
      'port.magsafe': 'MagSafe', 'port.sd': 'SD card', 'name.sdCard': 'SD card', 'name.disk': 'External drive',
      'name.virtualDisplay': 'Wireless display (AirPlay, Sidecar)', 'port.place.left': 'left', 'port.place.right': 'right', 'port.place.back': 'back',
      'port.place.front': 'front', 'port.place.top': 'top', 'port.place.bottom': 'bottom', 'port.place.middle': 'middle', 'port.place.left-back': 'left, near the screen', 'port.place.left-front': 'left, near you', 'port.place.right-back': 'right, near the screen',
      'port.place.right-front': 'right, near you', 'mac.about': 'About {product}', 'mac.settings': 'Settings…', 'mac.hide': 'Hide {product}',
      'mac.hideOthers': 'Hide Others', 'mac.showAll': 'Show All', 'mac.quit': 'Quit {product}', 'mac.edit': 'Edit',
      'mac.undo': 'Undo', 'mac.redo': 'Redo', 'mac.cut': 'Cut', 'mac.copy': 'Copy',
      'mac.paste': 'Paste', 'mac.selectAll': 'Select All', 'mac.window': 'Window', 'mac.minimize': 'Minimize',
      'mac.zoom': 'Zoom', 'mac.fullscreen': 'Full Screen', 'mac.close': 'Close', 'mac.misplaced': 'Move {product} to Applications',
      'mac.misplacedBody': 'Drag {product} to the Applications folder, then open it from there: it will be able to open at login.',
      'mac.notifyBlocked': 'Blocked by macOS. Allow {product} in System Settings → Notifications.',
      'port.n': ' #{n}', 'port.power': 'Power input', 'port.jack': '3.5 mm jack', 'port.ethernet': 'Ethernet (RJ45)',
      'port.ethernet-usb': 'Ethernet (USB)', 'port.wifi': 'Wi‑Fi', 'port.cellular': 'Mobile network', 'port.usb-tether': 'Tethering (USB)',
      'port.bluetooth-pan': 'Tethering (Bluetooth)', 'port.wireless-display': 'Wireless display', 'port.video': 'Video', 'port.ac': 'Mains power',
      'port.upTo': 'up to {v}', 'port.atLeast': '{v} or more',
      'info.port': 'Port', 'info.speed': 'Negotiated speed', 'info.power': 'Requested power', 'info.powerValue': '{w} W max ({ma} mA at 5 V)',
      'info.selfPowered': 'Self-powered (mains or battery)', 'info.battery': 'Battery', 'info.usbId': 'Identifier',
      'info.functions': 'Functions', 'info.driver': 'Driver', 'info.state': 'Status', 'info.state.ok': 'Working properly', 'info.state.blocked': 'Blocked by the system: device not authorized',
      'info.state.err': 'Error {n}', 'info.via': 'Via', 'info.capacity': 'Capacity', 'info.media': 'Type',
      'info.media.removable': 'Removable', 'info.media.external': 'External drive', 'info.media.fixed': 'Fixed', 'info.serial': 'Serial number',
      'info.volume': 'Volume {letter}', 'info.volumeValue': '{fs} · {free} free of {size} ({used}% used)',
      'info.model': 'Model', 'info.diagonal': 'Diagonal', 'info.made': 'Manufactured', 'info.madeValue': '{year}, week {week}',
      'info.note': 'Note', 'info.note.usbc-dp': 'Through the USB‑C port (DisplayPort Alt Mode) or a DisplayPort port',
      'info.btAddress': 'Address', 'info.audio': 'Audio', 'info.role': 'Role', 'info.role.in': 'Input (microphone)', 'info.role.out': 'Output',
      'info.iface': 'Interface', 'info.mac': 'MAC address', 'info.rate': 'Link speed',
      'info.wifi.ask': 'Name and signal hidden: {os} only shares them with apps allowed to use location', 'info.wifi.ask@macos': 'Name hidden: {os} only shares it with apps allowed to use location',
      'info.wifi.denied': 'Name and signal refused by {os}. To show them: Settings → Privacy & security → Location, then let desktop apps access it', 'info.wifi.denied@macos': 'Name refused by {os}. To show it: System Settings → Privacy & Security → Location Services, then turn on {product}',
      'act.wifi': 'Show name and signal', 'act.wifi@macos': 'Show name', 'act.wifi.hint': '{os} may ask you to allow location. {product} only reads the current Wi‑Fi network, never your position.',
      'info.ssid': 'Wi‑Fi network', 'info.signal': 'Signal', 'info.signal.4': 'excellent', 'info.signal.3': 'good', 'info.signal.2': 'fair', 'info.signal.1': 'weak',
      'info.wifiGen': 'Standard', 'info.band': 'Band', 'info.channel': 'Channel', 'info.txRate': 'Link speed (upload)',
      'net.live': 'Live throughput', 'net.down': 'Received', 'net.up': 'Sent', 'net.peak': 'Peak over one minute', 'net.wait': 'Measuring throughput…',
      'net.graph': 'Received and sent throughput over the last minute', 'info.charge': 'Battery charging',
      'info.charge.full': 'Battery full, maintaining', 'info.windowsId': '{os} identifier', 'info.windowsId@linux': 'Internal identifier', 'info.windowsId@macos': 'Internal identifier',
      'size.units': ['B', 'KB', 'MB', 'GB', 'TB'],
      'start.former': 'PrimaPorts is still open. Quit it: right-click its icon next to the clock, then “Quit”. Then click OK: {product} will take over your settings, your activity and your PC map.',
      'tray.open': 'Open {product}', 'tray.refresh': 'Rescan', 'tray.eject': 'Eject {name}', 'tray.login': 'Start with {os}', 'tray.login@linux': 'Start when I log in', 'tray.login@macos': 'Open at login', 'tray.quit': 'Quit',
      'tray.tooltip': '{product} — {n} active port', 'tray.tooltipMany': '{product} — {n} active ports',
      'notif.stillRunning': '{product} is still running', 'notif.stillRunningBody': 'It keeps watching your ports from the notification area.', 'notif.stillRunningBody@macos': 'It keeps watching your ports from the menu bar, at the top of the screen.',
      'notif.stillRunningNoTray': 'It keeps watching your ports. To open its window again, start {product} from the applications menu.',
      'export.report': '{product} — {name}', 'export.generated': 'Generated on {date}', 'export.ports': 'PORTS', 'export.free': 'free',
      'export.devices': 'CONNECTED DEVICES', 'export.power': 'POWER', 'export.batteryAt': 'battery {p}%',
      'export.recharge': 'Charging: {w} W', 'export.draw': 'Consumption: {w} W', 'export.health': 'Battery health: {p}% of the original capacity', 'export.cycles': 'Charge cycles: {n}', 'export.usb': 'USB devices (declared max): {w} W',
      'export.cols': ['Device', 'Type', 'Brand', 'Port', 'Speed', 'Power (W)', 'Battery (%)', 'Identifier'],
      'export.filter.csv': 'CSV spreadsheet', 'export.filter.json': 'JSON data', 'export.filter.txt': 'Text',
      'menu.settings': 'Settings…', 'menu.settings@macos': 'Settings…', 'menu.quit': 'Quit {product}', 'bar.settings': 'Settings', 'bar.settings@macos': 'Settings',
      'win.minimize': 'Minimize', 'win.maximize': 'Maximize', 'win.close': 'Close ({product} stays in the notification area)',
      'tab.appearance': 'Appearance', 'tab.general': 'Settings', 'tab.general@macos': 'Settings',
      'set.notif': 'Notifications', 'set.notify': '{os} notifications', 'set.notify@linux': 'Desktop notifications', 'set.notify.d': 'When the window is hidden or in the background.',
      'set.notifyPlug': 'Plugging and unplugging', 'set.notifyAdvice': 'Tips (slowed-down device, weak charger…)',
      'set.muted': 'Silenced devices', 'set.muted.none': 'None. Silence a device from its details.', 'set.unmute': 'Unsilence',
      'set.advice': 'Tips', 'set.advice.show': 'Show tips',
      'set.advice.d': 'A port, cable or hub slowing a device down; a port asked for too much power; a display below its resolution or refresh rate; a charger that is too weak; a device that keeps disconnecting.',
      'set.advice.restore': 'Show hidden tips again ({n})',
      'set.security': 'Security', 'set.keyboard': 'Warn me when a new keyboard is plugged in',
      'set.keyboard.d': 'A rigged USB stick can pass itself off as a keyboard and type on your behalf. {product} warns you, without blocking anything.',
      'set.shortcut': 'Keyboard shortcut', 'set.shortcut.on': 'Open {product} from anywhere',
      'set.shortcut.d': 'The shortcut shows or hides the window, even when {product} sits in the notification area.', 'set.shortcut.d@macos': 'The shortcut shows or hides the window, even when {product} is in the menu bar.',
      'set.shortcut.none': 'This desktop (Wayland) does not let an application reserve a shortcut. Create one in its settings, with this command: {cmd}',
      'set.startup': 'Startup',
      'err.shortcut-taken': 'This shortcut is already used by another program: pick another one.',
      'err.eject-unknown': 'This drive is no longer plugged in.', 'err.invalid-name': 'Name too long (60 characters max).',
      'adv.title': 'Tips', 'adv.dismiss': 'Hide this tip',
      'adv.speed': 'Could be faster',
      'adv.speed.usb2-port': '{name} runs at {rate} although it supports {cap}: port {port} is USB 2.',
      'adv.speed.hub': '{name} runs at {rate} although it supports {cap}: the hub it is plugged into slows it down.',
      'adv.speed.dock': '{name} runs at {rate} although it supports {cap}: the dock limits it. A USB 3 port on the PC would make it faster.',
      'adv.speed.cable': '{name} runs at {rate} although it supports {cap}: the cable or adapter is probably USB 2.',
      'adv.speed.gen1': '{name} runs at {rate} although it supports {cap}: the port or the cable limits it.',
      'adv.speed.unknown': '{name} runs at {rate} although it supports {cap}.',
      'adv.speed.better': 'Better plug it into port {port}.',
      'adv.screen': 'Display below its best',
      'adv.screen.size': '{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in Settings → System → Display.',
      'adv.screen.size@linux': '{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in the display settings of your desktop.', 'adv.screen.size@macos': '{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in System Settings → Displays.',
      'adv.screen.hz@linux': '{name} runs at {now} although it can reach {best} at this resolution. Change it in the display settings of your desktop.', 'adv.screen.hz@macos': '{name} runs at {now} although it can reach {best} at this resolution. Change it in System Settings → Displays.',
      'adv.screen.hz': '{name} runs at {now} although it can reach {best} at this resolution. Change it in Settings → System → Display → Advanced display.',
      'adv.charger': 'Charger too weak',
      'adv.charger.text': 'The battery is losing about {w} W although the PC is plugged in. Try the original charger or a more powerful one, another cable or another port. This is normal if you have limited the battery charge.',
      'adv.loose': 'Keeps disconnecting',
      'adv.loose.cable': '{name}: {n} disconnections in ten minutes. Probably a loose connection: try another cable or another port. Its notifications are paused.',
      'adv.loose.radio': '{name}: {n} disconnections in ten minutes. Its battery may be low, or the device too far from the PC. Its notifications are paused.',
      'adv.loose.charger': '{name}: {n} power cuts in ten minutes. Check that the plug is pushed all the way in and that the cable is not damaged. Its notifications are paused.',
      'adv.loose.one': 'Another device on the same port does the same: the hub or its cable is probably to blame.',
      'adv.loose.many': '{n} other devices on the same port do the same: the hub or its cable is probably to blame.',
      'adv.keyboard': 'New keyboard',
      'adv.keyboard.text': '{name} shows up as a keyboard and had never been plugged in here. It could type on your behalf: if it is not your keyboard, your mouse or a wireless receiver, unplug it.',
      'adv.power': 'Port under strain',
      'adv.power.text': 'The devices on {port} ask for up to {w} W, more than the {max} W it guarantees. If one of them disconnects by itself, use a powered hub.',
      'act.rename': 'Rename', 'act.rename.label': 'Device name', 'act.rename.reset': 'Original name',
      'act.save': 'OK', 'act.cancel': 'Cancel', 'act.mute': 'Silence notifications', 'act.unmute': 'Unsilence notifications',
      'act.eject': 'Eject', 'act.ejecting': 'Ejecting…', 'dev.muted': 'Notifications silenced', 'info.originalName': 'Original name', 'info.advice': 'Tip',
      'ej.ok': 'Safe to unplug', 'ej.okBody': '{name} can be safely removed.', 'ej.busy': 'Cannot eject',
      'ej.busyApp': '{app} is still using this drive. Close it and try again.',
      'ej.busyAny': 'A program is still using this drive. Close any open files and try again.',
      'ej.gone': 'The drive is already unplugged.', 'ej.failed': '{os} refuses to eject this drive for now.',
      'map.list': 'Port list', 'map.map': 'PC map', 'map.edit': 'Arrange', 'map.done': 'Done',
      'map.left': 'Left', 'map.back': 'Back', 'map.right': 'Right', 'map.front': 'Front', 'map.unplaced': 'To place',
      'map.hint': 'Drag each port to the side of the PC where it is. With the keyboard: arrows pick the side, Delete removes it.',
      'map.empty': 'Place your PC ports to find them at a glance.', 'map.start': 'Place the ports',
      'map.free': 'free', 'map.short.power': 'Power', 'map.short.jack': 'Jack', 'map.short.ethernet': 'RJ45', 'map.short.video': 'Video',
      'map.where.left': 'on the left', 'map.where.back': 'at the back', 'map.where.right': 'on the right', 'map.where.front': 'at the front',
    },
  };

  // Langue effective : réglage explicite, sinon langue du système (français si elle commence par « fr », anglais sinon)
  const resolve = (pref, systemLocale) => (pref === 'fr' || pref === 'en') ? pref : (/^fr/i.test(systemLocale || '') ? 'fr' : 'en');

  /** Textes d'une langue ; `os` : « windows », « linux » ou « macos », dont certains textes dépendent (clés « …@linux ») */
  function create(lang, os = 'windows') {
    const S = STRINGS[lang] || STRINGS.en, fixed = { product: PRODUCT, os: { linux: 'Linux', macos: 'macOS' }[os] || 'Windows' };
    const t = (key, params) => {
      let s = S[`${key}@${os}`] ?? S[key] ?? STRINGS.fr[key] ?? key;
      if (typeof s === 'string' && os === 'macos') s = s.replace(/\bPC\b/g, 'Mac');   // « le PC », « the PC » : la phrase reste juste
      return typeof s === 'string' ? s.replace(/\{(\w+)\}/g, (m, k) => fixed[k] ?? (params ? params[k] ?? '' : m)) : s;
    };
    const num = (n, d = 1) => Number(n).toLocaleString(S.locale, { maximumFractionDigits: d });
    const size = bytes => {
      if (!bytes) return '';
      let v = bytes, i = 0;
      while (v >= 1000 && i < 4) { v /= 1000; i++; }
      return `${Number(v).toLocaleString(S.locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} ${S['size.units'][i]}`;
    };
    const rate = mbps => mbps >= 1000 ? `${num(mbps / 1000)} Gbit/s` : `${num(mbps)} Mbit/s`;
    // Débit mesuré, en bits par seconde : « 850 kbit/s », « 12,4 Mbit/s »
    const bitrate = bps => {
      if (!(bps > 0)) return `0 kbit/s`;
      if (bps < 1e6) return `${num(bps / 1e3, bps < 1e4 ? 1 : 0)} kbit/s`;
      if (bps < 1e9) return `${num(bps / 1e6, bps < 1e8 ? 1 : 0)} Mbit/s`;
      return `${num(bps / 1e9, 2)} Gbit/s`;
    };
    // Santé de la batterie : « 87 % · bonne »
    const health = v => `${v} % · ${t('power.health.' + (v >= 80 ? 'good' : v >= 60 ? 'fair' : 'poor'))}`;
    const signal = v => `${v} % · ${t('info.signal.' + (v >= 80 ? 4 : v >= 60 ? 3 : v >= 40 ? 2 : 1))}`;
    const WIFI_IEEE = { 4: 'n', 5: 'ac', 6: 'ax', 7: 'be' };
    const usbGen = mbps => mbps >= 5000 ? 'USB 3' : mbps >= 480 ? 'USB 2.0' : 'USB 1.1';
    const speed = mbps => `${usbGen(mbps)} · ${rate(mbps)}`;

    // Où se trouve une prise, quand le système le dit (Mac) : « à gauche, vers l’écran »
    const place = p => {
      if (!p.place) return '';
      const say = x => { const key = 'port.place.' + x, text = t(key); return text !== key ? text : ''; };
      return say(p.place) || p.place.split('-').map(say).filter(Boolean).join(', ');   // « back-left » : « à l’arrière, à gauche »
    };
    // Nom d'une prise : « USB‑A 2.0 n°1 », « USB‑C », « HDMI », « Jack 3,5 mm »…
    function portLabel(p) {
      if (!p || !p.type) return '';
      const n = p.n ? t('port.n', { n: p.n }) : '';
      switch (p.type) {
        case 'usb-c': return 'USB‑C' + (place(p) ? ' ' + place(p) : n);
        case 'usb-a': return (p.usb3 ? 'USB‑A 3' : 'USB‑A 2.0') + n;
        case 'usb': return (p.usb3 ? 'USB 3' : 'USB 2.0') + n;   // Linux ne dit pas toujours si c'est une USB‑A ou une USB‑C
        case 'hdmi': return 'HDMI';
        case 'dp': return 'DisplayPort';
        case 'dvi': return 'DVI';
        case 'vga': return 'VGA';
        case 'bluetooth': return 'Bluetooth';
        default: return t('port.' + p.type);
      }
    }
    // Le système ne dit pas si une prise USB 3 va jusqu'à 10 ou 20 Gbit/s : seul un appareil qui y tourne en
    // SuperSpeedPlus le révèle. On annonce donc un minimum plutôt qu'un maximum qui pourrait être faux.
    const portStandard = p => ['magsafe', 'hdmi', 'sd'].includes(p.type) ? portLabel(p) : p.thunderbolt ? 'Thunderbolt / USB4'
      : p.usb3 ? `USB 3 · ${t('port.atLeast', { v: p.seenMbps ? rate(p.seenMbps) : p.ssPlus ? '10 Gbit/s' : '5 Gbit/s' })}`
      : `USB 2.0 · ${t('port.upTo', { v: '480 Mbit/s' })}`;
    // Message lisible pour une erreur du moteur (codes « collector-… »), sinon le message brut
    const error = e => {
      const m = String((e && e.message) || e || '');
      const code = (m.match(/(collector|eject|shortcut|invalid)-[a-z]+/) || [])[0];
      return code ? t('err.' + code) : m;
    };
    const connLabel = c => ({ usb: 'USB', bluetooth: 'Bluetooth', 'bluetooth-le': 'Bluetooth LE', hdmi: 'HDMI', dp: 'DisplayPort', dvi: 'DVI', vga: 'VGA' }[c] || t('port.' + c));
    // Surnom choisi par l'utilisateur, sinon nom traduit (chargeur…) ou nom donné par Windows
    const deviceName = d => d.alias || (d.nameKey ? t('name.' + d.nameKey) : d.name);
    const originalName = d => d.nameKey ? t('name.' + d.nameKey) : d.name;

    /**
     * Conseil lisible : { title, text }.
     * @param {object} a conseil calculé par app/ports.js
     * @param {object} snap instantané (noms des appareils et des prises)
     * @param {(portId: string) => string} [where] emplacement d'une prise sur le PC (« côté droit »), si connu
     */
    function advice(a, snap, where) {
      const port = id => snap.ports.find(p => p.id === id);
      const place = p => p ? portLabel(p) + (where && where(p.id) ? ` (${where(p.id)})` : '') : '';
      if (a.kind === 'power') return { title: t('adv.power'), text: t('adv.power.text', { port: place(port(a.portRef)), w: num(a.watts), max: num(a.budgetW) }) };
      if (a.kind === 'charger') return { title: t('adv.charger'), text: t('adv.charger.text', { w: num(a.watts || 0) }) };
      const d = snap.devices.find(x => x.id === a.deviceId) || a.device;   // appareil absent : le conseil sait le nommer
      if (a.kind === 'keyboard') return { title: t('adv.keyboard'), text: t('adv.keyboard.text', { name: d ? deviceName(d) : '' }) };
      if (a.kind === 'loose') {
        const more = a.others ? ' ' + t(a.others > 1 ? 'adv.loose.many' : 'adv.loose.one', { n: a.others }) : '';
        return { title: t('adv.loose'), text: t('adv.loose.' + a.cause, { name: d ? deviceName(d) : '', n: a.count }) + more };
      }
      if (a.kind === 'screen') return { title: t('adv.screen'), text: t('adv.screen.' + a.cause, { name: d ? deviceName(d) : '', now: a.now, best: a.best }) };
      let text = t('adv.speed.' + a.cause, { name: d ? deviceName(d) : '', rate: rate(a.mbps), cap: rate(a.capableMbps), port: place(port(a.portRef)) });
      if (a.better && port(a.better)) text += ' ' + t('adv.speed.better', { port: place(port(a.better)) });
      return { title: t('adv.speed'), text };
    }
    /** Résultat d'une éjection : { title, text }. Windows dit qui bloque : un programme (veto 3, avec son chemin), un service… */
    function ejected(name, r) {
      if (r.ok) return { title: t('ej.ok'), text: t('ej.okBody', { name }) };
      const app = r.veto === 3 && r.vetoName ? r.vetoName.split(/[\\/]/).pop().replace(/\.exe$/i, '') : '';
      return { title: t('ej.busy'), text: r.code === 13 ? t('ej.gone') : app ? t('ej.busyApp', { app }) : t(r.veto > 0 ? 'ej.busyAny' : 'ej.failed') };
    }
    // Affichage d'un écran : « 2560 × 1440 · 144 Hz »
    const mode = m => `${m.w} × ${m.h}` + (m.hz > 1 ? ` · ${m.hz} Hz` : '');
    const category = c => t('cat.' + c);

    // Lignes de détail d'un appareil : [libellé, valeur, police à chasse fixe ?]
    function infoRows(d, ports, devices) {
      const rows = [];
      if (d.alias) rows.push([t('info.originalName'), originalName(d)]);
      // Station d'accueil : ce qui est branché dessus ; appareil : la station (ou l'écran) qui le porte
      if (devices && d.category === 'dock') {
        const inside = devices.filter(x => x.dock === d.id).map(deviceName);
        rows.push([t('info.contents'), inside.length ? inside.join(' · ') : t('dock.empty')]);
      }
      const host = devices && d.dock ? devices.find(x => x.id === d.dock) : null;
      if (host) rows.push([t('info.dock'), deviceName(host)]);
      const port = ports && d.portRef ? ports.find(p => p.id === d.portRef) : null;
      if (port) rows.push([t('info.port'), `${portLabel(port)} (${port.display === d.id ? t('ports.dpAlt') : portStandard(port)})`]);
      if (port && port.watts && port.deviceId === d.id && port.display !== d.id) rows.push([t('info.portPower'), `${num(port.watts)} W`]);
      if (d.speedMbps) rows.push([d.category === 'network' ? t('info.rate') : t('info.speed'), d.portType && d.portType.startsWith('usb') ? speed(d.speedMbps) : rate(d.speedMbps)]);
      if (d.selfPowered) rows.push([t('info.power'), t('info.selfPowered')]);
      else if (d.watts != null && d.milliamps != null) rows.push([t('info.power'), t('info.powerValue', { w: num(d.watts), ma: d.milliamps }) + (d.poweredByHub ? ' · ' + t('info.byHub') : '')]);
      if (d.battery != null) rows.push([t('info.battery'), `${d.battery} %`]);
      const audio = [];
      for (const [k, v] of d.info || []) {
        switch (k) {
          case 'state': rows.push([t('info.state'), ['ok', 'blocked'].includes(v) ? t('info.state.' + v) : t('info.state.err', { n: v })]); break;
          case 'capacity': rows.push([t('info.capacity'), size(v)]); break;
          case 'media': rows.push([t('info.media'), t('info.media.' + v)]); break;
          case 'volume': rows.push([t('info.volume', { letter: v.letter }), (v.label ? v.label + ' · ' : '') + t('info.volumeValue', {
            fs: v.fs, free: size(v.free), size: size(v.size), used: v.size ? Math.round(100 * (1 - v.free / v.size)) : '?' })]); break;
          case 'diagonal': rows.push([t('info.diagonal'), `${num(v)}"`]); break;
          case 'made': rows.push([t('info.made'), v.week && v.week < 54 ? t('info.madeValue', v) : String(v.year)]); break;
          case 'mode': rows.push([t('info.mode'), mode(v)]); break;
          case 'note': rows.push([t('info.note'), t('info.note.' + v)]); break;
          case 'role': rows.push([t('info.role'), t('info.role.' + v)]); break;
          case 'supply': rows.push([t('info.supply'), t('info.supply.' + v)]); break;
          case 'charge': rows.push([t('info.charge'), v === 'full' ? t('info.charge.full') : `${num(v)} W`]); break;
          case 'audio': audio.push(v); break;
          case 'via': if (!host) rows.push([t('info.via'), String(v)]); break;   // la station suffit
          case 'wifiAccess': rows.push([t('info.ssid'), t('info.wifi.' + v)]); break;
          case 'signal': rows.push([t('info.signal'), signal(v)]); break;
          // Wi‑Fi 6 sur la bande des 6 GHz : « Wi‑Fi 6E »
          case 'wifiGen': rows.push([t('info.wifiGen'), `Wi‑Fi ${v}${v === 6 && (d.info || []).some(([k, b]) => k === 'band' && b === '6') ? 'E' : ''}` + (WIFI_IEEE[v] ? ` (802.11${WIFI_IEEE[v]})` : '')]); break;
          case 'band': rows.push([t('info.band'), `${v === '2.4' ? num(2.4) : v} GHz`]); break;
          case 'txRate': rows.push([t('info.txRate'), rate(v)]); break;
          case 'measured': rows.push([t('info.measured'), t('info.measuredValue', { w: num(v.w), date: v.at ? new Date(v.at).toLocaleDateString(S.locale, { day: 'numeric', month: 'short' }) : '?' })]); break;
          default: rows.push([t('info.' + k), String(v), k === 'mac' || k === 'btAddress']);
        }
      }
      if (audio.length) rows.push([t('info.audio'), audio.join(' · ')]);
      rows.push([t('info.windowsId'), d.id, true]);
      return rows;
    }

    return { lang, os, locale: S.locale, t, num, size, rate, bitrate, signal, speed, health, mode, portLabel, portStandard, connLabel, deviceName, originalName, category, infoRows, advice, ejected, error };
  }

  return { product: PRODUCT, create, resolve, languages: ['fr', 'en'], keys: lang => Object.keys(STRINGS[lang] || {}) };
});
