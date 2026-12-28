#!/bin/bash
# Provisoire : construction et essai de la version Mac sur un Mac de GitHub.
set +e
sec() { echo; echo "@@@@ $* ($(date +%H:%M:%S))"; }
photo() { screencapture -x "/tmp/$1.png" && sips -Z "${2:-1100}" -s format jpeg -s formatOptions 55 "/tmp/$1.png" --out "/tmp/$1.jpg" >/dev/null && echo "JPG64 $1 $(base64 -i "/tmp/$1.jpg" | tr -d '\n')"; }
APP=/Applications/RustPorts.app; DATA="$HOME/Library/Application Support/RustPorts"
sec systeme; sw_vers | tr '\n' ' '; sysctl -n hw.model hw.machine | tr '\n' ' '; echo
sec essais; cargo test --release -p rustports-core -- --nocapture 2>&1 | grep -v "Compiling\|Downloaded\|^$" | tail -45
sec collecte; cargo build --release -p rustports-core --bin rustports-collect 2>&1 | tail -1; ./target/release/rustports-collect > /tmp/s.json; python3 - <<'P'
import json
s=json.load(open('/tmp/s.json')); reg=s['diagnostic'].pop('registry')
print(json.dumps(s,ensure_ascii=False)[:7000]); print('registre :',len(reg),'éléments', json.dumps(reg,ensure_ascii=False)[:2500])
P
./target/release/rustports-collect --bench 40
sec surveillance; ./target/release/rustports-collect --watch > /tmp/w.txt 2>&1 & W=$!; sleep 2; echo "-- image ouverte" >> /tmp/w.txt
hdiutil create -quiet -ov -size 20m -fs ExFAT -volname CLE /tmp/cle.dmg; hdiutil attach -quiet /tmp/cle.dmg; sleep 2; echo "-- image fermée" >> /tmp/w.txt; hdiutil detach -quiet /Volumes/CLE; sleep 1; ps -o rss=,time= -p $W; kill $W; cat /tmp/w.txt
sec construction; npm ci --silent; time CI=${TAURI_CI:-false} npx tauri build --target universal-apple-darwin 2>&1 | grep -v "Compiling\|Downloaded" | tail -40
B=target/universal-apple-darwin/release/bundle; ls -la $B/dmg $B/macos; du -sh $B/macos/RustPorts.app; lipo -archs $B/macos/RustPorts.app/Contents/MacOS/RustPorts; ls -la $B/macos/RustPorts.app/Contents/MacOS
sec signature; codesign -dv --verbose=4 $B/macos/RustPorts.app 2>&1 | head -20; codesign --verify --deep --strict --verbose=2 $B/macos/RustPorts.app; spctl -a -vv $B/macos/RustPorts.app; plutil -p $B/macos/RustPorts.app/Contents/Info.plist; otool -L $B/macos/RustPorts.app/Contents/MacOS/RustPorts | sed -n '1,60p' | awk '{print $1}' | sort -u
sec installation; hdiutil attach $B/dmg/*.dmg | tail -1; ls -la /Volumes/RustPorts; sleep 3; photo dmg 900; cp -R /Volumes/RustPorts/RustPorts.app /Applications/; hdiutil detach -quiet /Volumes/RustPorts
sec lancement; open $APP; sleep 7; swift tools/mac/fenetres.swift RustPorts; lsappinfo info -only ApplicationType -only pid $(lsappinfo find LSDisplayName=RustPorts); photo fenetre 1300; ls -la "$DATA"; cat "$DATA"/*.log
ps axo pid,rss,time,command | grep -i "RustPorts\|WebKit" | grep -v grep | cut -c1-170; footprint -p RustPorts 2>/dev/null | grep -i "phys\|footprint" | head -4; lsof -nP -i -a -p "$(pgrep -x RustPorts)" ; echo "connexions réseau : $(lsof -nP -i -a -p "$(pgrep -x RustPorts)" | wc -l)"
sec accessibilite; osascript -e 'tell application "System Events" to tell process "RustPorts" to get name of every menu bar item of menu bar 1' 2>&1; osascript -e 'tell application "System Events" to tell process "RustPorts" to get {name, description} of every menu bar item of menu bar 2' 2>&1
osascript -e 'tell application "System Events" to tell process "RustPorts" to get name of every menu item of menu 1 of menu bar item 2 of menu bar 1' 2>&1; osascript -e 'tell application "System Events" to tell process "RustPorts" to get {position, size} of every button of window 1' 2>&1
sec fermeture; osascript -e 'tell application "System Events" to tell process "RustPorts" to click button 1 of window 1' 2>&1; sleep 2; swift tools/mac/fenetres.swift RustPorts; lsappinfo info -only ApplicationType $(lsappinfo find LSDisplayName=RustPorts); lsappinfo info -only name "$(lsappinfo front)"; photo ferme 1100; tail -5 "$DATA"/*.log
sleep 33; echo "après 35 s :"; ps axo pid,rss,time,command | grep -i "RustPorts\|WebKit" | grep -v grep | cut -c1-170; footprint -p RustPorts 2>/dev/null | grep -i "phys\|footprint" | head -4
sec reouverture; open $APP; sleep 4; swift tools/mac/fenetres.swift RustPorts; lsappinfo info -only ApplicationType $(lsappinfo find LSDisplayName=RustPorts); photo rouvert 700
sec arret; osascript -e 'tell application "RustPorts" to quit' 2>&1; sleep 2; pgrep -x RustPorts || echo "arrêté"; tail -6 "$DATA"/*.log; log show --last 6m --predicate 'process == "RustPorts" AND (messageType == error OR messageType == fault)' --style compact 2>/dev/null | tail -25 | cut -c1-260; ls ~/Library/Logs/DiagnosticReports 2>/dev/null | head
sec fini
