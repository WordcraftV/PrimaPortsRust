#!/bin/bash
# Provisoire : ce que la version Mac lit sur un Mac de GitHub.
set +e
sec() { echo; echo "@@@@ $* ($(date +%H:%M:%S))"; }
sec systeme; sw_vers | tr '\n' ' '; sysctl -n hw.model hw.machine | tr '\n' ' '; echo
sec collecte; cargo build -p rustports-core --bin rustports-collect 2>&1 | tail -1; ./target/debug/rustports-collect > /tmp/s.json; python3 - <<'P'
import json
s=json.load(open('/tmp/s.json')); reg=s['diagnostic'].pop('registry')
print(json.dumps(s,ensure_ascii=False)[:9000]); print('registre :',len(reg),'éléments', json.dumps(reg,ensure_ascii=False)[:3500])
P
./target/debug/rustports-collect --bench 40
sec surveillance; : > /tmp/w.txt; ./target/debug/rustports-collect --watch >> /tmp/w.txt 2>&1 & W=$!; sleep 2; echo "-- image ouverte" >> /tmp/w.txt
hdiutil create -quiet -ov -size 20m -fs ExFAT -volname CLE /tmp/cle.dmg; hdiutil attach -quiet /tmp/cle.dmg; sleep 2; echo "-- image fermée" >> /tmp/w.txt; hdiutil detach -quiet /Volumes/CLE; sleep 1
echo "-- écran virtuel" >> /tmp/w.txt; clang -fobjc-arc -framework Foundation -framework CoreGraphics tools/mac/ecran.m -o /tmp/ecran && (/tmp/ecran 5 & sleep 3; ./target/debug/rustports-collect | python3 -c "import json,sys; print([ (d['name'],d['nameKey'],d['connection'],d['info']) for d in json.load(sys.stdin)['devices'] if d['category']=='display'])"; wait); sleep 2
ps -o rss=,time= -p $W; kill $W; cat /tmp/w.txt
sec usb; ioreg -l -w0 -r -c AppleUSBHostPort | cut -c1-500 | grep -v "IOPowerManagement\|IOReportLegend\|IOCFPlugIn\|IOMatchedPers\|CFBundle\|IOProbe\|IOClass\|IOUser" | head -190
sec dock
d() { osascript -e 'tell application "System Events" to tell process "Dock" to get name of every UI element of list 1' 2>&1; }
echo "avant : $(d)"; open -a TextEdit; sleep 5; echo "avec TextEdit : $(d)"; mkdir -p images; screencapture -x images/0-dock.png; osascript -e 'tell application "TextEdit" to quit'; defaults read com.apple.dock | grep -v "file-\|GUID\|bundle\|tile\|book" | head -30
sec fini
