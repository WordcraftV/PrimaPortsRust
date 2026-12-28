// Fenêtres à l'écran d'une application : nom, position, taille, niveau. Usage : swift fenetres.swift RustPorts
import CoreGraphics
import Foundation
let wanted = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? "?"
    if !wanted.isEmpty && owner != wanted { continue }
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    print("fenêtre \(owner) niveau=\(w[kCGWindowLayer as String] ?? "?") x=\(b["X"] ?? 0) y=\(b["Y"] ?? 0) l=\(b["Width"] ?? 0) h=\(b["Height"] ?? 0)")
}
