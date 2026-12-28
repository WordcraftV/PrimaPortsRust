#!/bin/bash
# Essaie la version Mac comme un utilisateur : l'installe depuis son image disque, l'ouvre, la ferme, la rouvre, la fait démarrer
# avec la session, la quitte. Vérifie aussi qu'elle ne se connecte à rien et qu'elle rend la mémoire une fois fermée.
# Usage : tools/check-mac.sh RustPorts-x.y.z.dmg [dossier des images]
# Prévu pour un Mac de GitHub : il remplace l'application installée et efface ses réglages.
set -uo pipefail
cd "$(dirname "$0")/.."
dmg=$1; images=${2:-images}; mkdir -p "$images"
app=/Applications/RustPorts.app; exe="$app/Contents/MacOS/RustPorts"
data="$HOME/Library/Application Support/RustPorts"; agent="$HOME/Library/LaunchAgents/io.github.wordcraftv.rustports.plist"
failed=0
ok() { echo "  OK      $*"; }
no() { echo "  ÉCHEC   $*"; failed=1; }
check() { local what=$1; shift; if "$@" >/dev/null 2>&1; then ok "$what"; else no "$what"; fi; }
step() { echo; echo "── $*"; }
until_ok() { local n=$1; shift; for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 1; done; return 1; }

swiftc -O tools/mac/fenetres.swift -o /tmp/fenetres
clang -fobjc-arc -framework Foundation -framework CoreGraphics tools/mac/ecran.m -o /tmp/ecran
windows() { /tmp/fenetres RustPorts | awk '/niveau=0 /{n++} END{exit !n}'; }
no_window() { ! windows; }
banner() { /tmp/fenetres RustPorts | grep -q "niveau=26 "; }
running() { pgrep -xq RustPorts; }
stopped() { ! running; }
kind() { lsappinfo info -only ApplicationType "$(lsappinfo find LSDisplayName=RustPorts)" 2>/dev/null; }
# Ce que macOS note pour le Dock : celui des Mac de GitHub met parfois plusieurs minutes à se redessiner
in_dock() { [[ "$(kind)" == *Foreground* ]]; }
not_in_dock() { [[ "$(kind)" == *UIElement* ]]; }
front() { lsappinfo info -only name "$(lsappinfo front)" 2>/dev/null; }
ui() { osascript -e "tell application \"System Events\" to tell process \"RustPorts\" to $1" 2>&1; }
# Figé : où en est chaque fil de RustPorts
stack() { echo "  --- où en est RustPorts"; sample RustPorts 1 -mayDie 2>/dev/null | sed -n '/^Call graph/,/^Total number/p' | cut -c1-150 | head -70; }
quit() { osascript -e 'with timeout of 15 seconds' -e 'tell application "RustPorts" to quit' -e 'end timeout' >/dev/null 2>&1; }
photo() { screencapture -x "$images/$1.png" 2>/dev/null; }
# Mémoire de l'application et de son moteur web, en Mo
memory() { footprint -p RustPorts 2>/dev/null | sed -n 's/.*Footprint: \([0-9]*\) \([KMG]B\).*/\1 \2/p' | head -1; }
engine() { ps axo command | grep -c "[W]ebKit.WebContent"; }
# Dans l'activité de RustPorts : un écran branché (added) ou débranché (removed)
screen() { python3 -c 'import json,sys; sys.exit(not any(e.get("category")=="display" and e.get("type")==sys.argv[2] for e in json.load(open(sys.argv[1]))))' "$data/history.json" "$1"; }
online() { local p; for p in $(pgrep -x RustPorts) $(pgrep -f "WebKit.(WebContent|Networking)"); do lsof -nP -i -a -p "$p" 2>/dev/null | tail -n +2; done | grep -v "127.0.0.1\|\[::1\]"; }
offline() { [ -z "$(online)" ]; }

step "Installation"
quit; rm -rf "$app" "$data" "$agent" ~/Library/WebKit/io.github.wordcraftv.rustports
defaults delete io.github.wordcraftv.rustports >/dev/null 2>&1
hdiutil attach -quiet "$dmg" || { no "image disque illisible"; exit 1; }
open /Volumes/RustPorts; sleep 15; photo 1-image-disque   # le Finder tarde à montrer les icônes
osascript -e 'tell application "Finder" to close every window' >/dev/null 2>&1
check "raccourci vers Applications" test -L /Volumes/RustPorts/Applications
cp -R /Volumes/RustPorts/RustPorts.app /Applications/
hdiutil detach -quiet /Volumes/RustPorts || hdiutil detach -force -quiet /Volumes/RustPorts
check "signature valide" codesign --verify --deep --strict "$app"
archs=$(lipo -archs "$exe"); [[ -n "${UNE_PUCE:-}" || ( "$archs" == *x86_64* && "$archs" == *arm64* ) ]] && ok "puces : $archs" || no "puces : $archs seulement"
echo "  taille : $(du -sh "$app" | cut -f1) installée, $(du -h "$dmg" | cut -f1) à télécharger"

