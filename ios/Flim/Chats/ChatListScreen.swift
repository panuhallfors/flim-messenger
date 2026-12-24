// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// The home screen (decision 010, board S10). A chat opens as a popup over it (decision 011).
struct ChatListScreen: View {
    @Bindable var model: ChatListModel
    let search: SearchModel
    let openChat: (String, CGRect?) -> Void
    let openSettings: () -> Void
    let newChat: () -> Void
    @State private var rowFrames: [String: CGRect] = [:]
    @State private var searching = false
    @State private var deleting: ChatRow?
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .bottom) {
            Canvas()
            VStack(spacing: 0) {
                header
                // Filters appear once there are chats to filter.
                if !model.isJustLinked { filters }
                GeometryReader { proxy in
                    ScrollView {
                        VStack(spacing: 0) {
                            if model.isEmpty && model.sync == .done { emptyState } else if !model.rows.isEmpty { list }
                            if model.isJustLinked {
                                syncPlaceholder.frame(maxHeight: .infinity).transition(.opacity)
                            } else if model.sync != .done {
                                SyncIndicator(text: model.sync == .slow ? "sync.waitingForPhone" : "sync.syncing", spoken: spokenSync)
                                    .transition(.opacity)
                            }
                            Color.clear.frame(height: 90)
                        }
                        .frame(minHeight: model.isJustLinked ? proxy.size.height : nil, alignment: .top)
                    }
                }
                .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: model.sync)
            }
            bottomBar
        }
        .onPreferenceChange(RowFramesKey.self) { rowFrames = $0 }
        .confirmationDialog(
            "chats.deleteForMe.message", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible
        ) {
            Button("chats.deleteForMe", role: .destructive) {
                if let row = deleting { Task { await model.delete(row) } }
                deleting = nil
            }
            Button("common.cancel", role: .cancel) { deleting = nil }
        }
        .onChange(of: model.sync) { _, sync in
            if sync != .done { AccessibilityNotification.Announcement(String(localized: spokenSync)).post() }
        }
        .sheet(isPresented: $searching) { SearchScreen(model: search, open: { id in searching = false; openChat(id, nil) }) }
    }

    private var spokenSync: String.LocalizationValue {
        model.sync == .slow ? "sync.spoken.slow" : "sync.spoken"
    }

    /// The space below Note to Self right after linking (boards S10b and S10d).
    private var syncPlaceholder: some View {
        let slow = model.sync == .slow
        return VStack(spacing: 0) {
            Image(systemName: "message").font(.system(size: 26)).foregroundStyle(Color(palette.icon))
                .frame(width: 64, height: 64).glass(in: Circle()).accessibilityHidden(true)
            Text(slow ? "sync.slow.title" : "sync.title").font(.system(size: 17, weight: .semibold)).padding(.top, 16)
            Text(slow ? "sync.slow.message" : "sync.message")
                .font(.system(size: 15)).foregroundStyle(Color(palette.textSecondary)).padding(.top, 6)
                .fixedSize(horizontal: false, vertical: true)
            SyncIndicator(text: slow ? "sync.still" : "sync.syncing", spoken: spokenSync)
        }
        .multilineTextAlignment(.center)
        .padding(.horizontal, 40).padding(.vertical, 24)
    }

    private var header: some View {
        VStack(spacing: 14) {
            HStack(spacing: 12) {
                Button(action: openSettings) {
                    AvatarView(content: .initials(""), size: 40)
                        .overlay { Image(systemName: "gearshape").font(.system(size: 16)).foregroundStyle(Color(palette.avatarForeground)) }
                        .overlay { Circle().strokeBorder(Color(palette.surfaceBorder), lineWidth: 3.5) }
                }
                .accessibilityLabel("settings.title")
                Text("chats.title").font(.flim(Typography.largeTitle)).tracking(Typography.largeTitle.tracking).accessibilityAddTraits(.isHeader)
                Spacer()
            }
            .padding(.horizontal, Metrics.screenMargin).padding(.top, 10)
            RainbowLine()
        }
    }

    private var filters: some View {
        HStack(spacing: 8) {
            ForEach(model.visibleFilters, id: \.self) { filter in
                FilterPill(title: LocalizedStringKey(Self.key(filter)), selected: model.filter == filter) {
                    Task { await model.toggle(filter) }
                }
            }
            Spacer()
        }
        .padding(.horizontal, Metrics.screenMargin).padding(.top, 14)
    }

    static func key(_ filter: ChatListModel.Filter) -> String {
        switch filter {
        case .unread: "chats.filter.unread"
        case .groups: "chats.filter.groups"
        case .requests: "chats.filter.requests"
        }
    }

    private var list: some View {
        Card {
            ForEach(Array(model.rows.enumerated()), id: \.element.id) { index, row in
                if index > 0 { RowDivider() }
                Button { openChat(row.id, rowFrames[row.id]) } label: { ChatRowView(row: row) }
                    .buttonStyle(.plain)
                    .reportsRowFrame(chatID: row.id)
                    .contextMenu {
                        Button("chats.markRead", systemImage: "checkmark.circle") { Task { await model.markRead(row) } }
                        Button("common.delete", systemImage: "trash", role: .destructive) {
                            if row.isRequest { Task { await model.delete(row) } } else { deleting = row }
                        }
                    }
            }
        }
        .padding(.top, 14)
    }

    private var emptyState: some View {
        VStack(spacing: 8) {
            Text("chats.empty.title").font(.system(size: 17, weight: .semibold))
            Text("chats.empty.message").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center)
        }
        .padding(40).frame(maxWidth: .infinity)
    }

    /// Search and new chat stay at the bottom, where the thumb is.
    private var bottomBar: some View {
        HStack(spacing: 10) {
            Button { searching = true } label: {
                HStack(spacing: 9) {
                    Image(systemName: "magnifyingglass").foregroundStyle(Color(palette.textSecondary))
                    Text("chats.search").foregroundStyle(Color(palette.textSecondary))
                    Spacer()
                }
                .font(.system(size: 16.5)).padding(.horizontal, 16).frame(height: Metrics.BottomBar.height).glass(in: Capsule())
            }
            .buttonStyle(.plain)
            GlassCircleButton(systemImage: "square.and.pencil", label: "chats.newChat", size: Metrics.BottomBar.height, action: newChat)
        }
        .padding(.horizontal, Metrics.screenMargin).padding(.bottom, 10)
    }
}

