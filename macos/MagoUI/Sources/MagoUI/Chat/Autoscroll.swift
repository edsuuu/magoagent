// The middle button's autoscroll over a conversation, as browsers do it: a click leaves a mark and the conversation
// scrolls towards the pointer's side of it, faster the further; any click, Esc or the wheel turn it off. Held and dragged,
// it lasts while held. The egui chat's is src/app/chat/autoscroll.rs, with the same numbers (its speed has the test).
import AppKit
import SwiftUI

/// Behind the messages, inside their scroll view: hears the middle click over it and scrolls it. The canvas's middle
/// button (CanvasInput) never gets that click.
struct Autoscroll: NSViewRepresentable {
    /// On while it scrolls: the conversation doesn't jump to its end meanwhile.
    let state: AutoscrollState

    func makeNSView(context: Context) -> AutoscrollView { AutoscrollView(state: state) }
    func updateNSView(_ view: AutoscrollView, context: Context) {}
    static func dismantleNSView(_ view: AutoscrollView, coordinator: ()) { view.detach() }
}

@MainActor final class AutoscrollState {
    var on = false
}

final class AutoscrollView: NSView {
    private static let deadZone: CGFloat = 12

    private let state: AutoscrollState
    private var starts: Any?
    private var stops: Any?
    private var timer: Timer?
    private var mark: AutoscrollMark?
    /// Window points: where the click was and where the pointer is.
    private var origin = CGPoint.zero
    private var pointer = CGPoint.zero
    private var dragged = false
    private var ticked = 0.0

    init(state: AutoscrollState) {
        self.state = state
        super.init(frame: .zero)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError() }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        detach()
        guard window != nil else { return }
        starts = NSEvent.addLocalMonitorForEvents(matching: .otherMouseDown) { [weak self] event in
            let taken = MainActor.assumeIsolated { self?.start(event) ?? false }
            return taken ? nil : event
        }
    }

    func detach() {
        stop()
        if let starts { NSEvent.removeMonitor(starts) }
        starts = nil
    }

    /// A middle click over this conversation, with somewhere to scroll, turns it on; true when taken.
    private func start(_ event: NSEvent) -> Bool {
        guard timer == nil, event.buttonNumber == 2, let window, event.window === window, let scroll = enclosingScrollView,
              let document = scroll.documentView, document.frame.height > scroll.contentView.bounds.height + 0.5,
              let content = window.contentView,
              // the view the click lands on: a card or a panel over the conversation keeps it
              let hit = content.hitTest(content.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow),
              hit.isDescendant(of: scroll)
        else { return false }
        origin = event.locationInWindow
        pointer = origin
        dragged = false
        state.on = true
        window.acceptsMouseMovedEvents = true

        let mark = AutoscrollMark(frame: CGRect(x: 0, y: 0, width: 30, height: 30))
        let center = content.convert(origin, from: nil)
        mark.setFrameOrigin(CGPoint(x: center.x - 15, y: center.y - 15))
        content.addSubview(mark)
        self.mark = mark

        // added now, so it hears before the others (Esc is this one's, not the box's)
        let events: NSEvent.EventTypeMask = [.leftMouseDown, .rightMouseDown, .otherMouseDown, .otherMouseDragged, .otherMouseUp,
                                             .mouseMoved, .leftMouseDragged, .scrollWheel, .keyDown]
        stops = NSEvent.addLocalMonitorForEvents(matching: events) { [weak self] event in
            let taken = MainActor.assumeIsolated { self?.hear(event) ?? false }
            return taken ? nil : event
        }
        ticked = CACurrentMediaTime()
        // only while it is on; in the common modes, to run while a button is held too
        let timer = Timer(timeInterval: 1.0 / 60, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.tick() } }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
        return true
    }

    /// While on; true when the event goes no further.
    private func hear(_ event: NSEvent) -> Bool {
        guard event.window === window else { return false }
        switch event.type {
        case .mouseMoved, .leftMouseDragged:
            pointer = event.locationInWindow
            return false
        case .otherMouseDragged:
            pointer = event.locationInWindow
            if abs(pointer.y - origin.y) > Self.deadZone { dragged = true }
            return true
        case .otherMouseUp:
            if dragged { stop() }
            return true
        case .keyDown:
            guard event.keyCode == 53 else { return false }
            stop()
            return true
        default:
            // a click or the wheel
            stop()
            return true
        }
    }

    private func tick() {
        let now = CACurrentMediaTime()
        let seconds = min(now - ticked, 0.1)
        ticked = now
        guard let window, window.isVisible, let scroll = enclosingScrollView, let document = scroll.documentView else { return stop() }
        // the window's points go up; the pointer below the mark scrolls down
        let distance = origin.y - pointer.y
        let past = max(abs(distance) - Self.deadZone, 0)
        let speed = min(past * (6 + past * 0.04), 6000) * (distance < 0 ? -1 : 1)
        (speed < 0 ? NSCursor.resizeUp : speed > 0 ? NSCursor.resizeDown : NSCursor.resizeUpDown).set()
        guard speed != 0 else { return }
        let clip = scroll.contentView
        // a card on the canvas is drawn at the canvas's zoom: the speed is the screen's
        let zoom = abs(clip.convert(CGSize(width: 0, height: 1), to: nil).height)
        var bounds = clip.bounds
        bounds.origin.y += (document.isFlipped ? 1 : -1) * speed * seconds / (zoom > 0 ? zoom : 1)
        clip.scroll(to: clip.constrainBoundsRect(bounds).origin)
        scroll.reflectScrolledClipView(clip)
    }

    private func stop() {
        guard timer != nil else { return }
        timer?.invalidate()
        timer = nil
        if let stops { NSEvent.removeMonitor(stops) }
        stops = nil
        mark?.removeFromSuperview()
        mark = nil
        state.on = false
        NSCursor.arrow.set()
    }
}

/// The mark where the click was: a ring with an arrow up, one down and a dot.
private final class AutoscrollMark: NSView {
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func draw(_ dirtyRect: NSRect) {
        let ring = NSBezierPath(ovalIn: bounds.insetBy(dx: 1, dy: 1))
        NSColor.windowBackgroundColor.setFill()
        ring.fill()
        NSColor.secondaryLabelColor.setStroke()
        ring.stroke()
        NSColor.labelColor.setFill()
        let center = CGPoint(x: bounds.midX, y: bounds.midY)
        NSBezierPath(ovalIn: CGRect(x: center.x - 2, y: center.y - 2, width: 4, height: 4)).fill()
        for way: CGFloat in [-1, 1] {
            let arrow = NSBezierPath()
            arrow.move(to: CGPoint(x: center.x, y: center.y + 11 * way))
            arrow.line(to: CGPoint(x: center.x - 4, y: center.y + 6 * way))
            arrow.line(to: CGPoint(x: center.x + 4, y: center.y + 6 * way))
            arrow.close()
            arrow.fill()
        }
    }
}
