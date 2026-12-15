// O estado que o Rust publica, por tópico, e as ações que a interface manda de volta.
import AppKit
import MagoBridgeC
import Observation

/// A resposta de uma ação (tópico "reply"): `text` é o que a ação disse, ou o erro quando `ok` é falso.
public struct MagoReply: Decodable, Sendable {
    public let id: UInt64
    public let ok: Bool
    public let text: String
}

@MainActor @Observable
public final class MagoStore {
    public static let shared = MagoStore()

    /// O último JSON de cada tópico, cada um observável sozinho: uma vista redesenha só quando muda um tópico que ela lê (com
    /// o dicionário observado inteiro, o "canvas" mudando a cada movimento redesenhava a moldura, os terminais e os chats).
    @ObservationIgnored private var topics: [String: TopicSlot] = [:]

    @ObservationIgnored private var callbacks: MagoCallbacks?
    @ObservationIgnored private var nextId: UInt64 = 0
    @ObservationIgnored private var waiting: [UInt64: CheckedContinuation<MagoReply, Never>] = [:]
    /// As janelas feitas pelas áreas (MagoWindow), fechadas no `stop`.
    @ObservationIgnored var windows: [NSWindow] = []

    func start(_ callbacks: MagoCallbacks) {
        self.callbacks = callbacks
    }

    func receive(topic: String, json: Data) {
        if topic == "reply" {
            guard let reply = try? JSONDecoder().decode(MagoReply.self, from: json) else { return }
            waiting.removeValue(forKey: reply.id)?.resume(returning: reply)
            return
        }
        slot(topic).json = json
        if topic == "areas", let names = try? JSONDecoder().decode([String].self, from: json) {
            Areas.start(names)
        }
        if topic == "shot", let path = try? JSONDecoder().decode(String.self, from: json) {
            shoot(path)
        }
        if topic == "script", let step = (try? JSONSerialization.jsonObject(with: json) as? [Any])?.last as? String {
            drive(step)
        }
    }