/// A small turning ring and a line: sync is going on. The ring is still with Reduce Motion.
struct SyncIndicator: View {
    let text: LocalizedStringKey
    let spoken: String.LocalizationValue
    @State private var turned = false
    @Environment(\.palette) private var palette
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        HStack(spacing: 8) {
            ZStack {
                Circle().stroke(Color(palette.divider), lineWidth: 2)
                Circle().trim(from: 0, to: 0.25).stroke(Color(palette.textSecondary), style: StrokeStyle(lineWidth: 2, lineCap: .round))
                    .rotationEffect(.degrees(turned ? 270 : -90))
            }
            .frame(width: 13, height: 13)
            Text(text).font(.system(size: 13.5)).foregroundStyle(Color(palette.textSecondary))
        }
        .padding(.top, 18).padding(.horizontal, Metrics.screenMargin)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(String(localized: spoken))
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(.linear(duration: 1.1).repeatForever(autoreverses: false)) { turned = true }
        }
    }
}

/// Search (board S11): the field at the bottom, results in three groups.
struct SearchScreen: View {
    @Bindable var model: SearchModel
    let open: (String) -> Void
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    if model.searched && model.results.isEmpty {
                        Text("search.nothing").foregroundStyle(Color(palette.textSecondary)).padding(.top, 40).frame(maxWidth: .infinity)
                    }
                    if !model.results.contacts.isEmpty {
                        section("search.people") {
                            ForEach(model.results.contacts) { contact in
                                Button { open(contact.chatID) } label: {
                                    HStack(spacing: 13) {
                                        AvatarView(content: .initials(contact.name.initials))
                                        Text(Words.name(contact.name)).font(.flim(Typography.rowName))
                                        Spacer()
                                    }.padding(12)
                                }.buttonStyle(.plain)
                            }
                        }
                    }
                    if !model.results.groups.isEmpty {
                        section("search.groups") {
                            ForEach(model.results.groups) { group in
                                Button { open(group.id) } label: {
                                    HStack(spacing: 13) {
                                        AvatarView(content: .group)
                                        Text(Words.name(group.name)).font(.flim(Typography.rowName))
                                        Spacer()
                                    }.padding(12)
                                }.buttonStyle(.plain)
                            }
                        }
                    }
                    if !model.results.messages.isEmpty {
                        section("search.messages") {
                            ForEach(model.results.messages) { hit in
                                Button { open(hit.chatID) } label: {
                                    VStack(alignment: .leading, spacing: 3) {
                                        HStack {
                                            Text(Words.name(hit.chatName)).font(.flim(Typography.rowName))
                                            Spacer()
                                            Text(Words.time(hit.time)).font(.flim(Typography.timestamp)).foregroundStyle(Color(palette.textTimestamp))
                                        }
                                        Text(hit.body).font(.flim(Typography.preview)).foregroundStyle(Color(palette.textSecondary)).lineLimit(2)
                                    }.padding(12)
                                }.buttonStyle(.plain)
                            }
                        }
                    }
                }
                .padding(.top, 20)
            }
            HStack(spacing: 10) {
                HStack(spacing: 9) {
                    Image(systemName: "magnifyingglass").foregroundStyle(Color(palette.textSecondary))
                    TextField("chats.search", text: Binding(get: { model.text }, set: { text in Task { await model.update(text) } }))
                        .focused($focused).submitLabel(.search)
                }
                .padding(.horizontal, 16).frame(height: Metrics.BottomBar.height).glass(in: Capsule())
                GlassCircleButton(systemImage: "xmark", label: "common.close", size: Metrics.BottomBar.height) { model.clear(); dismiss() }
            }
            .padding(.horizontal, Metrics.screenMargin).padding(.vertical, 10)
        }
        .background(Canvas())
        .onAppear { focused = true }
    }

    private func section<Content: View>(_ title: LocalizedStringKey, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.flim(Typography.sectionHeader)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
            Card { content() }
        }
    }
}

