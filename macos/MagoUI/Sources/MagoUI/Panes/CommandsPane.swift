import SwiftUI

/// Comandos (app/panes/commands.rs): the terminals kept off the canvas, a row each that opens like an accordion on the
/// terminal's own view, with Parar, Reiniciar and Levar para o canvas.
struct CommandsBody: View {
    let rows: [CommandRow]
    let look: PaneLook

    var body: some View {
        if rows.isEmpty {
            Text("Nenhum comando agora. Os terminais que os agentes abrem para rodar testes ou servidores ficam aqui, sem ocupar o canvas; no menu de um terminal do canvas, Mover para Comandos traz ele para cá.")
                .font(.app(13)).foregroundStyle(Color(rgba: look.muted)).fixedSize(horizontal: false, vertical: true)
        }
        ForEach(rows) { row in
            CommandCard(row: row, look: look)
        }
    }
}

private struct CommandCard: View {
    let row: CommandRow
    let look: PaneLook

    private var muted: Color { Color(rgba: look.muted) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: "triangle.fill").font(.system(size: 7)).foregroundStyle(muted).rotationEffect(.degrees(row.open ? 180 : 90))
                Text(row.name).font(.system(size: 13.5, weight: .semibold)).lineLimit(1)
                Spacer(minLength: 8)
                Circle().fill(Color(rgba: row.color)).frame(width: 7, height: 7)
                Text(row.state).font(.app(11.5)).foregroundStyle(muted)
            }
            .frame(height: 20)
            .contentShape(Rectangle())
            .handCursor()
            .onTapGesture { act("toggle") }
            .help(row.open ? "Recolher" : "Mostrar a saída")
            Text(row.command).font(.code(11.5)).lineLimit(1).truncationMode(.tail)
            Text(row.folder).font(.app(11.5)).foregroundStyle(muted).lineLimit(1).truncationMode(.middle)
            if row.open {
                Group {
                    if let terminal = MagoViews.terminal { terminal(row.id) } else { Text("Abrindo…").font(.app(12)).foregroundStyle(muted) }
                }
                .frame(height: 340)
                HStack(spacing: 6) {
                    Button("Parar") { act("stop") }.disabled(!row.running).help("Manda Ctrl+C ao comando")
                    Button("Reiniciar") { act("restart") }.help("O shell e o comando começam de novo")
                    Button("Levar para o canvas") { act("canvas") }.help("Vira um cartão de terminal no canvas, o mesmo shell")
                }
                .buttonStyle(PaneButtonStyle(look: look))
            }
        }
        .padding(10)
        .background(Color(rgba: look.field), in: RoundedRectangle(cornerRadius: 8))
    }

    private func act(_ action: String) { paneVerb("command", ["id": row.id, "action": action]) }
}