    /// A `swift …` step of the script (script.rs), in the main window's points: `click x y`, `dclick x y`, `drag x1 y1 x2 y2 ms`,
    /// `mdown x y`, `mup x y`, `move x y [held]` (the middle button), `type texto`, `key escape|return`. The events go through
    /// the window as AppKit hands them over, so SwiftUI's own hit test, buttons and gestures take them; nothing touches the
    /// person's mouse (the test window is see-through).
    private func drive(_ step: String) {
        guard let window = windows.last(where: { $0.styleMask.contains(.titled) }), let height = window.contentView?.bounds.height else { return }
        let words = step.split(separator: " ").map(String.init)
        let number = { (index: Int) in CGFloat(Double(index < words.count ? words[index] : "") ?? 0) }
        let point = { (x: CGFloat, y: CGFloat) in NSPoint(x: x, y: height - y) }
        func mouse(_ type: NSEvent.EventType, _ at: NSPoint, clicks: Int = 1, after: Double = 0) {
            DispatchQueue.main.asyncAfter(deadline: .now() + after) {
                guard let event = NSEvent.mouseEvent(with: type, location: at, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                                     windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: clicks, pressure: 1),
                      CanvasInputView.base?.monitored(event) != true else { return }
                window.sendEvent(event)
            }
        }
        switch words.first {
        case "click", "dclick":
            let at = point(number(1), number(2))
            for clicks in 1...(words[0] == "dclick" ? 2 : 1) {
                mouse(.leftMouseDown, at, clicks: clicks, after: Double(clicks - 1) * 0.1)
                mouse(.leftMouseUp, at, clicks: clicks, after: Double(clicks - 1) * 0.1 + 0.05)
            }
        case "drag":
            // a move every 16 ms along the way, `ms` in all (300 by default)
            let (from, to) = (point(number(1), number(2)), point(number(3), number(4)))
            let moves = max(2, Int((words.count > 5 ? number(5) : 300) / 16))
            mouse(.leftMouseDown, from)
            for index in 1...moves {
                let part = CGFloat(index) / CGFloat(moves)
                mouse(.leftMouseDragged, NSPoint(x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part), after: Double(index) * 0.016)
            }
            mouse(.leftMouseUp, to, after: Double(moves + 1) * 0.016)
        case "move", "mdown", "mup":
            // the middle button (the autoscroll): through the app, for its local event monitors
            let held = words[0] == "move" && words.count > 3 && words[3] == "held"
            let type: NSEvent.EventType = words[0] == "mdown" ? .otherMouseDown : words[0] == "mup" ? .otherMouseUp : held ? .otherMouseDragged : .mouseMoved
            guard let made = NSEvent.mouseEvent(with: type, location: point(number(1), number(2)), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                                windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1) else { return }
            if type == .mouseMoved { return NSApp.sendEvent(made) }
            // `cgEvent` is a copy each time it is asked: one, changed and read back
            guard let copy = made.cgEvent else { return }
            copy.setIntegerValueField(.mouseEventButtonNumber, value: 2)
            if let event = NSEvent(cgEvent: copy) { NSApp.sendEvent(event) }
        case "scroll":
            // a trackpad's swipe step of dy points over (x, y): `cmd` with Cmd held, `embalo` as the momentum macOS sends
            // after the fingers leave, `inicio` and `fim` the swipe's (or the momentum's) first and last. A wheel event made
            // here has no window: its location in the window is the one given for the screen (top-left origin on the CGEvent's side)
            let at = point(number(1), number(2))
            guard let wheel = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1, wheel1: Int32(number(3)), wheel2: 0, wheel3: 0) else { return }
            wheel.location = CGPoint(x: at.x, y: (NSScreen.screens.first?.frame.height ?? 0) - at.y)
            wheel.flags = words.contains("cmd") ? .maskCommand : []
            wheel.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
            // CGScrollPhase: began 1, changed 2, ended 4; CGMomentumScrollPhase: begin 1, continuous 2, end 3
            let momentum = words.contains("embalo")
            let phase: Int64 = words.contains("inicio") ? 1 : words.contains("fim") ? (momentum ? 3 : 4) : 2
            wheel.setIntegerValueField(momentum ? .scrollWheelEventMomentumPhase : .scrollWheelEventScrollPhase, value: phase)
            // what the window's monitor would take first (a sendEvent skips it)
            guard let event = NSEvent(cgEvent: wheel), CanvasInputView.base?.monitored(event) != true else { return }
            // AppKit hands a momentum only to the view a real swipe began on: a made-up one goes straight to the canvas
            if momentum, let canvas = CanvasInputView.base { canvas.scrollWheel(with: event) } else { window.sendEvent(event) }
        case "type":
            window.firstResponder?.insertText(words.dropFirst().joined(separator: " "))
        case "key":
            let (code, text): (UInt16, String) = words.count > 1 && words[1] == "return" ? (36, "\r") : (53, "\u{1b}")
            for type in [NSEvent.EventType.keyDown, .keyUp] {
                if let event = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                                windowNumber: window.windowNumber, context: nil, characters: text, charactersIgnoringModifiers: text,
                                                isARepeat: false, keyCode: code) { NSApp.sendEvent(event) }
            }
        default:
            NSLog("MagoUI: passo do roteiro desconhecido: %@", step)
        }
    }

    /// O `shot` do roteiro: cada janela SwiftUI na tela salva ao lado, `<shot>-swift-<n>.png`, desenhada pela própria janela
    /// (sem permissão de gravar a tela). ponytail: o que fica fora da árvore de views (o desfoque da janela) sai liso
    private func shoot(_ path: String) {
        let stem = (path as NSString).deletingPathExtension
        for (index, window) in windows.filter(\.isVisible).enumerated() {
            guard let view = window.contentView, let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { continue }
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try? bitmap.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(stem)-swift-\(index).png"))
        }
    }

    func stop() {
        for window in windows { window.close() }
        windows.removeAll()
        for (id, continuation) in waiting { continuation.resume(returning: MagoReply(id: id, ok: false, text: "a interface foi fechada")) }
        waiting.removeAll()
        callbacks = nil
    }

    /// O último JSON do tópico, sem decodificar; nil antes do primeiro.
    func json(_ topic: String) -> Data? { slot(topic).json }

    /// O lugar de um tópico, criado na primeira leitura: quem o lê antes do primeiro JSON já fica observando.
    private func slot(_ topic: String) -> TopicSlot {
        if let slot = topics[topic] { return slot }
        let slot = TopicSlot()
        topics[topic] = slot
        return slot
    }

    /// O tópico decodificado no tipo da área (`store.decode(Island.self, topic: "island")`); nil antes do primeiro.
    public func decode<T: Decodable>(_ type: T.Type, topic: String) -> T? {
        guard let json = slot(topic).json else { return nil }
        do {
            return try JSONDecoder().decode(type, from: json)
        } catch {
            NSLog("MagoUI: o tópico %@ não bate com %@: %@", topic, String(describing: type), String(describing: error))
            return nil
        }
    }

    /// Uma ação do app (as do MCP, `DrawingApp::act`, ou as de interface, "ui.*"), respondida no próximo quadro.
    public func act(_ action: String, _ args: [String: Any]? = nil) async -> MagoReply {
        let (id, failure) = post(action, args)
        if let failure { return MagoReply(id: id, ok: false, text: failure) }
        return await withCheckedContinuation { continuation in waiting[id] = continuation }
    }

    /// Uma ação sem esperar a resposta (a que vier é ignorada).
    public func send(_ action: String, _ args: [String: Any]? = nil) {
        if let failure = post(action, args).failure { NSLog("MagoUI: %@: %@", action, failure) }
    }

    /// Manda o envelope ao Rust; o id dele e, se não foi, por quê. A resposta só chega num quadro seguinte, então o
    /// `act` registra a espera depois de mandar.
    private func post(_ action: String, _ args: [String: Any]?) -> (id: UInt64, failure: String?) {
        nextId += 1
        let envelope: [String: Any] = ["id": nextId, "action": action, "args": args ?? [:]]
        guard let send = callbacks?.act else { return (nextId, "a interface não está ligada ao app") }
        guard JSONSerialization.isValidJSONObject(envelope), let json = try? JSONSerialization.data(withJSONObject: envelope) else {
            return (nextId, "os argumentos de \(action) não viram JSON")
        }
        String(decoding: json, as: UTF8.self).withCString { send($0) }
        return (nextId, nil)
    }
}

/// O último JSON de um tópico.
@MainActor @Observable final class TopicSlot {
    var json: Data?
}
