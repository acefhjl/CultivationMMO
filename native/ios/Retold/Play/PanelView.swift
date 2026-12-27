import SwiftUI

/// A single overlay for touch, directional input and connected controllers.
/// Its selection and all actions live in the same state machine as the field.
struct PanelView: View {
    let panel: PlayPanel
    let game: Game
    let select: (Int) -> Void
    let edit: (String, String, UInt32) -> Bool
    let openSaves: () -> Void
    let leave: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var player = ""
    @State private var rival = ""
    @State private var cash = ""
    @State private var invalid = false
    @State private var replace = false
    @FocusState private var input: Int?
    private var accent: Color { game.colors[0] }
    private var home: Bool { panel.mode == "Title" }
    private var naming: Bool { panel.mode == "Name" || panel.mode == "Editor" }
    private var battle: Bool { panel.foe != nil }
    private var notice: Bool { !panel.log.isEmpty }
    private var heading: String { notice && panel.title.isEmpty ? "Field notes" : panel.title }
    private var titleCaption: String { home ? "CARTRIDGE  /  \(game.name.uppercased())" : "\(game.name.uppercased())  /  RETOLD" }
    var body: some View {
        ZStack {
            Color(red: 0.049, green: 0.055, blue: 0.082).ignoresSafeArea()
            RadialGradient(colors: [accent.opacity(home ? 0.37 : 0.16), .clear], center: .topTrailing, startRadius: 0, endRadius: 440).ignoresSafeArea()
            VStack(spacing: 0) {
                navigation.padding(.bottom, 14)
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            if home { titleArt }
                            Text(heading).font(.system(size: home ? 52 : 34, weight: .heavy, design: .rounded))
                                .tracking(-1.2).accessibilityAddTraits(.isHeader).accessibilityIdentifier("panel-heading").id("heading")
                            if !home && !panel.subtitle.isEmpty {
                                Text(panel.subtitle).font(.subheadline.monospaced().bold()).foregroundStyle(.secondary)
                            }
                            if let foe = panel.foe, let lead = panel.lead {
                                VStack(spacing: 10) {
                                    health(foe, label: "OPPONENT", tint: .orange)
                                    health(lead, label: "YOUR LEAD", tint: .mint)
                                }
                            }
                            if panel.mode == "Heal", !notice { careRoster }
                            if notice {
                                Text(panel.log.joined(separator: "\n")).font(.body.weight(.medium)).lineSpacing(5)
                                    .frame(maxWidth: .infinity, alignment: .leading).padding(18)
                                    .background(.white.opacity(0.065), in: RoundedRectangle(cornerRadius: 18))
                                primary("Continue") { select(0) }
                            } else if naming {
                                fields
                            } else {
                                if !panel.body.isEmpty {
                                    Text(panel.body).font(panel.mode == "Intro" ? .body : .body.monospaced()).lineSpacing(5)
                                        .frame(maxWidth: .infinity, alignment: .leading).padding(18)
                                        .background(.white.opacity(0.065), in: RoundedRectangle(cornerRadius: 18))
                                }
                                VStack(spacing: 8) {
                                    ForEach(panel.rows.indices, id: \.self) { index in
                                        row(panel.rows[index], selected: index == panel.cursor) { select(index) }.id(index)
                                    }
                                }
                            }
                        }.frame(maxWidth: .infinity, alignment: .leading).padding(.bottom, 28)
                    }
                    .scrollDismissesKeyboard(.interactively)
                    .onChange(of: panel.cursor) { _, index in proxy.scrollTo(index) }
                    .onChange(of: notice) { _, _ in
                        if battle { proxy.scrollTo("heading", anchor: .top) }
                    }
                }
            }.frame(maxWidth: 540).padding(.horizontal, 22).padding(.top, 8)
        }.foregroundStyle(.white).buttonStyle(.plain)
        .onAppear { player = panel.player; rival = panel.rival; cash = String(panel.cash) }
        .confirmationDialog("Start a new game?", isPresented: $replace, titleVisibility: .visible) {
            Button("Replace auto-resume", role: .destructive, action: commit)
            Button("Cancel", role: .cancel) {}
        } message: { Text("Your manual save will stay available.") }
    }
    private var careRoster: some View {
        VStack(spacing: 14) {
            ForEach(panel.care.indices, id: \.self) { index in
                let member = panel.care[index]
                VStack(alignment: .leading, spacing: 7) {
                    HStack {
                        Text(member.title).font(.system(.headline, design: .rounded))
                        Spacer()
                        Text(member.detail).font(.caption.monospaced()).foregroundStyle(.secondary)
                    }
                    ProgressView(value: member.health ?? 0).tint((member.health ?? 0) < 0.25 ? .orange : .mint)
                }
            }
        }.padding(18).background(.white.opacity(0.065), in: RoundedRectangle(cornerRadius: 18))
    }
    private var navigation: some View {
        HStack {
            if panel.mode != "Battle" || notice {
                Button { home ? leave() : select(-1) } label: {
                    Image(systemName: home ? "square.grid.2x2.fill" : "chevron.left")
                        .font(.body.bold()).frame(width: 44, height: 44)
                        .background(.white.opacity(0.08), in: Circle())
                }.accessibilityLabel(home ? "Games" : "Back")
            } else {
                Button(action: openSaves) {
                    Label("Saves", systemImage: "bookmark.fill")
                        .font(.subheadline.bold()).padding(.horizontal, 15).frame(height: 44)
                        .background(.white.opacity(0.09), in: Capsule())
                }.accessibilityLabel("Battle saves")
            }
            Spacer()
            if battle, let turn = panel.turn {
                Text("TURN \(Int(turn) + 1)")
                    .font(.caption.monospaced().bold()).tracking(1.4)
                    .foregroundStyle(.white.opacity(0.77))
                    .accessibilityIdentifier("turn-number")
            } else {
                Text(titleCaption).font(.caption.monospaced().bold()).tracking(1.3).foregroundStyle(.white.opacity(0.78))
            }
        }
    }
    private var titleArt: some View {
        ZStack {
            ForEach(0..<5, id: \.self) { n in
                RoundedRectangle(cornerRadius: 26).stroke(.white.opacity(0.05 + Double(n) * 0.035), lineWidth: 1)
                    .frame(width: CGFloat(148 + 32 * n), height: CGFloat(96 + 22 * n)).rotationEffect(.degrees(-18))
            }
            ZStack {
                RoundedRectangle(cornerRadius: 25).fill(LinearGradient(colors: game.colors, startPoint: .topLeading, endPoint: .bottomTrailing))
                VStack(spacing: 12) {
                    Image(systemName: "cube.transparent.fill").font(.system(size: 52, weight: .medium))
                    Text(game.name.uppercased()).font(.caption.monospaced().bold()).tracking(2)
                }
            }.frame(width: 124, height: 142).overlay(RoundedRectangle(cornerRadius: 25).stroke(.white.opacity(0.25)))
                .rotationEffect(.degrees(-10)).shadow(color: accent.opacity(0.32), radius: 30, y: 14)
        }.frame(maxWidth: .infinity).frame(height: 252).accessibilityHidden(true)
    }
    private func health(_ member: PlayPanel.Row, label: String, tint: Color) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(label).font(.caption2.monospaced().bold()).tracking(1).foregroundStyle(tint)
                Spacer()
                Text(member.title).bold()
            }
            ProgressView(value: member.health ?? 0).tint(tint)
                .animation(reduceMotion ? nil : .easeOut(duration: 0.44 / Double(max(1,Settings.shared.battleSpeed))), value: member.health)
            Text(member.detail).font(.caption.monospaced()).foregroundStyle(.white.opacity(0.76))
            if !member.conditions.isEmpty {
                HStack(alignment: .firstTextBaseline, spacing: 7) {
                    Image(systemName: "waveform.path.ecg").accessibilityHidden(true)
                    Text(member.conditions.joined(separator: "  ·  "))
                        .fixedSize(horizontal: false, vertical: true)
                }
                .font(.system(.footnote, design: .rounded, weight: .semibold))
                .foregroundStyle(tint)
                .padding(.vertical, 5).padding(.horizontal, 10)
                .background(tint.opacity(0.11), in: RoundedRectangle(cornerRadius: 10))
            }
        }.padding(16).background(.white.opacity(0.06), in: RoundedRectangle(cornerRadius: 16))
    }
    private func row(_ row: PlayPanel.Row, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 14) {
                Image(systemName: row.icon).font(.system(size: 17, weight: .semibold)).frame(width: 34, height: 34)
                    .background(selected ? accent : .white.opacity(0.075), in: RoundedRectangle(cornerRadius: 11))
                VStack(alignment: .leading, spacing: 4) {
                    Text(row.title).font(.system(.headline, design: .rounded))
                    if !row.detail.isEmpty { Text(row.detail).font(.caption.monospaced()).foregroundStyle(.white.opacity(0.69)) }
                    if let hp = row.health { ProgressView(value: hp).tint(hp < 0.25 ? .orange : .mint) }
                }
                Spacer(minLength: 2)
                Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(.secondary)
            }.padding(.horizontal, 14).padding(.vertical, 12).frame(minHeight: 58)
                .background(selected ? accent.opacity(0.17) : .white.opacity(0.06), in: RoundedRectangle(cornerRadius: 17))
                .overlay(RoundedRectangle(cornerRadius: 17).stroke(selected ? accent.opacity(0.8) : .white.opacity(0.08)))
                .contentShape(Rectangle())
        }.accessibilityLabel(row.title).accessibilityValue(row.detail)
    }
    private func primary(_ label: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label).font(.headline.bold()).foregroundStyle(.black).frame(maxWidth: .infinity).padding(16)
                .background(.white, in: RoundedRectangle(cornerRadius: 17))
        }
    }
    private var fields: some View {
        VStack(spacing: 18) {
            field("Player", text: $player, id: 1)
            field("Rival", text: $rival, id: 2)
            if panel.mode == "Editor" { field("Funds", text: $cash, id: 3) }
            if invalid { Text("Use 1–7 letters or digits for each name and 0–999999 for funds.").foregroundStyle(.orange).font(.footnote) }
            primary(panel.mode == "Editor" ? "Apply changes" : "Begin") {
                input = nil
                if panel.mode == "Name" && panel.resume { replace = true } else { commit() }
            }
        }.padding(.top, 16)
    }
    private func field(_ label: String, text: Binding<String>, id: Int) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(label.uppercased()).font(.caption.monospaced().bold()).tracking(1).foregroundStyle(.secondary)
            TextField(label, text: text).textInputAutocapitalization(.characters).autocorrectionDisabled()
                .keyboardType(id == 3 ? .numberPad : .asciiCapable).focused($input, equals: id)
                .font(.title3.monospaced().bold()).padding(16).background(.white.opacity(0.08), in: RoundedRectangle(cornerRadius: 14))
                .onSubmit { input = id == 1 ? 2 : nil }.accessibilityIdentifier("field-\(id)")
        }
    }
    private func commit() {
        guard let amount = UInt32(cash) else { invalid = true; return }
        invalid = !edit(player.trimmingCharacters(in: .whitespaces), rival.trimmingCharacters(in: .whitespaces), amount)
    }
}
