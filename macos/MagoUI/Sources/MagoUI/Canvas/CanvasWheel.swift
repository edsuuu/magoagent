import AppKit

/// What a wheel event does to the canvas (egui's in src/app/canvas/wheel.rs): a trackpad's swipe keeps the meaning it
/// began with while the fingers are on it, a mouse's notch has its own, and the momentum macOS sends after a zoom's swipe
/// (Cmd let go by then) is dropped instead of panning the canvas away from under the pointer.
struct CanvasWheel {
    enum Action { case zoom, pan, drop }

    /// The swipe (or the last notch) zoomed.
    private var zooms = false

    /// `zoomKey`: Cmd held, or the wheel itself pressed (dragging it still pans).
    mutating func action(phase: NSEvent.Phase, momentum: NSEvent.Phase, zoomKey: Bool) -> Action {
        if !momentum.isEmpty {
            return zoomKey ? .zoom : zooms ? .drop : .pan
        }
        if phase.isEmpty || phase.contains(.began) || phase.contains(.mayBegin) {
            zooms = zoomKey
        } else {
            zooms = zooms || zoomKey
        }
        return zooms ? .zoom : .pan
    }
}

/// A window on the canvas (not a note: its text scrolls under the canvas's own wheel): its id and where it shows, in the
/// canvas's points.
struct CanvasWheelCard: Equatable {
    let id: String
    let rect: CGRect
}

extension CanvasWheel {
    /// The window at `point`, the topmost (`cards` in paint order), or nil over the bare canvas.
    static func card(at point: CGPoint, in cards: [CanvasWheelCard]) -> String? {
        cards.last { $0.rect.contains(point) }?.id
    }

    /// Whether the canvas takes the wheel, the pinch and a pan at `point` from the window there: only the window last
    /// clicked (`owner`) keeps them for itself.
    static func canvasTakes(at point: CGPoint, cards: [CanvasWheelCard], owner: String?) -> Bool {
        guard let card = card(at: point, in: cards) else { return false }
        return card != owner
    }
}
