import SwiftUI

/// Dúvidas (app/panes/doubts.rs): a section per agent (its name, its branch, how many answered), each question with the
/// agent's recommendation apart, the answers it suggests and a box for the person's; then Enviar respondidas, Enviar
/// todas and Descartar.
struct DoubtsBody: View {
    let agents: [DoubtAgent]
    let look: PaneLook

    var body: some View {
        if agents.isEmpty {
            Text("Nenhuma dúvida agora. Quando um agente tiver perguntas para você, elas aparecem aqui: responda e envie as respondidas ou todas de uma vez.")
                .font(.app(13)).foregroundStyle(Color(rgba: look.muted)).fixedSize(horizontal: false, vertical: true)
        }
        ForEach(agents) { agent in
            AgentDoubts(agent: agent, look: look)
        }
    }
}

/// An agent's section, open until folded.
private struct AgentDoubts: View {
    let agent: DoubtAgent
    let look: PaneLook
    @State private var open = true

    var body: some View {
        DisclosureGroup(isExpanded: $open) {
            ForEach(agent.doubts) { doubt in
                DoubtCard(doubt: doubt, look: look)
            }
            HStack(spacing: 6) {
                Button("Enviar respondidas (\(agent.answered))") { act(agent, "send", ["all": false]) }
                    .disabled(agent.answered == 0).help("Manda ao agente só as que têm resposta; as outras continuam aqui")
                Button("Enviar todas") { act(agent, "send", ["all": true]) }.help("Manda todas de uma vez; as sem resposta vão como decisão do agente")
                Button("Descartar") { act(agent, "discard") }.help("Tira estas dúvidas da tela sem mandar nada")
            }
            .buttonStyle(PaneButtonStyle(look: look))
        } label: {
            (Text(agent.name).font(.app(13.5))
                + Text(agent.branch.isEmpty ? "" : "   ramo \(agent.branch)").font(.code(12)).foregroundColor(Color(rgba: look.muted))
                + Text("   \(agent.answered) de \(agent.doubts.count) respondidas").font(.app(12)).foregroundColor(Color(rgba: look.muted)))
        }
    }

    private func act(_ agent: DoubtAgent, _ action: String, _ args: [String: Any] = [:]) {
        paneVerb("doubt", args.merging(["action": action, "agent": agent.id]) { mine, _ in mine })
    }
}

private struct DoubtCard: View {
    let doubt: DoubtRow
    let look: PaneLook
    @State private var answer = ""
    @State private var open: Bool?

    private var muted: Color { Color(rgba: look.muted) }
    private var answered: Bool { !doubt.answer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        DisclosureGroup(isExpanded: Binding(get: { open ?? !answered }, set: { open = $0 })) {
            VStack(alignment: .leading, spacing: 6) {
                if !doubt.recommendation.isEmpty {
                    DisclosureGroup {
                        Text(doubt.recommendation).font(.app(12.5)).italic().foregroundStyle(muted).fixedSize(horizontal: false, vertical: true)
                            .padding(6).frame(maxWidth: .infinity, alignment: .leading)
                            .background(Color(rgba: look.field), in: RoundedRectangle(cornerRadius: 6))
                    } label: {
                        Text("Recomendação do agente").font(.app(12)).italic().foregroundStyle(muted)
                    }
                }
                if !doubt.options.isEmpty {
                    Text("Escolha uma resposta").font(.app(11.5)).foregroundStyle(muted)
                    FlowOptions(options: doubt.options, picked: doubt.answer.trimmingCharacters(in: .whitespacesAndNewlines), look: look) { option in
                        answer = option
                    }
                }
                TextField("", text: $answer, prompt: Text(doubt.options.isEmpty ? "Sua resposta…" : "Ou escreva a sua resposta…").foregroundStyle(muted), axis: .vertical)
                    .paneField(look)
                    .synced(doubt.answer, $answer) { paneVerb("doubt", ["action": "answer", "id": doubt.id, "text": $0]) }
            }
        } label: {
            (Text(doubt.question).font(.app(13)) + Text(answered ? "\n→ \(doubt.answer.trimmingCharacters(in: .whitespacesAndNewlines))" : "").font(.app(12)).foregroundColor(muted))
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(10)
        .background(Color(rgba: look.field).opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
    }
}

/// The answers an agent suggests, as buttons; the one picked lit.
private struct FlowOptions: View {
    let options: [String]
    let picked: String
    let look: PaneLook
    let pick: (String) -> Void

    var body: some View {
        // ponytail: one button per line; a wrapping layout when the options are many and short
        VStack(alignment: .leading, spacing: 4) {
            ForEach(options, id: \.self) { option in
                Button(option) { pick(option) }
                    .buttonStyle(PaneButtonStyle(look: look))
                    .overlay(RoundedRectangle(cornerRadius: 6).stroke(Color(rgba: look.accent), lineWidth: option == picked ? 1.5 : 0))
            }
        }
    }
}
