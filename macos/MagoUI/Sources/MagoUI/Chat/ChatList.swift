// The list of the Chats screen as Conversas draws it (chat/list/view.rs): Exibição, + (Nova conversa) and « (Recolher
// lista) on the window buttons' row, the title, the search, everything running in sections that fold (by space with its
// dot, by folder or by day), each row with its mini wizard (Luna), name and its state's dot, how long ago and its last
// line, the answers it takes right there, and a Maestro's agents folded under it (list/team.rs). A chat's ⋯ renames, shows it on the canvas or removes it,
// after asking.
import SwiftUI

struct ChatList: View {
    let list: ChatsSnapshot?
    @Binding var folded: Bool
    private let store = MagoStore.shared
    @Environment(\.chatLook) private var look
    @State private var query = ""
    @State private var renaming: ChatEntry?
    @State private var newName = ""
    @State private var removing: ChatEntry?
    /// The sections folded, by the grouping and the section's key (kept while the list is up; egui's, while the app runs).
    @State private var foldedSections: Set<String> = []
    @State private var hoveredSection: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // the window buttons' row: + and « at its right
            HStack(spacing: 4) {
                Spacer()
                if let list { DisplayMenu(list: list) }
                Button { store.send("ui.chat.new") } label: { glyph("plus") }
                    .buttonStyle(HoverGround(radius: 7, color: look.hover))
                    .help("Nova conversa")
                Button { withAnimation(.smooth(duration: 0.25)) { folded = true } } label: { glyph("chevron.left.2") }
                    .buttonStyle(HoverGround(radius: 7, color: look.hover))
                    .help("Recolher lista (⌘B)")
            }
            .frame(height: 40)
            Thick(text: "Conversas", size: 14, color: look.strong).padding(.leading, 8).padding(.top, 2)
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").font(.system(size: 13)).foregroundStyle(look.muted)
                TextField("", text: $query, prompt: Text("Buscar nos chats").foregroundStyle(look.muted))
                    .textFieldStyle(.plain)
                    .font(.app(14))
                    .foregroundStyle(look.text)
                    .onChange(of: query) { _, value in store.send("chats_view", ["query": value]) }
            }
            .padding(.horizontal, 9)
            .frame(height: 30)
            .background(RoundedRectangle(cornerRadius: 8).fill(look.hover))
            .padding(.horizontal, 2)
            .padding(.top, 8)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    // ungrouped (Exibição), an empty list is one group with no rows
                    if list?.groups.allSatisfy(\.entries.isEmpty) ?? true {
                        Text((list?.looking ?? false) || (list?.agentFilter ?? "all") != "all" ? "Nada com esse filtro." : "Nada rodando agora.")
                            .font(.app(13))
                            .foregroundStyle(look.muted)
                            .padding(.top, 12)
                    }
                    ForEach(list?.groups ?? []) { group in section(group) }
                }
                .padding(.top, 4)
                .animation(.smooth(duration: 0.2), value: list?.groups)
            }
            .scrollIndicators(.never)
        }
        .padding(.horizontal, 8)
        .padding(.bottom, 10)
        .background(RoundedRectangle(cornerRadius: 12).fill(look.panel))
        .onAppear { query = list?.filter ?? "" }
        .alert("Renomear chat", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Nome do chat", text: $newName)
            Button("Salvar") {
                if let entry = renaming { store.send("chat_rename", ["chat": entry.id, "name": newName]) }
                renaming = nil
            }
            Button("Cancelar", role: .cancel) { renaming = nil }
        }
        // Remover chat asks first (list/view.rs `remove_chat_dialog`): the conversation goes for good
        .alert("Remover chat", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), presenting: removing) { entry in
            Button("Remover", role: .destructive) { store.send("ui.chat.remove", ["chat": entry.id]) }
            Button("Cancelar", role: .cancel) {}
        } message: { entry in
            Text("\"\(entry.name)\" e toda a sua conversa serão excluídos permanentemente." + (entry.state == "working" ? " O agente que está rodando nele será parado." : ""))
        }
    }

    /// One section: its head and, open, its rows and the Maestros' teams. Its own function so Swift can type-check it.
    @ViewBuilder private func section(_ group: ChatGroup) -> some View {
        let fold = "\(list?.group ?? "")/\(group.key)"
        let looking = list?.looking ?? false
        let sectionOpen = looking || !foldedSections.contains(fold)
        groupHead(group, fold: fold, open: sectionOpen) {
            withAnimation(.smooth(duration: 0.2)) {
                if sectionOpen { foldedSections.insert(fold) } else { foldedSections.remove(fold) }
            }
        }
        if sectionOpen {
            ForEach(group.entries) { entry in
                row(entry, indent: 0)
                if !entry.team.isEmpty {
                    let open = looking || entry.teamOpen
                    if !looking { teamFold(entry, open: open) }
                    if open {
                        ForEach(entry.team) { member in row(member, indent: 18) }
                    }
                }
            }
        }
    }

    private func glyph(_ name: String) -> some View {
        Image(systemName: name).font(.system(size: 14, weight: .medium)).foregroundStyle(look.soft).frame(width: 28, height: 28).contentShape(Rectangle())
    }

    /// A section's head (view.rs `group_label`): a space's dot, its name in capitals, spaced, and the chevron that folds it
    /// at the right; none ungrouped (Exibição). A search keeps every section open.
    @ViewBuilder private func groupHead(_ group: ChatGroup, fold: String, open: Bool, toggle: @escaping () -> Void) -> some View {
        if !group.name.isEmpty {
            Button(action: toggle) {
                HStack(spacing: 5) {
                    if let color = group.color { Circle().fill(Color(rgba: color)).frame(width: 8, height: 8) }
                    Text(group.name.uppercased()).font(.app(12)).tracking(0.7).lineLimit(1)
                    Spacer(minLength: 4)
                    Image(systemName: "chevron.right").font(.system(size: 10, weight: .bold)).rotationEffect(.degrees(open ? 90 : 0)).frame(width: 14)
                        .padding(.trailing, 7)
                }
                .padding(.leading, group.color == nil ? 8 : 7)
                .padding(.bottom, 5)
                .frame(height: 28, alignment: .bottom)
                .foregroundStyle(hoveredSection == fold ? look.soft : look.muted)
                .contentShape(Rectangle())
            }
            .buttonStyle(.hand)
            .onHover { hoveredSection = $0 ? fold : nil }
            .disabled(list?.looking ?? false)
            .help(open ? "Recolher a seção" : "Mostrar a seção")
        }
    }

    /// The fold of a Maestro's agents: "3 agentes · 1 esperando", the chevron turned when open.
    private func teamFold(_ entry: ChatEntry, open: Bool) -> some View {
        Button { store.send("ui.chat.team", ["chat": entry.id, "open": !open]) } label: {
            HStack(spacing: 0) {
                Image(systemName: "chevron.right").font(.system(size: 10, weight: .bold)).foregroundStyle(look.muted).rotationEffect(.degrees(open ? 90 : 0))
                    .frame(width: 14)
                    .padding(.leading, 18 + 12)
                Text(entry.teamSummary ?? "").font(.app(12)).foregroundStyle(look.soft).lineLimit(1).padding(.leading, 7)
                Spacer(minLength: 0)
            }
            .frame(height: 26)
            .contentShape(Rectangle())
        }
        .buttonStyle(HoverGround(radius: 8, color: look.hover))
        .help(open ? "Recolher os agentes" : "Mostrar os agentes")
    }

    private func row(_ entry: ChatEntry, indent: CGFloat) -> some View {
        ListRow(entry: entry, indent: indent, compact: list?.compact ?? false, luna: list?.luna ?? true, on: list?.current == entry.id, rename: {
            newName = entry.name
            renaming = entry
        }, remove: { removing = entry })
    }
}

