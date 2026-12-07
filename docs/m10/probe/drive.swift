import CoreGraphics
import Foundation

// Drive the `docs` window with synthetic input: moves, wheels, clicks, then a
// resize drag of its bottom-right corner, while it draws.
func window() -> CGRect? {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in list {
        let owner = w[kCGWindowOwnerName as String] as? String ?? ""
        if owner == "docs", let b = w[kCGWindowBounds as String] as? [String: Any] {
            let r = CGRect(dictionaryRepresentation: b as CFDictionary) ?? .zero
            if r.width > 200 { return r }
        }
    }
    return nil
}

func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap) }
func move(_ p: CGPoint) { post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)) }
func down(_ p: CGPoint) { post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left)) }
func up(_ p: CGPoint) { post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left)) }
func drag(_ p: CGPoint) { post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseDragged, mouseCursorPosition: p, mouseButton: .left)) }
func wheel(_ dy: Int32) { post(CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: dy, wheel2: 0, wheel3: 0)) }

var r: CGRect? = nil
for _ in 0..<100 { r = window(); if r != nil { break }; usleep(100_000) }
guard let w = r else { print("no docs window"); exit(1) }
print("window \(w)")
let mid = CGPoint(x: w.midX, y: w.midY)
let phase = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "all"

if phase == "all" || phase == "draw" || phase == "moves" {
    // Moves 2-4 ms apart, a wheel every 4th, a click every 50th: the page
    // scrolls and draws throughout.
    for k in 0..<1500 {
        let p = CGPoint(x: mid.x + CGFloat(k % 60), y: mid.y + CGFloat((k / 60) % 20))
        move(p)
        if k % 4 == 0 && phase != "moves" { wheel(k % 400 < 200 ? -6 : 6) }
        if k % 50 == 25 { down(p); usleep(2000); up(p) }
        usleep(useconds_t(2000 + (k % 3) * 1000))
    }
}
if phase == "all" || phase == "resize" {
    // A resize drag of the bottom-right corner: the surface reconfigured
    // at each step, moves through it all along.
    let corner = CGPoint(x: w.maxX - 2, y: w.maxY - 2)
    move(corner); usleep(50_000)
    down(corner); usleep(50_000)
    for k in 0..<600 {
        let d = CGFloat(k % 200 < 100 ? k % 100 : 100 - k % 100) * 2
        drag(CGPoint(x: corner.x + d, y: corner.y + d))
        // A key (Shift, which types nothing) taps through it: input the
        // window takes while its surface is reconfigured.
        post(CGEvent(keyboardEventSource: nil, virtualKey: 56, keyDown: k % 2 == 0))
        if k % 2 == 1 { wheel(k % 200 < 100 ? -6 : 6) }
        usleep(4000)
    }
    up(CGPoint(x: corner.x, y: corner.y))
}
print("done")
