// A roda e a pinça do canvas no Swift (Sources/MagoUI/Canvas/CanvasWheel.swift), sem alvo de testes (as Command Line
// Tools não trazem XCTest nem Testing). Rodar da raiz do repo:
//   swiftc -swift-version 6 macos/MagoUI/Sources/MagoUI/Canvas/CanvasWheel.swift macos/MagoUI/Checks/canvas-wheel/main.swift -o /tmp/canvas-wheel && /tmp/canvas-wheel
import AppKit

func check(_ ok: Bool, _ what: String) {
    precondition(ok, what)
}

// the momentum after a Cmd swipe's zoom is dropped, not panned
var wheel = CanvasWheel()
check(wheel.action(phase: .began, momentum: [], zoomKey: true) == .zoom, "Cmd + swipe zooms")
check(wheel.action(phase: .changed, momentum: [], zoomKey: false) == .zoom, "Cmd let go mid-swipe: still a zoom")
check(wheel.action(phase: .ended, momentum: [], zoomKey: false) == .zoom, "its end")
check(wheel.action(phase: [], momentum: .began, zoomKey: false) == .drop, "its momentum, without Cmd, is dropped")
check(wheel.action(phase: [], momentum: .changed, zoomKey: false) == .drop, "all of it")
check(wheel.action(phase: .began, momentum: [], zoomKey: false) == .pan, "a new swipe pans")
check(wheel.action(phase: [], momentum: .changed, zoomKey: false) == .pan, "and so does its momentum")

// a mouse's notch: it zooms while the wheel is pressed
check(wheel.action(phase: [], momentum: [], zoomKey: false) == .pan, "a notch pans")
check(wheel.action(phase: [], momentum: [], zoomKey: true) == .zoom, "with the wheel pressed it zooms")
check(wheel.action(phase: [], momentum: [], zoomKey: false) == .pan, "let go, it pans again")

// over a window not last clicked the canvas takes the wheel; the topmost window counts
let cards = [CanvasWheelCard(id: "term", rect: CGRect(x: 0, y: 0, width: 100, height: 100)),
             CanvasWheelCard(id: "arvore", rect: CGRect(x: 50, y: 50, width: 100, height: 100))]
check(CanvasWheel.canvasTakes(at: CGPoint(x: 10, y: 10), cards: cards, owner: nil), "a terminal not clicked")
check(!CanvasWheel.canvasTakes(at: CGPoint(x: 10, y: 10), cards: cards, owner: "term"), "the clicked terminal keeps it")
check(CanvasWheel.canvasTakes(at: CGPoint(x: 70, y: 70), cards: cards, owner: "term"), "the tree over the clicked terminal")
check(!CanvasWheel.canvasTakes(at: CGPoint(x: 70, y: 70), cards: cards, owner: "arvore"), "the clicked tree keeps it")
check(!CanvasWheel.canvasTakes(at: CGPoint(x: 300, y: 300), cards: cards, owner: nil), "the bare canvas already has it")
print("canvas-wheel: ok")