/// A line of the list (list/view.rs `list_row`).
private struct ListRow: View {
    let entry: ChatEntry
    let indent: CGFloat
    /// Exibição's Compacta: one line, a smaller wizard, a dot for the state; the state and the last line in the tip.
    let compact: Bool
    /// Exibição's Mostrar a Luna: off, no wizard and the name starts at the left.
    let luna: Bool
    let on: Bool
    let rename: () -> Void
    let remove: () -> Void
    private let store = MagoStore.shared
    @Environment(\.chatLook) private var look
    @State private var hovered = false

    var body: some View {
        let color = ChatLook.chip(entry.state)
        let word = ["working": "Trabalhando", "waiting": "Esperando"][entry.state] ?? "Pronto"
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Thick(text: entry.name, size: 14, color: entry.ended ? look.soft : look.strong).lineLimit(1)
                // the state's dot: blue at work, amber waiting, green done; in words in the row's tip
                Circle().fill(color).frame(width: 7, height: 7).padding(.leading, 0.5)
                Spacer(minLength: 4)
                if entry.chat && hovered {
                    Menu { menu } label: {
                        Image(systemName: "ellipsis").font(.system(size: 12, weight: .bold)).foregroundStyle(look.soft).frame(width: 24, height: 24).contentShape(Rectangle())
                    }
                    .menuStyle(.button)
                    .buttonStyle(HoverGround(radius: 6, color: look.raised))
                    .menuIndicator(.hidden)
                    .fixedSize()
                } else if !entry.ago.isEmpty {
                    Text(entry.ago).font(.app(12)).foregroundStyle(look.muted).fixedSize()
                }
            }
            .frame(height: compact ? 22 : 24)
            .padding(.top, 5)
            if !compact { Text(entry.last).font(.app(12)).foregroundStyle(look.soft).lineLimit(1).frame(height: 18).padding(.top, 2) }
            if !entry.answers.isEmpty {
                Flow(spacing: 6, lineSpacing: 6) {
                    ForEach(Array(entry.answers.enumerated()), id: \.offset) { index, answer in
                        Button { store.send("ui.chat.answer", ["chat": entry.id, "index": index]) } label: {
                            Text(answer.label).font(.app(12)).foregroundStyle(answer.main ? Color(rgb: 0x1d1d1f) : look.text).lineLimit(1)
                                .padding(.horizontal, 10)
                                .frame(height: 24)
                                .background(RoundedRectangle(cornerRadius: 6).fill(answer.main ? ChatLook.amber : look.raised))
                        }
                        .buttonStyle(.hand)
                    }
                }
                .padding(.top, 5)
                .padding(.bottom, 8)
            }
        }
        .padding(.leading, indent + (luna ? (compact ? 30 : 40) : 12))
        .padding(.trailing, 10)
        .frame(minHeight: compact ? 32 : 54, alignment: .top)
        // the wizard's middle 19 in and 25 down (compact: 15 and 16, smaller)
        .overlay(alignment: .topLeading) {
            if luna { MiniMago(key: "chat-list-\(entry.id)", color: entry.color, mago: entry.mago, size: compact ? 15 : 20)
                .frame(width: 30, height: 30)
                .padding(.leading, indent + (compact ? 0 : 4))
                .padding(.top, compact ? 1 : 10) }
        }
        .help(compact && !entry.last.isEmpty ? "\(word) · \(entry.last)" : word)
        .background(RoundedRectangle(cornerRadius: 10).fill(on ? look.surface : hovered ? look.hover : .clear))
        .contentShape(Rectangle())
        .onHover { hovered = $0 }
        .handCursor()
        .onTapGesture { store.send("ui.chat.select", ["chat": entry.id]) }
        .contextMenu { menu }
    }

    @ViewBuilder private var menu: some View {
        if entry.chat { Button("Renomear", systemImage: "pencil", action: rename) }
        Button("Mostrar no canvas", systemImage: "map") { store.send("ui.chat.on_canvas", ["chat": entry.id]) }
        if entry.chat { Button("Remover chat", systemImage: "trash", role: .destructive, action: remove) }
    }
}

