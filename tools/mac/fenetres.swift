// Pour tools/check-mac.sh :
//   fenetres RustPorts        fenêtres à l'écran de cette application (position, taille, niveau)
//   fenetres clic-droit X Y   clic droit à cet endroit de l'écran, comme avec une souris
import CoreGraphics
import Foundation
let wanted = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
if wanted == "clic-droit", CommandLine.arguments.count == 4, let x = Double(CommandLine.arguments[2]), let y = Double(CommandLine.arguments[3]) {
    for kind in [CGEventType.mouseMoved, .rightMouseDown, .rightMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .right)?.post(tap: .cghidEventTap)
        usleep(80_000)
    }
    exit(0)
}
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? "?"
    if !wanted.isEmpty && owner != wanted { continue }
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    print("fenêtre \(owner) niveau=\(w[kCGWindowLayer as String] ?? "?") x=\(b["X"] ?? 0) y=\(b["Y"] ?? 0) l=\(b["Width"] ?? 0) h=\(b["Height"] ?? 0)")
}
