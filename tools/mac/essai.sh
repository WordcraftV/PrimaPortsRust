#!/bin/bash
# Provisoire : notifications et Dock sur un Mac de GitHub, avec une application témoin.
set +e
sec() { echo; echo "@@@@ $* ($(date +%H:%M:%S))"; }
mkdir -p images; app=/Applications/Temoin.app; rm -rf $app /tmp/temoin.txt; mkdir -p $app/Contents/MacOS
cat > /tmp/t.swift <<'S'
import AppKit
import UserNotifications
func say(_ t: String) {
    if let h = FileHandle(forWritingAtPath: "/tmp/temoin.txt") { h.seekToEndOfFile(); h.write((t + "\n").data(using: .utf8)!); h.closeFile() }
}
final class D: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ n: Notification) {
        let c = UNUserNotificationCenter.current()
        c.getNotificationSettings { s in say("réglage avant : \(s.authorizationStatus.rawValue)") }
        c.requestAuthorization(options: [.alert, .sound]) { ok, e in say("réponse : \(ok) \(String(describing: e))") }
        DispatchQueue.main.asyncAfter(deadline: .now() + 8) { c.getNotificationSettings { s in say("réglage après : \(s.authorizationStatus.rawValue)") } }
    }
}
let d = D(), a = NSApplication.shared
a.delegate = d; a.setActivationPolicy(.regular); a.run()
S
touch /tmp/temoin.txt; swiftc -O /tmp/t.swift -o $app/Contents/MacOS/Temoin
plutil -create xml1 $app/Contents/Info.plist
for kv in CFBundleIdentifier=io.github.wordcraftv.temoin CFBundleExecutable=Temoin CFBundleName=Temoin CFBundlePackageType=APPL CFBundleShortVersionString=1.0 CFBundleVersion=1; do plutil -insert "${kv%%=*}" -string "${kv#*=}" $app/Contents/Info.plist; done
codesign --force -s - --options runtime $app
sec "programmes des notifications"; ps axo pid,comm | grep -i "notif\|usernoted" | grep -v grep
sec "témoin"; open $app; sleep 12; screencapture -x images/7-temoin.png; cat /tmp/temoin.txt
sec "RustPorts"; tail -5 "$HOME/Library/Application Support/RustPorts"/*.log
open /Applications/RustPorts.app; sleep 6; screencapture -x images/8-rustports.png; tail -3 "$HOME/Library/Application Support/RustPorts"/*.log
sec "journal de macOS"; log show --last 8m --style compact --predicate '(process == "usernotificationsd" OR process == "NotificationCenter" OR process == "usernoted" OR process == "RustPorts" OR process == "Temoin") AND (eventMessage CONTAINS[c] "wordcraftv" OR subsystem CONTAINS "usernotifications")' 2>/dev/null | cut -c1-330 | tail -70
sec "Dock redémarré"; killall Dock; sleep 9; screencapture -x images/9-dock.png
osascript -e 'tell application "RustPorts" to quit'; pkill -x Temoin
sec fini