step "Ouverture"
open "$app"
until_ok 25 windows && ok "la fenêtre s'affiche" || no "aucune fenêtre"
sleep 4; photo 2-fenetre
until_ok 5 in_dock && ok "présente dans le Dock" || no "absente du Dock : $(kind)"
menus=$(ui 'get name of every menu bar item of menu bar 1'); echo "  menus : $menus"
[[ "$menus" == *RustPorts*,*,* ]] && ok "menus de l'application" || no "menus"
check "icône dans la barre des menus" bash -c "osascript -e 'tell application \"System Events\" to tell process \"RustPorts\" to get menu bar item 1 of menu bar 2'"
echo "  mémoire : $(memory)"
check "ne se connecte à rien" offline
grep -q "collecte" "$data"/*.log && ok "collecte au journal : $(grep -h collecte "$data"/*.log | tail -1 | cut -d' ' -f2-)" || no "aucune collecte"

step "Fermeture"
ui 'click button 1 of window 1' >/dev/null
until_ok 6 no_window && ok "la fenêtre se ferme" || no "la fenêtre reste ouverte"
# Personne ne répond à la question de macOS sur les notifications : RustPorts affiche sa propre bannière
until_ok 5 banner && ok "bannière « toujours ouvert »" || { no "pas de bannière : $(grep -ho 'notifications .*' "$data"/*.log | tail -1)"; stack; }
photo 3-notification
check "RustPorts continue" running
until_ok 6 not_in_dock && ok "plus dans le Dock" || no "encore dans le Dock"
[[ "$(front)" != *RustPorts* ]] && ok "une autre application a repris la main" || no "RustPorts garde la main sans fenêtre"
sleep 34
[ "$(engine)" = 0 ] && ok "moteur web arrêté" || no "moteur web encore là"
used() { ps -o time= -p "$(pgrep -x RustPorts)"; }
idle() { local before after; before=$(used); sleep 10; after=$(used); echo "  mémoire : $(memory) · calcul : $before → $after en 10 s"; [ "$before" = "$after" ]; }
if idle || idle; then ok "aucun calcul"; else no "RustPorts calcule fenêtre fermée"; fi   # deux fois : macOS finit parfois de ranger la fenêtre

step "Écran branché puis débranché, fenêtre fermée"
/tmp/ecran 9 & virtual=$!
until_ok 8 screen added && ok "branchement vu" || no "branchement manqué"
sleep 1; photo 4-ecran-branche; wait "$virtual"
until_ok 8 screen removed && ok "débranchement vu" || no "débranchement manqué"

step "Réouverture depuis le Finder ou le Dock"
open "$app"
until_ok 15 windows && ok "la fenêtre revient" || no "la fenêtre ne revient pas"
until_ok 5 in_dock && ok "de nouveau dans le Dock" || no "absente du Dock"

step "Démarrage avec la session"
read -r x y w h < <(ui 'get {position, size} of menu bar item 1 of menu bar 2' | tr -d ,)
/tmp/fenetres clic-droit $((x + w / 2)) $((y + h / 2)); sleep 2
items=$(ui 'get name of every menu item of menu 1 of menu bar item 1 of menu bar 2'); echo "  menu de l'icône : $items"; photo 5-menu
ui 'click (first menu item of menu 1 of menu bar item 1 of menu bar 2 whose name contains "session" or name contains "login")' >/dev/null
until_ok 5 test -f "$agent" && ok "inscrit à l'ouverture de session" || no "pas inscrit à l'ouverture de session"
check "fichier de démarrage valide" plutil -lint "$agent"

step "Arrêt, puis démarrage comme à l'ouverture de session"
quit
until_ok 10 stopped && ok "RustPorts s'arrête" || { no "RustPorts ne s'arrête pas"; stack; pkill -x RustPorts; sleep 1; }
grep -q "arrêt" "$data"/*.log && ok "arrêt propre au journal" || no "arrêt brutal"
launchctl bootstrap "gui/$(id -u)" "$agent"
until_ok 15 running && ok "lancé par macOS" || no "pas lancé par macOS"
sleep 4; check "sans fenêtre" no_window; check "hors du Dock" not_in_dock
check "ne se connecte à rien" offline
quit; until_ok 10 stopped || pkill -x RustPorts
launchctl bootout "gui/$(id -u)/io.github.wordcraftv.rustports" 2>/dev/null

step "Journal"
cat "$data"/*.log
crashes=$(ls ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i rustports); [ -z "$crashes" ] && ok "aucun plantage" || no "plantage : $crashes"
exit $failed
