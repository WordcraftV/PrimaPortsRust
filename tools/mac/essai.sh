#!/bin/bash
# Relevé provisoire sur un Mac de GitHub : ce que macOS dit de ses prises. Ne sert qu'à préparer la version Mac.
set +e
sec() { echo; echo "@@@@ $*"; }
sec systeme; sw_vers; sysctl -n hw.model hw.machine hw.ncpu hw.memsize; csrutil status; spctl --status; id -un
sec classes; ioreg -l -w0 > /tmp/ioreg.txt; wc -lc /tmp/ioreg.txt; grep -oE "<class [A-Za-z0-9_]+" /tmp/ioreg.txt | sort | uniq -c | sort -rn | head -150 | awk '{printf "%s×%s  ", $3, $1}'; echo
sec prises; ioreg -l -w0 -r -k PortDescription | cut -c1-600 | head -200
sec usb; ioreg -l -w0 -r -c IOUSBHostController | cut -c1-700 | head -260
sec usb-plan; ioreg -p IOUSB -w0 | head -40
sec batterie; ioreg -l -w0 -r -c AppleSmartBattery -d1 | cut -c1-1500 | head -90; pmset -g batt; pmset -g adapter
sec ecrans; ioreg -l -w0 -r -c IOMobileFramebuffer -d1 | cut -c1-900 | head -80; ioreg -l -w0 -r -c IODisplayConnect | cut -c1-900 | head -60; ioreg -l -w0 -r -c IOFramebuffer -d1 | cut -c1-600 | head -60
sec thunderbolt; ioreg -l -w0 -r -c IOThunderboltSwitch -d2 | cut -c1-500 | head -80
sec disques; ioreg -l -w0 -r -c IOBlockStorageDevice | cut -c1-500 | grep -v "Statistics\|IOPowerManagement" | head -160; mount
sec reseau; ioreg -l -w0 -r -c IONetworkInterface -d1 | cut -c1-500 | head -80; ifconfig -a | head -80; networksetup -listallhardwareports
sec son; system_profiler SPAudioDataType; ioreg -l -w0 -r -c IOAudioDevice -d1 | cut -c1-400 | head -40
sec clavier; ioreg -l -w0 -r -c IOHIDDevice -d1 | cut -c1-500 | head -120
sec bluetooth; ioreg -l -w0 -r -c AppleDeviceManagementHIDEventService -d1 | cut -c1-600 | head -60; ioreg -l -w0 -r -c IOBluetoothHCIController -d1 | cut -c1-500 | head -40
sec produit; ioreg -l -w0 -p IODeviceTree -r -n product -d1 | cut -c1-500 | head -40; ioreg -l -w0 -r -c IOPlatformExpertDevice -d1 | cut -c1-500 | grep -v -i "serial\|uuid" | head -40
sec capture; time screencapture -x /tmp/ecran.png; ls -l /tmp/ecran.png; sips -g pixelWidth -g pixelHeight /tmp/ecran.png; sips -Z 900 -s format jpeg -s formatOptions 45 /tmp/ecran.png --out /tmp/ecran.jpg >/dev/null; echo "JPG64 $(base64 -i /tmp/ecran.jpg | tr -d '\n')"
sec disque-virtuel; hdiutil create -quiet -size 20m -fs ExFAT -volname CLE /tmp/cle.dmg && hdiutil attach /tmp/cle.dmg; diskutil info /Volumes/CLE | head -40; ioreg -l -w0 -r -c IOMedia | grep -A30 "Disk Image" | cut -c1-400 | head -60; hdiutil detach /Volumes/CLE
sec fini
