// Ditar in the box (chat/composer.rs): the microphone left of send. A click turns it on and off through the same action
// as the MCP (`voice_call` dictate_on / dictate_off); Rust hears, writes what is said into the box's draft (it comes
// back through `draftSeq`) and sends the topic "dictation" while it is on.
import SwiftUI

/// The topic "dictation" (chat/native `DictationTopic`): null while off.
struct DictationState: Decodable, Equatable {
    /// Listening (blue); false while the microphone or the voice model gets ready (grey).
    let ready: Bool
    /// What the empty box says: "Preparando o microfone…", "Baixando o modelo de voz… 40%", "Ouvindo…", "Transcrevendo…".
    let hint: String
    /// The microphone's level, 0 to 1, already as the bars show it.
    let level: Double
}

struct DictateButton: View {
    let dictation: DictationState?
    @Environment(\.chatLook) private var look

    var body: some View {
        let on = dictation != nil
        let ready = dictation?.ready == true
        HStack(spacing: 10) {
            if let dictation, dictation.ready { LevelBars(level: dictation.level) }
            Button {
                MagoStore.shared.send("voice_call", ["state": on ? "dictate_off" : "dictate_on"])
            } label: {
                Image(systemName: "mic")
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(ready ? Color.white : on ? look.text : look.soft)
                    .frame(width: 32, height: 32)
                    .background(Circle().fill(ready ? ChatLook.blue : on ? look.raised : .clear))
                    .contentShape(Circle())
            }
            .buttonStyle(HoverGround(radius: 16, color: look.hover))
            .help(on ? (ready ? "Só falar agora" : "Parar de ditar") : "Ditar")
            .accessibilityLabel(on ? "Parar de ditar" : "Ditar")
        }
    }
}

/// The microphone's level live, five blue bars (composer.rs): each its own sway, the middle ones tallest.
private struct LevelBars: View {
    let level: Double
    private static let weights = [0.55, 0.8, 1.0, 0.8, 0.55]

    var body: some View {
        TimelineView(.animation) { context in
            let time = context.date.timeIntervalSinceReferenceDate
            HStack(spacing: 2) {
                ForEach(0..<5, id: \.self) { bar in
                    let sway = (sin(time * 9 + Double(bar) * 1.7) * 0.5 + 0.5) * 0.6 + 0.4
                    RoundedRectangle(cornerRadius: 1.5)
                        .fill(ChatLook.blue)
                        .frame(width: 3, height: 3 + 15 * level * sway * Self.weights[bar])
                }
            }
        }
        .frame(height: 18)
        .accessibilityHidden(true)
    }
}
