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
