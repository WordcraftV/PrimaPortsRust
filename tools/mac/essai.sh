#!/bin/bash
# Relevé provisoire sur un Mac de GitHub : ce que macOS dit de ses prises. Ne sert qu'à préparer la version Mac.
set +e
sec() { echo; echo "@@@@ $*"; }
sec systeme; sw_vers; sysctl -n hw.model hw.machine
sec essais; cargo test --release -p rustports-core -- --nocapture 2>&1 | grep -v "Compiling\|Downloaded\|^$" | tail -60
sec collecte; cargo build --release -p rustports-core --bin rustports-collect 2>&1 | tail -3; time ./target/release/rustports-collect > /tmp/s.json; python3 - <<'P'
import json
s=json.load(open('/tmp/s.json')); reg=s['diagnostic'].pop('registry')
print(json.dumps(s,indent=1,ensure_ascii=False)); print('registre :',len(reg),'éléments'); print(json.dumps(reg,ensure_ascii=False)[:6000])
P
./target/release/rustports-collect --bench 40
sec surveillance; ./target/release/rustports-collect --watch > /tmp/w.txt 2>&1 & W=$!; sleep 3; echo "-- avant" >> /tmp/w.txt
hdiutil create -quiet -size 20m -fs ExFAT -volname CLE /tmp/cle.dmg; echo "-- image ouverte" >> /tmp/w.txt; hdiutil attach -quiet /tmp/cle.dmg; sleep 2; echo "-- image fermée" >> /tmp/w.txt; hdiutil detach -quiet /Volumes/CLE; sleep 2; ps -o pid,rss,time,command -p $W; kill $W; cat /tmp/w.txt
sec usb; ioreg -l -w0 -r -c AppleUSBHostController -d1 | cut -c1-500 | head -60; ioreg -l -w0 -r -c AppleUSBHostPort | cut -c1-600 | grep -v "IOPowerManagement\|IOReportLegend\|IOCFPlugIn\|IOMatchedPers" | head -170
sec prises; ioreg -l -w0 -r -k PortDescription | cut -c1-600 | head -60
sec classes; ioreg -l -w0 | grep -oE "<class [A-Za-z0-9_]+" | sort | uniq -c | sort -rn | grep -i "usb\|port\|display\|framebuffer\|thunderbolt\|hpm\|80211\|battery" | awk '{printf "%s×%s  ", $3, $1}'; echo
sec fini