/// New chat (board S12): a new group, then contacts from A to Z. Signal's phone
/// book is the only way to find people (decision 010).
struct NewChatSheet: View {
    let contacts: [Contact]
    /// Contacts may still be missing (board S12b).
    let syncing: Bool
    let finder: any FindPeopleSource
    let open: (String) -> Void
    let newGroup: () -> Void
    @State private var text = ""
    @State private var finding: FindPersonModel?
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    struct Contact: Identifiable, Equatable {
        let id: String
        let name: String
    }

    private var filtered: [Contact] {
        text.isEmpty ? contacts : contacts.filter { $0.name.localizedCaseInsensitiveContains(text) }
    }

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "chats.newChat", close: { dismiss() })
            TextField("chats.search", text: $text).padding(.horizontal, 16).frame(height: 44).glass(in: Capsule())
                .padding(.horizontal, Metrics.screenMargin).padding(.top, 12)
            ScrollView {
                Card {
                    Button(action: newGroup) {
                        HStack(spacing: 13) {
                            AvatarView(content: .group)
                            Text("group.new").font(.flim(Typography.rowName))
                            Spacer()
                        }.padding(12)
                    }.buttonStyle(.plain)
                    RowDivider()
                    findRow("find.username", systemImage: "at", kind: .username)
                    RowDivider()
                    findRow("find.phoneNumber", systemImage: "number", kind: .phoneNumber)
                    if !filtered.isEmpty { RowDivider() }
                    ForEach(Array(filtered.enumerated()), id: \.element.id) { index, contact in
                        if index > 0 { RowDivider() }
                        Button { open(ChatKind.chatID(forPerson: contact.id)) } label: {
                            HStack(spacing: 13) {
                                AvatarView(content: .initials(DisplayName.text(contact.name).initials))
                                Text(contact.name).font(.flim(Typography.rowName))
                                Spacer()
                            }.padding(12)
                        }.buttonStyle(.plain)
                    }
                }.padding(.top, 14)
                if syncing {
                    SyncIndicator(text: "sync.contacts", spoken: "sync.spoken.contacts")
                    Text("sync.contacts.hint").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                        .multilineTextAlignment(.center).padding(.horizontal, 40).padding(.top, 6)
                }
            }
        }
        .background(Color(palette.sheetCanvas))
        .sheet(item: $finding) { model in FindPersonSheet(model: model, open: open) }
    }

    private func findRow(_ title: LocalizedStringKey, systemImage: String, kind: FindPersonModel.Kind) -> some View {
        Button { finding = FindPersonModel(kind: kind, source: finder) } label: {
            HStack(spacing: 13) {
                AvatarView(content: .initials(""))
                    .overlay { Image(systemName: systemImage).foregroundStyle(Color(palette.avatarForeground)) }
                Text(title).font(.flim(Typography.rowName))
                Spacer()
            }.padding(12)
        }.buttonStyle(.plain)
    }
}

/// One field and one lookup (decision 010).
struct FindPersonSheet: View {
    @Bindable var model: FindPersonModel
    let open: (String) -> Void
    @FocusState private var focused: Bool
    @State private var lookup: Task<Void, Never>?
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    private var username: Bool { model.kind == .username }

    private var note: LocalizedStringKey {
        switch model.state {
        case .typing, .looking: username ? "find.username.hint" : "find.phoneNumber.hint"
        case .nobody: "find.nobody"
        case .invalid: username ? "find.username.invalid" : "find.phoneNumber.invalid"
        case .failed: "find.failed"
        }
    }

    var body: some View {
        VStack(spacing: 12) {
            SheetHeader(title: username ? "find.username" : "find.phoneNumber", close: { dismiss() })
            TextField(username ? "find.username.field" : "find.phoneNumber.field", text: $model.text)
                .focused($focused)
                .textInputAutocapitalization(.never).autocorrectionDisabled()
                .keyboardType(username ? .asciiCapable : .phonePad)
                .submitLabel(.search).onSubmit(find)
                .padding(.horizontal, 18).frame(height: 50).glass(in: Capsule())
                .padding(.horizontal, Metrics.screenMargin)
            Text(note).font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                .multilineTextAlignment(.center).padding(.horizontal, 28)
            if model.state == .looking { ProgressView() }
            Spacer()
            WideButton(title: "find.action", action: find).opacity(model.canFind ? 1 : 0.4).disabled(!model.canFind)
                .padding(.horizontal, 24).padding(.bottom, 12)
        }
        .background(Color(palette.sheetCanvas))
        .onAppear { focused = true }
        .onDisappear { lookup?.cancel() }
    }

    private func find() {
        // Closing the sheet drops the answer, so no chat opens later by surprise.
        lookup = Task { if let chat = await model.find(), !Task.isCancelled { open(chat) } }
    }
}