/// Exibição (list/display.rs): Densidade, Agrupar, Ordenar, Agente and Mostrar a Luna, the current one checked; each
/// choice is the MCP's `set_setting` (`chat_list_*`). A dot on the button while a filter hides some agents' chats.
private struct DisplayMenu: View {
    let list: ChatsSnapshot
    private let store = MagoStore.shared
    @Environment(\.chatLook) private var look

    var body: some View {
        Menu {
            Section("Densidade") {
                choice("Confortável", on: !list.compact, "chat_list_density", "comfortable")
                choice("Compacta", on: list.compact, "chat_list_density", "compact")
            }
            Section("Agrupar") {
                choice("Sem grupos", on: !list.grouped, "chat_list_group", "off")
                ForEach([("space", "Por espaço"), ("folder", "Por pasta"), ("day", "Por dia")], id: \.0) { key, label in
                    choice(label, on: list.grouped && list.group == key, "chat_list_group", key)
                }
            }
            Section("Ordenar") {
                ForEach([("created", "Criação"), ("recent", "Recentes"), ("name", "Nome")], id: \.0) { key, label in
                    choice(label, on: list.order == key, "chat_list_order", key)
                }
            }
            Section("Agente") {
                ForEach([("all", "Todos"), ("claude", "Claude Code"), ("codex", "Codex")], id: \.0) { key, label in
                    choice(label, on: list.agentFilter == key, "chat_list_agent", key)
                }
            }
            Section { choice("Mostrar a Luna", on: list.luna, "chat_list_luna", list.luna ? "off" : "on") }
        } label: {
            Image(systemName: "slider.horizontal.3").font(.system(size: 14, weight: .medium)).foregroundStyle(look.soft).frame(width: 28, height: 28)
                .overlay(alignment: .topTrailing) {
                    if list.agentFilter != "all" { Circle().fill(ChatLook.blue).frame(width: 6, height: 6).padding(3) }
                }
                .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(HoverGround(radius: 7, color: look.hover))
        .menuIndicator(.hidden)
        .fixedSize()
        .help("Exibição")
    }

    private func choice(_ label: String, on: Bool, _ name: String, _ value: String) -> some View {
        Button { store.send("set_setting", ["name": name, "value": value]) } label: {
            if on { Label(label, systemImage: "checkmark") } else { Text(label) }
        }
    }
}

/// Lines of views that wrap when the room runs out, as egui's `horizontal_wrapped` (the chips, a row's answers).
struct Flow: Layout {
    var spacing: CGFloat
    var lineSpacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let places = arrange(subviews, width: proposal.width ?? .infinity)
        return CGSize(width: places.map(\.maxX).max() ?? 0, height: places.map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (place, view) in zip(arrange(subviews, width: bounds.width), subviews) {
            view.place(at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.minY), proposal: ProposedViewSize(place.size))
        }
    }

    private func arrange(_ subviews: Subviews, width: CGFloat) -> [CGRect] {
        var (x, y, line) = (CGFloat(0), CGFloat(0), CGFloat(0))
        return subviews.map { view in
            let size = view.sizeThatFits(.unspecified)
            if x > 0 && x + size.width > width {
                (x, y, line) = (0, y + line + lineSpacing, 0)
            }
            defer { (x, line) = (x + size.width + spacing, max(line, size.height)) }
            return CGRect(origin: CGPoint(x: x, y: y), size: size)
        }
    }
}
