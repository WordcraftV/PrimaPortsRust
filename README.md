<div align="center">

<img src="build/icon.png" alt="" width="96">

# RustPorts

**Ce qui est branché sur votre PC, sur quelle prise, et ce que ça consomme. En temps réel.**

**Français** · [English](README.en.md)

Basé sur [PrimaPorts](https://github.com/SkyFrostYT/PrimaPorts), de [SkyFrostYT](https://github.com/SkyFrostYT)

[![Version](https://img.shields.io/github/package-json/v/WordcraftV/PrimaPortsRust/RustMain?label=version&color=16a35a)](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4)
![Linux](https://img.shields.io/badge/Linux-.deb%20%2F%20.rpm-333333)
![macOS](https://img.shields.io/badge/macOS-13%20et%20suivants-555555)

### [⬇ Télécharger RustPorts pour Windows, Linux ou Mac](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img src="docs/screenshot-light.png" alt="Fenêtre de RustPorts : prises utilisées, appareils connectés, alimentation et activité">
</picture>

## Pourquoi RustPorts ?

Votre ordinateur sait parfaitement ce qui est branché dessus, mais l'information est éparpillée
dans le Gestionnaire de périphériques, les paramètres Bluetooth et ceux de l'alimentation.
RustPorts rassemble tout dans une seule fenêtre claire : un coup d'œil suffit pour savoir **quelle
prise est utilisée, par quoi, à quelle vitesse et avec quelle puissance**.

RustPorts est PrimaPorts réécrit en Rust : les mêmes fonctions, avec beaucoup moins de mémoire et de calcul, sous Windows,
sous Linux et sur Mac. La version d'origine, construite avec Electron et réservée à Windows, garde le nom de PrimaPorts.

## Fonctionnalités

- **Prises du PC** : chaque prise occupée (USB‑A, USB‑C, HDMI, DisplayPort, jack, Ethernet, Bluetooth, alimentation) avec l'appareil qui y est branché.
- **Réseau en direct** : toutes les connexions (Ethernet, Wi‑Fi, 4G/5G, partage de connexion d'un téléphone en USB ou Bluetooth) avec leur débit reçu et envoyé, mis à jour chaque seconde (toutes les 3 secondes en arrière-plan), et un graphique de la dernière minute dans leur fiche. Pour le Wi‑Fi : nom du réseau, signal, norme (Wi‑Fi 5, 6, 6E, 7), bande et canal.
- **Stations d'accueil** : un dock USB‑C (Lenovo, Dell, HP, générique…), USB (DisplayLink) ou Thunderbolt apparaît comme un seul appareil, avec ses écrans, son Ethernet et ce qui est branché dessus rangés en dessous. Une seule notification quand on le branche ou le débranche.
- **Appareils connectés** : souris, claviers, clés USB et disques, écrans, casques, téléphones… avec la prise exacte, la vitesse négociée (12 Mbit/s, 480 Mbit/s, 5 Gbit/s…) et la puissance que chaque appareil USB demande.
- **Écrans** : définition, fréquence, entrée utilisée, prise qui le porte et consommation mesurée sur batterie.
- **Conseils** : RustPorts signale un appareil qui tourne moins vite qu'il ne le pourrait (SSD sur une prise USB 2, hub ou câble trop lent) en proposant une prise libre plus rapide, une prise qui doit fournir plus de courant qu'elle n'en garantit (hub non alimenté chargé de disques), un écran réglé en dessous de sa définition ou de sa fréquence, un chargeur trop faible (la batterie se vide alors que le PC est branché) et un appareil qui se déconnecte sans arrêt (faux contact, câble abîmé, pile faible) : un seul conseil, au lieu d'une pluie de notifications.
- **Nouveau clavier** : une clé USB piégée peut se faire passer pour un clavier et taper à votre place. RustPorts prévient quand un appareil jamais vu sur ce PC se présente comme un clavier, sans rien bloquer.
- **Schéma du PC** : placez une fois chaque prise sur le côté du PC où elle se trouve (glisser-déposer ou clavier) ; les prises libres et occupées se repèrent d'un coup d'œil, et les conseils disent « à droite », « à l'arrière »… Sur un Mac récent, les prises USB‑C se placent toutes seules.
- **Vos appareils** : renommez-les (« Disque photos »), coupez les notifications d'un appareil bavard, éjectez un disque USB en toute sécurité depuis sa fiche ou d'un clic droit sur l'icône de RustPorts (RustPorts dit quel programme bloque, le cas échéant).
- **Bluetooth** : seuls les appareils réellement connectés apparaissent, avec leur niveau de batterie quand ils le communiquent.
- **Alimentation** : puissance tirée du chargeur, recharge de la batterie, consommation du PC mesurée sur batterie, capacité, tension, santé (ce qu'il reste de la capacité d'origine) et cycles de charge de la batterie.
- **Temps réel** : un appareil apparaît dès qu'on le branche et disparaît dès qu'on le retire. Le journal d'activité garde la trace de chaque branchement, avec recherche, filtre et export.
- **Discret** : fermer la fenêtre la range près de l'horloge. RustPorts continue de veiller et envoie une notification à chaque branchement.
- **À votre style** : six styles prêts à l'emploi (Prima, Bureau, Néon, Rétro, Bonbon, Nuit) ou un réglage fin : mode clair, sombre ou automatique, 8 couleurs d'accent ou une couleur libre, 4 ambiances, 4 packs d'icônes (Contour, Duo, Couleurs, Emoji), 4 logos (aussi pour l'icône près de l'horloge), coins, densité et police.
- **Bilingue** : interface en français et en anglais, selon la langue du système ou au choix.
- **Ultra léger** : écrit en Rust. Une analyse prend quelques dizaines de millisecondes, rien ne tourne entre deux branchements (c'est le système qui prévient RustPorts) et, fenêtre fermée, il ne reste qu'un petit programme près de l'horloge : quelques mégaoctets sous Windows, une trentaine sous Linux.
- **Pratique** : raccourci global pour ouvrir RustPorts de n'importe où (désactivé par défaut), lancement au démarrage du PC, export en CSV, JSON ou texte, recherche rapide (`Ctrl K`), thème clair ou sombre, interface qui s'adapte à la taille de l'écran.

<div align="center">
  <img src="docs/screenshot-details.png" alt="Détail d'un appareil : prise utilisée, vitesse négociée et puissance demandée" width="88%">
  <br><sub>Le détail d'un appareil : prise, vitesse, puissance, identifiants.</sub>
</div>

<div align="center">
  <img src="docs/screenshot-customize.png" alt="Panneau Personnaliser : styles prêts à l'emploi, mode, couleur d'accent, ambiance" width="60%">
  <br><sub>Le panneau « Personnaliser » : styles prêts à l'emploi, couleurs, packs d'icônes et de logo.</sub>
</div>

## Installation sous Windows

1. Téléchargez la [dernière version](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true) (pas encore publiée : en attendant, les mêmes fichiers sont en bas de la [dernière construction réussie](https://github.com/WordcraftV/PrimaPortsRust/actions/workflows/ci.yml?query=branch%3ARustMain+is%3Asuccess), avec un compte GitHub) :
   - **`RustPorts-Setup-x.y.z.exe`** : installeur, avec raccourcis sur le Bureau et dans le menu Démarrer (recommandé) ;
   - **`RustPorts-x.y.z-portable.exe`** : version sans installation, à lancer directement.
2. Lancez le fichier. L'exécutable n'étant pas signé numériquement, Windows SmartScreen peut afficher
   « Windows a protégé votre ordinateur » : cliquez sur **Informations complémentaires**, puis **Exécuter quand même**.

**Configuration requise :** Windows 10 ou 11, 64 bits. Aucun droit administrateur n'est nécessaire.
RustPorts affiche son interface avec WebView2, déjà présent sur Windows 10 et 11 à jour (l'installeur l'ajoute si besoin).

**Vous aviez PrimaPorts ?** Lancez RustPorts une fois, puis désinstallez l'ancienne version si vous voulez (*Paramètres* → *Applications*).
- **PrimaPorts 2.x** : c'est RustPorts, sous son ancien nom. Quittez-le d'abord (clic droit sur son icône → *Quitter*). Tout est repris : réglages, surnoms, activité, apparence, schéma du PC et démarrage avec Windows.
- **PrimaPorts 1.x** (Electron) : le journal, les réglages, les surnoms et la puissance du chargeur sont repris ; l'apparence et le schéma du PC sont à refaire une fois. Les deux applications peuvent rester installées.

## Installation sous Linux

1. Téléchargez le paquet de votre système dans la [dernière version](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true) (pas encore publiée : en attendant, fichier « RustPorts-linux » en bas de la [dernière construction réussie](https://github.com/WordcraftV/PrimaPortsRust/actions/workflows/ci.yml?query=branch%3ARustMain+is%3Asuccess), avec un compte GitHub) :
   - **`RustPorts-x.y.z-amd64.deb`** : Ubuntu 22.04 et suivants, Linux Mint 21 et suivants, Debian 12 et suivants ;
   - **`RustPorts-x.y.z-x86_64.rpm`** : Fedora.
2. Installez-le d'un double-clic, ou dans un terminal, depuis le dossier de téléchargement :

```bash
sudo apt install ./RustPorts-*.deb
```

```bash
sudo dnf install ./RustPorts-*.rpm
```

**Configuration requise :** PC 64 bits (x86). RustPorts affiche son interface avec WebKitGTK, que le paquet installe si besoin. Aucun droit administrateur n'est nécessaire pour l'utiliser.

**Pas d'icône près de l'horloge ?** GNOME n'en affiche qu'avec l'extension *AppIndicator* (déjà active sur Ubuntu ; sur Fedora : `sudo dnf install gnome-shell-extension-appindicator`, puis activez-la dans *Extensions* après avoir rouvert votre session). Sans elle, RustPorts fonctionne quand même : relancez-le depuis le menu des applications pour rouvrir sa fenêtre, et quittez-le par le menu **…**.

**Désinstaller :** `sudo apt remove rust-ports` ou `sudo dnf remove rust-ports`. Pour effacer aussi vos réglages, supprimez `~/.config/RustPorts` et `~/.local/share/io.github.wordcraftv.rustports`.

<div align="center">
  <img src="docs/screenshot-linux.png" alt="RustPorts dans GNOME : prises, appareils, alimentation, et l'icône près de l'horloge" width="88%">
  <br><sub>RustPorts dans GNOME, le bureau d'Ubuntu (appareils d'exemple).</sub>
</div>

## Installation sur Mac

1. Téléchargez **`RustPorts-x.y.z.dmg`** dans la [dernière version](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true) (pas encore publiée : en attendant, fichier « RustPorts-mac » en bas de la [dernière construction réussie](https://github.com/WordcraftV/PrimaPortsRust/actions/workflows/mac.yml?query=branch%3ARustMain+is%3Asuccess), avec un compte GitHub).
2. Ouvrez-le, puis glissez **RustPorts** dans le dossier **Applications**.
3. Ouvrez RustPorts depuis ce dossier. La première fois, macOS le bloque : l'application n'est pas enregistrée chez Apple, ce qui demande un compte payant. Cliquez sur **Terminé**, puis allez dans **Réglages Système** → **Confidentialité et sécurité** et, tout en bas, cliquez sur **Ouvrir quand même** (ce bouton n'apparaît que dans l'heure qui suit). macOS ne le redemandera plus pour cette version.

**Configuration requise :** macOS 13 (Ventura) ou plus récent, puce Apple ou Intel. Aucun mot de passe administrateur n'est nécessaire pour l'utiliser.

**Autorisations :** macOS vous demandera si RustPorts peut envoyer des notifications. Certaines versions les refusent d'office aux applications qui ne sont pas enregistrées chez Apple : RustPorts affiche alors ses propres bannières. Aucune autorisation n'est nécessaire pour voir vos appareils.

**Désinstaller :** quittez RustPorts, puis mettez-le à la corbeille. Pour effacer aussi vos réglages, supprimez `RustPorts` dans `~/Library/Application Support`, `io.github.wordcraftv.rustports` dans `~/Library/WebKit` et `~/Library/Caches`, et `io.github.wordcraftv.rustports.plist` dans `~/Library/LaunchAgents`.

<div align="center">
  <img src="docs/screenshot-mac.jpg" alt="RustPorts sur un MacBook Air : prises USB‑C à gauche, MagSafe, écran, SSD, consommation du Mac" width="88%">
  <br><sub>RustPorts sur un MacBook Air (appareils d'exemple).</sub>
</div>

## Utilisation

Sur Mac, la touche `⌘` remplace `Ctrl`, et l'icône de RustPorts est dans la barre des menus, en haut de l'écran.

| Action | Comment |
| --- | --- |
| Voir le détail d'un appareil | Cliquer sur sa ligne, ou sur sa prise dans « Prises du PC » |
| Indiquer la puissance du chargeur | Panneau Alimentation → *Indiquer sa puissance* |
| Mesurer la consommation du PC | Débrancher le chargeur une dizaine de secondes |
| Passer du français à l'anglais | Bouton **FR / EN** en haut à droite |
| Changer de style, de couleurs, d'icônes ou de logo | Bouton palette en haut à droite, ou menu **…** → *Personnaliser l'apparence* |
| Renommer, couper les notifications, éjecter | Fiche de l'appareil (cliquer sur sa ligne) |
| Éjecter un disque sans ouvrir la fenêtre | Clic droit sur l'icône près de l'horloge → *Éjecter…* |
| Placer les prises sur le schéma du PC | « Prises du PC » → bouton schéma → *Placer* |
| Notifications, conseils, sécurité, raccourci, démarrage | Menu **…** → *Paramètres* (ou `Ctrl ,`) |
| Exporter | Menu **…** en haut à droite |
| Réanalyser · Rechercher · Zoom | `F5` · `Ctrl K` · `Ctrl +` / `Ctrl -` / `Ctrl 0` |
| Quitter vraiment | Clic droit sur l'icône près de l'horloge → *Quitter* (sous Linux, aussi menu **…** → *Quitter RustPorts* ; sur Mac, `⌘Q`) |

## Vie privée

RustPorts fonctionne **entièrement hors ligne** : aucune connexion Internet, aucune télémétrie, aucun compte. WebView2, le composant de Windows qui affiche sa fenêtre, contacterait Microsoft de lui-même : RustPorts le règle pour qu'il ne trouve aucun serveur. Un contrôle automatique vérifie, à chaque version, que rien ne sort de l'ordinateur, sous Windows, sous Linux et sur Mac.

**Wi‑Fi** : Windows 11 (24H2 et suivants) réserve le nom du réseau et le signal aux applications autorisées à utiliser la localisation. RustPorts ne les demande que si vous cliquez sur « Afficher le nom et le signal » dans la fiche du Wi‑Fi, et ne lit jamais votre position. Un Mac fait de même pour le nom du réseau, mais donne le signal. Linux n'impose rien de tel.

Le journal et les réglages restent sur votre PC, dans `%APPDATA%\RustPorts` (Windows), `~/.config/RustPorts` (Linux) ou `~/Library/Application Support/RustPorts` (Mac). Sous Linux et sur Mac, vous seul pouvez lire ce dossier. Sous Windows, au premier lancement, ils sont repris de PrimaPorts s'il a servi sur ce PC ; **Effacer** l'activité efface aussi, dans son dossier, ce qui a été repris.

**Un problème à signaler ?** Le menu **…** → **Fichier de diagnostic** enregistre le journal technique de RustPorts (plantages, erreurs, durées) et l'état du PC. Il est toujours anonyme (votre nom d'utilisateur et celui du PC y sont masqués) et rien n'est envoyé : c'est vous qui le joignez.

Avant de partager un export sur un forum, cochez **Exports anonymes** dans le menu **…** : le nom du PC, les numéros de série, les adresses MAC et Bluetooth, les noms des appareils Bluetooth (souvent « iPhone de Prénom »), ceux des téléphones, des écrans sans fil, des sorties audio, des volumes, du réseau Wi‑Fi et des connexions, et les noms que vous avez donnés à vos appareils sont retirés.

## Comment ça marche

- **Tout en Rust, sans PowerShell ni WMI.** La liste des périphériques est lue auprès de Windows (SetupAPI) en un seul passage ; les prises USB, leur type, la vitesse négociée et la puissance déclarée sont lues auprès des contrôleurs USB, comme le fait l'outil USBView de Microsoft ; les écrans par l'API d'affichage de Windows et leur EDID ; la batterie, le réseau et les disques par leurs pilotes.
- **Sous Linux, tout vient du noyau** : `/sys` pour les prises, les appareils, les prises USB‑C, les écrans et la batterie ; la carte graphique pour l'affichage en cours, la carte son pour les prises jack, le pilote Wi‑Fi pour le réseau. Deux services du bureau complètent : BlueZ (Bluetooth) et UDisks (éjection).
- **Sur Mac, tout vient du registre d'Apple** (IOKit), où macOS décrit chaque prise, chaque appareil et la batterie ; CoreGraphics donne l'affichage en cours, CoreAudio les casques, SystemConfiguration le réseau, DiskArbitration l'éjection.
- **Rien ne tourne pour rien.** Le système prévient RustPorts à chaque branchement, passage secteur / batterie, câble réseau ou prise jack ; l'analyse n'est relancée qu'à ce moment-là (plus un contrôle de sécurité toutes les 30 s fenêtre ouverte, toutes les 5 min sinon).
- **Fenêtre fermée, mémoire rendue.** La fenêtre (moteur web WebView2 ou WebKit) est détruite 30 s après avoir été cachée et recréée à la réouverture : il ne reste qu'un petit programme près de l'horloge.
- **Bibliothèques de Windows seulement.** Une fausse bibliothèque système déposée à côté de la version portable, dans Téléchargements par exemple, n'est jamais chargée.
- L'application est construite avec [Tauri 2](https://tauri.app) ; l'interface (HTML, CSS, JavaScript) est intégrée au programme.

## Bon à savoir

- La puissance affichée pour un appareil USB est **le maximum qu'il déclare**, pas une mesure en direct.
- Windows ne communique pas la puissance du chargeur : vous l'indiquez une fois dans le panneau Alimentation. Linux donne celle d'un chargeur USB‑C, et la prise où il est branché, sur beaucoup de portables récents.
- Sur secteur, seule la recharge de la batterie est mesurée. La consommation du PC est donc **estimée** à partir des mesures faites sur batterie.
- Seules les prises USB sont connues à l'avance. Une prise HDMI, jack ou Ethernet n'apparaît que lorsqu'elle sert.
- Les composants reliés en USB à l'intérieur du PC (éclairage, son et Bluetooth de la carte mère, refroidissement, alimentation) ne sont pas affichés. Un appareil qui se ferait passer pour l'un d'eux reste visible dès qu'il sait taper, stocker ou accéder au réseau.
- Avec un adaptateur USB‑C vers HDMI, le système indique souvent « DisplayPort ».
- **Mac à puce Apple** : macOS donne la prise exacte de chaque appareil et, sur les portables, son côté. Il donne aussi la puissance du chargeur et la consommation du Mac, même sur secteur. Ces informations ne sont pas documentées par Apple : une mise à jour de macOS peut les changer.
- **Mac Intel** : macOS n'y nomme pas les prises. RustPorts montre celles qui sont occupées, sans dire où elles sont ni par laquelle passe l'image d'un écran USB‑C (vous pouvez l'indiquer dans sa fiche).
- **Prises USB‑C avant d'un Mac mini ou d'un Mac Studio** : un hub monté dans le Mac les dessert, et macOS ne dit pas laquelle est laquelle. Quand les deux sont occupées, RustPorts peut les intervertir.
- **Bluetooth sur Mac** : claviers, souris, manettes, casques et enceintes connectés, sans rien vous demander. Les autres appareils (téléphone, montre) et la batterie des AirPods demanderaient une autorisation : ils n'apparaissent pas.
- **Puissance des appareils USB sur Mac** : macOS ne donne pas toujours ce qu'un appareil demande ; rien n'est alors affiché.
- **Linux et la forme des prises** : le noyau ne distingue une prise USB‑C d'une USB‑A que si le PC a un contrôleur USB‑C qui le lui dit, comme la plupart des portables récents. Sinon, RustPorts écrit seulement « USB 3 » ou « USB 2.0 ». Si le fabricant n'a pas décrit les prises du PC, seules celles qui sont occupées apparaissent.
- **Linux et les écrans USB‑C** : sur ces mêmes portables, Linux dit souvent par quelle prise passe l'image ; RustPorts l'affiche alors directement, sans rien vous demander.
- **Linux et NVIDIA** : avec le pilote NVIDIA, les écrans n'apparaissent que si son option `modeset` est active, ce qui est le cas des versions récentes.
- **Raccourci global sous Linux** : avec un bureau Wayland, une application ne peut pas réserver un raccourci elle-même ; RustPorts indique alors la commande à associer à un raccourci dans les réglages du bureau.
- Un écran branché en USB‑C est rattaché à sa prise quand le système en donne un indice sûr (hub USB de l'écran, appareil de son fabricant ou à son nom, appareil « Billboard » seul sur la prise). Windows ne dit jamais par quelle prise passe l'image : sans indice, l'écran d'un PC portable est affiché « en USB‑C » (sur la seule prise USB‑C libre quand il n'y en a qu'une), et vous pouvez indiquer la prise une fois dans sa fiche (**Branché sur**). RustPorts retient alors la sortie vidéo du PC (carte graphique et connecteur), qui mène toujours à la même prise, et reconnaît tout écran branché ensuite au même endroit ; il l'apprend aussi seul dès qu'un écran donne un indice sûr.
- Ni Windows ni Linux ne communiquent la puissance qu'un écran échange en USB Power Delivery. Pour un écran portable alimenté par le PC, **Mesurer sa consommation** (dans sa fiche) la mesure sur batterie (consommation du PC avec l'écran, puis sans) : une valeur indicative, retenue pour ce modèle d'écran.
- Une station d'accueil est reconnue à ce qu'elle contient en plus d'un simple hub (appareil « Billboard » pour la vidéo, carte réseau, adaptateur DisplayLink). Une station Thunderbolt 3 a son propre contrôleur USB : RustPorts ne compte plus ses prises comme celles du PC, mais ne peut pas toujours dire sur quelle prise Thunderbolt du PC elle est branchée. Windows ne dit pas si c'est la station qui recharge le PC.
- Les conseils de vitesse reposent sur ce que l'appareil annonce lui-même (ses descripteurs USB). Les conseils de puissance comparent le maximum déclaré à ce qu'une prise garantit (2,5 W en USB 2, 4,5 W en USB 3, 7,5 W en USB‑C) : beaucoup de prises fournissent davantage, d'où la formulation prudente.
- **Chargeur trop faible** : le conseil attend que la batterie se vide pendant au moins cinq minutes et perde 1 % de sa capacité ; une pointe de consommation ne le déclenche pas. Si vous avez limité la charge dans les réglages du fabricant, le PC peut se servir de la batterie exprès : masquez alors le conseil.
- **Déconnexions à répétition** : trois retours en moins de trente secondes sur la même prise, en dix minutes. Les notifications de l'appareil sont alors en pause et l'activité ne garde que son dernier état, jusqu'à dix minutes de calme.
- **Nouveau clavier** : beaucoup de souris, de récepteurs sans fil et de clés de sécurité se présentent aussi comme un clavier ; chacun est annoncé une seule fois. Ceux déjà branchés au premier lancement sont considérés comme les vôtres. RustPorts ne peut ni empêcher un appareil de taper, ni reconnaître une clé piégée qui copie l'identité exacte d'un clavier déjà connu et débranché.
- La santé et les cycles viennent de la batterie elle-même : certains portables ne les donnent pas, et rien n'est alors affiché.
- Le débit en direct n'est mesuré que fenêtre ouverte (une lecture des compteurs du système par seconde) : fenêtre fermée, rien ne tourne. Le Wi‑Fi et la 4G/5G ne déclenchent ni notification ni ligne dans le journal, puisqu'ils se connectent seuls (sortie de veille, changement de réseau). Le nom du réseau Wi‑Fi est retiré des exports anonymes.
- En cas de doute, l'export JSON (menu **…**) contient une section `diagnostic` avec les données brutes des prises et des écrans.

## Compiler depuis les sources

Prérequis : [Rust](https://rustup.rs) (stable ; sous Windows, avec les outils de compilation Visual Studio) et [Node.js](https://nodejs.org) 20 ou plus récent. Sous Linux (Ubuntu, Debian), aussi :

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev librsvg2-dev
```

```bash
npm install
npm run dev
```

Pour produire l'installeur (`target/release/bundle/nsis/`) et le programme seul (`target/release/RustPorts.exe`, utilisable comme version portable) sous Windows, ou les paquets (`target/release/bundle/deb/` et `rpm/`) sous Linux, ou l'image disque (`target/release/bundle/dmg/`) sur Mac, avec les outils de développement d'Apple (`xcode-select --install`) :

```bash
npm run build
```

Tests :

```bash
npm test
cargo test --workspace
```

`npm test` vérifie les textes, les exports anonymes et l'apparence ; `npm run test:ui` l'interface dans Edge ; `cargo test` le cœur (prises, conseils, réglages, journal) la collecte réelle, l'éjection et la surveillance ; sous Linux, aussi le collecteur sur un faux PC portable avec sa station d'accueil.

Outils :
- `cargo run --release -p rustports-core --bin rustports-collect` affiche l'instantané du PC en JSON (`--bench 30` : vitesse de la collecte) ;
- `tools\compare.ps1` compare, sur votre PC, le collecteur Rust à l'ancien collecteur PowerShell ;
- `tools\measure.ps1 -Exe <programme>` mesure la mémoire et le processeur utilisés, fenêtre cachée puis ouverte ;
- `tools/check-linux.py` essaie la version Linux comme un utilisateur : dans un PC virtuel, il branche un clavier, une clé USB et un chargeur, éjecte la clé, et vérifie que rien ne sort sur le réseau ;
- `tools/build-mac.sh` construit l'image disque du Mac, pour les puces Apple et Intel ; `tools/check-mac.sh` l'installe et l'essaie.

À chaque envoi sur GitHub, l'intégration continue (`.github/workflows/ci.yml` pour Windows et Linux, `mac.yml` pour le Mac) lance les tests et le collecteur sur les trois systèmes, puis construit l'installeur, la version portable, les paquets et l'image disque (téléchargeables dans l'onglet *Actions*). Le workflow `bench.yml` mesure côte à côte la consommation de la version 1.3.0 (Electron) et de la version Rust.

**Publier une version** : mettre à jour `version` dans `package.json` (et `Cargo.toml`), puis sur GitHub *Releases* → *Draft a new release*, créer un tag qui contient ce numéro (ex. `v2.0.0`) et publier. Le workflow `.github/workflows/release.yml` construit l'application depuis ce tag et ajoute à la release l'installeur, la version portable, les paquets Linux, l'image disque du Mac et leurs empreintes SHA‑256. Pour une release déjà publiée : *Actions* → *Release* → *Run workflow*.

| Dossier / fichier | Rôle |
| --- | --- |
| `crates/core/` | Cœur en Rust : collecte native (`collect/` pour Windows, `linux/` pour Linux, `mac/` pour le Mac), surveillance (`watch.rs`), prises et conseils (`ports.rs`), ce qui demande plusieurs relevés (`alerts.rs` : chargeur, déconnexions, claviers), réglages et journal (`engine.rs`), journal de diagnostic (`log.rs`), textes des notifications (`text.rs`). |
| `src-tauri/` | Application Tauri : icône près de l'horloge, fenêtre, notifications, raccourci global, démarrage avec la session, commandes appelées par l'interface. `os/` et `tray/` : ce qui change d'un système à l'autre. |
| `ui/` | Interface (HTML, CSS, JavaScript) ; `ui/bridge.js` la relie au programme Rust, `ui/i18n.js` contient les textes français et anglais. |
| `ui/privacy.js` | Exports anonymes. |
| `ui/style.js` | Personnalisation : styles prêts à l'emploi, couleurs, ambiances, packs d'icônes et de logos. |
| `test/` | Tests de l'interface (`npm test`, `npm run test:ui`). |
| `tools/` | Comparaison avec l'ancien collecteur PowerShell (`legacy-collector/`), mesures de consommation, contrôle de la version portable, de la version Linux et de la version Mac (CI). |
| `build/` | Scripts qui dessinent les icônes (`python build/make-icons.py`) et la fenêtre d'installation du Mac (`node build/make-dmg.js`). |
