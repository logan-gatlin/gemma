import AppKit

let editor = Int(CommandLine.arguments[1])!
let picture = CommandLine.arguments[2]

func window() -> CGRect? {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]
    for item in list ?? [] where item[kCGWindowOwnerPID as String] as? Int == editor {
        if let box = item[kCGWindowBounds as String] as? [String: Any],
           let rect = CGRect(dictionaryRepresentation: box as CFDictionary), rect.width >= 800 {
            return rect
        }
    }
    return nil
}

for _ in 0..<120 {
    if window() != nil { break }
    Thread.sleep(forTimeInterval: 0.5)
}
guard let box = window() else { fatalError("No editor window") }

func save(_ name: String) throws {
    let shot = Process()
    shot.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    let region = [box.minX, box.minY, box.width, box.height].map { String(Int($0)) }.joined(separator: ",")
    shot.arguments = ["-x", "-R" + region, "target/report/\(name).png"]
    try shot.run()
    shot.waitUntilExit()
    guard shot.terminationStatus == 0 else { fatalError("Cannot capture the editor") }
    if picture == "knob" {
        guard let cursor = NSCursor.currentSystem, let image = cursor.image.tiffRepresentation,
              let png = NSBitmapImageRep(data: image)?.representation(using: .png, properties: [:])
        else { fatalError("Cannot capture the cursor") }
        try png.write(to: URL(fileURLWithPath: "target/report/\(name)-cursor.png"))
        print(name, "at", position(), "hotspot", cursor.hotSpot, "size", cursor.image.size)
        guard cursor.hotSpot == CGPoint(x: 12, y: 24) else { fatalError("Missing glove") }
    }
}

func point(_ kind: CGEventType, _ position: CGPoint, dx: Int64 = 0, dy: Int64 = 0) {
    let event = CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: position, mouseButton: .left)!
    event.setIntegerValueField(.mouseEventDeltaX, value: dx)
    event.setIntegerValueField(.mouseEventDeltaY, value: dy)
    event.setIntegerValueField(.mouseEventClickState, value: 1)
    event.post(tap: .cghidEventTap)
    Thread.sleep(forTimeInterval: kind == .leftMouseDragged ? 0.05 : 0.6)
}

func position() -> CGPoint { CGEvent(source: nil)!.location }

if picture == "start" {
    let tile = CGPoint(x: box.minX + 140, y: box.minY + 180)
    point(.mouseMoved, tile)
    try save(picture)
    point(.leftMouseDown, tile)
    point(.leftMouseUp, tile)
} else if picture == "knob" {
    let dial = CGPoint(x: box.midX - 65, y: box.midY)
    point(.mouseMoved, dial)
    try save(picture)
    let origin = position()
    let glove = NSCursor.currentSystem?.image
    point(.leftMouseDown, dial)
    for _ in 0..<12 { point(.leftMouseDragged, dial, dx: 6, dy: -5) }
    let held = position()
    let turned = NSCursor.currentSystem?.image
    try save("held")
    point(.leftMouseUp, dial)
    point(.mouseMoved, CGPoint(x: dial.x - 70, y: dial.y))
    try save("released")
    guard held == origin, position().x != origin.x else { fatalError("Pointer hold or release failed") }
    guard let glove, let turned, glove.tiffRepresentation != turned.tiffRepresentation else { fatalError("No change in glove") }
} else {
    try save(picture)
}
