// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// A chat on the screen, with where it grew from (decision 011).
private struct OpenChat: Identifiable {
    let id: String
    let origin: Origin
    let model: ConversationModel
    let trust: TrustModel
    let info: ChatInfoModel
    let recording: RecordingModel
}

/// The chat list with a chat opening over it as a popup (decisions 010 and 011).
struct HomeScreen: View {
    let environment: AppEnvironment
    @State private var list: ChatListModel
    @State private var search: SearchModel
    @State private var open: OpenChat?
    /// A recording paused by leaving a chat stays here, as a draft, until the chat is opened again.
    @State private var recordings: [String: RecordingModel] = [:]
    @State private var showingNewChat = false
    @State private var showingNewGroup = false
    @State private var groupPeople: [Person] = []
    @State private var contacts: [NewChatSheet.Contact] = []
    @State private var showingInfo = false
    @State private var showingSettings = false
    @State private var showingTranscription = false
    @State private var setup: TranscriptionSetupModel
    @AppStorage("transcriptionAsked") private var transcriptionAsked = false
    @Environment(\.scenePhase) private var scenePhase
    @State private var settings: SettingsModel
    @State private var calls: CallBannerModel
    @Environment(\.palette) private var palette

    init(environment: AppEnvironment) {
        self.environment = environment
        _list = State(initialValue: ChatListModel(source: environment.core))
        _search = State(initialValue: SearchModel(source: environment.core))
        _settings = State(initialValue: SettingsModel(source: environment.core))
        _setup = State(initialValue: environment.briefs.setup())
        _calls = State(initialValue: CallBannerModel(source: environment.core))
    }

    var body: some View {
        ZStack {
            VStack(spacing: 0) {
                if environment.app.phase == .unlinkedElsewhere { UnlinkedBanner(app: environment.app) }
                UpdateNotice(model: environment.updates)
                ChatListScreen(
                    model: list, search: search, openChat: openChat, openSettings: { showingSettings = true }, newChat: { Task { await loadContacts(); showingNewChat = true } })
            }
            if let open {
                ChatPopup(origin: open.origin, otherChatsUnread: list.rows.contains { $0.isUnread && $0.id != open.id }, keyboardUp: false, close: close) {
                    ConversationScreen(
                        model: open.model, trust: open.trust,
                        confirmSend: {
                            await SendConfirmation.confirm(chatID: open.id, source: environment.core)
                            return true
                        },
                        openInfo: { showingInfo = true }, close: close, recording: open.recording, environment: environment)
                }
                .id(open.id)
                .transition(.identity)
            }
        }
        .onChange(of: open?.id) { _, id in environment.refresh.openChat = id }
        // A tapped notification opens its chat from the strip.
        .onChange(of: environment.pendingChat, initial: true) { _, chat in
            guard let chat else { return }
            environment.pendingChat = nil
            if open?.id != chat { openChat(chat, nil) }
        }
        .overlay(alignment: .top) { CallBanner(model: calls).padding(.top, 4) }
        .environment(\.briefs, environment.briefs)
        .environment(\.openTranscriptionSetup) { showingTranscription = true }
        .sheet(isPresented: $showingSettings) {
            SettingsScreen(model: settings, environment: environment, setup: setup)
        }
        .sheet(isPresented: $showingTranscription) {
            NavigationStack { TranscriptionScreen(model: setup, transcriber: environment.briefs.transcriber) }
        }
        // The last step after linking, once: skipped if a method is in use (decision 024).
        .sheet(isPresented: Binding(
            get: { environment.doorbell.step == .done && !transcriptionAsked && !showingTranscription },
            set: { _ in })
        ) {
            TranscriptionAsk(
                choose: { transcriptionAsked = true; showingTranscription = true },
                notNow: { transcriptionAsked = true })
            .interactiveDismissDisabled()
            .onAppear { if environment.briefs.store.load().inUse != nil { transcriptionAsked = true } }
        }
        // Make the briefs that are missing when Flim opens and when something arrives (decision 023).
        .task(id: scenePhase) {
            guard scenePhase == .active else { return }
            environment.briefs.worker.reopened()
            await environment.briefs.configure()
            await environment.briefs.worker.runPending()
            for await _ in environment.changes.changes() { await environment.briefs.worker.runPending() }
        }
        // A call that rings only matters while Flim is open: look again when anything changes and every few seconds (decision 018).
        .task { await environment.updates.check() }
        .task {
            await environment.doorbell.start()
            // A phone may give a new push address at any time, so ask at each start.
            if environment.doorbell.step == .done { UIApplication.shared.registerForRemoteNotifications() }
        }
        .sheet(isPresented: Binding(get: { environment.doorbell.step == .explaining }, set: { _ in })) {
            AboutNotificationsScreen(turnOn: { Task { await environment.turnOnNotifications() } }, skip: environment.doorbell.skip)
                .interactiveDismissDisabled()
        }
        .task {
            while !Task.isCancelled {
                await calls.refresh()
                try? await Task.sleep(for: .seconds(3))
            }
        }
        .sheet(isPresented: $showingNewChat) {
            NewChatSheet(contacts: contacts, syncing: list.sync != .done, finder: environment.core, open: { id in
                showingNewChat = false
                openChat(id, nil)
            }, newGroup: {
                showingNewChat = false
                Task {
                    groupPeople = await environment.people()
                    showingNewGroup = true
                }
            })
        }
        .sheet(isPresented: $showingNewGroup) {
            GroupCreateScreen(model: GroupCreateModel(source: environment.core), people: groupPeople) { id in openChat(id, nil) }
        }
        .sheet(isPresented: $showingInfo) {
            if let open { ChatInfoScreen(info: open.info, conversation: open.model, trust: open.trust, environment: environment) }
        }
        .task {
            await list.reload()
            for await _ in environment.changes.changes() {
                await list.reload()
                await followOpenChat()
            }
        }
        .task { await list.followSync() }
        // Contacts that arrive while New chat is open show up in it.
        .onChange(of: list.sync) { if showingNewChat { Task { await loadContacts() } } }
    }

    private func openChat(_ id: String, _ frame: CGRect?) {
        let model = ConversationModel(chatID: id, source: environment.core)
        // Sending is off when Signal no longer accepts this version; saved messages stay readable (decision 003).
        model.readOnly = environment.app.phase == .unlinkedElsewhere || environment.updates.requiresUpdate
        let origin: Origin = frame.map { .row(Frame(x: $0.minX, y: $0.minY, width: $0.width, height: $0.height)) } ?? .strip
        open = OpenChat(
            id: id, origin: origin, model: model, trust: TrustModel(chatID: id, source: environment.core),
            info: ChatInfoModel(chatID: id, source: environment.core), recording: recording(for: id))
    }

    /// A chat begun by phone number becomes the account's when the person answers: stay in it.
    private func followOpenChat() async {
        // Not in the middle of a recording: the next change tries again.
        guard let id = open?.id, open?.recording.state == .idle else { return }
        let core = environment.core
        guard let now = try? await FlimKit.background({ try core.currentChat(chatId: id) }), now != id, open?.id == id else { return }
        let typed = open?.model.text ?? ""
        openChat(now, nil)
        if !typed.isEmpty { open?.model.text = typed }
    }

    private func recording(for id: String) -> RecordingModel {
        if let kept = recordings[id] { return kept }
        let made = RecordingModel(chatID: id, recorder: environment.recorder, sender: environment.core)
        recordings[id] = made
        return made
    }

    private func close() {
        // Leaving a chat while recording pauses it and keeps it as a draft.
        open?.recording.interrupted()
        if let id = open?.id, recordings[id]?.state == .idle { recordings[id] = nil }
        open = nil
        Task { await list.reload() }
    }

    private func loadContacts() async {
        let core = environment.core
        let loaded = (try? await FlimKit.background { try core.contacts() }) ?? []
        contacts = loaded.map {
            NewChatSheet.Contact(id: $0.id, name: Words.name(DisplayName(Title(name: $0.name, number: $0.number))))
        }.sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
    }
}

/// A device Signal removed: the banner cannot be dismissed (decision 009).
struct UnlinkedBanner: View {
    let app: AppModel
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("unlinked.title").font(.system(size: 15.5, weight: .semibold))
            HStack(spacing: 10) {
                PrimaryCapsuleButton(title: "unlinked.linkAgain") { app.linkAgain() }
                Button("unlinked.deleteEverything", role: .destructive) { Task { await app.deleteEverything() } }
            }
        }
        .padding(16).frame(maxWidth: .infinity, alignment: .leading)
        .glass(in: RoundedRectangle(cornerRadius: Metrics.bannerRadius))
        .padding(.horizontal, Metrics.screenMargin).padding(.top, 8)
    }
}

/// A newer version, a build about to stop working, or a version that is too old (decisions 003 and 004).
struct UpdateNotice: View {
    let model: UpdateModel
    @Environment(\.palette) private var palette

    var body: some View {
        if model.requiresUpdate {
            // It cannot be dismissed.
            line("update.required", systemImage: "exclamationmark.triangle", critical: true, dismissible: false)
        } else if let note = model.note {
            switch note {
            case .newVersion: line("update.available", systemImage: "arrow.down.circle", critical: false, dismissible: true)
            case .expires(let date): line("update.expires \(date.formatted(date: .long, time: .omitted))", systemImage: "clock", critical: false, dismissible: model.status != .current)
            }
        }
    }

    private func line(_ key: LocalizedStringKey, systemImage: String, critical: Bool, dismissible: Bool) -> some View {
        HStack(spacing: 10) {
            Image(systemName: systemImage)
            Text(key).font(.system(size: 14)).fixedSize(horizontal: false, vertical: true)
            Spacer()
            if dismissible { GlassCircleButton(systemImage: "xmark", label: "common.dismiss", size: 28) { model.dismissNote() } }
        }
        .foregroundStyle(Color(critical ? palette.critical : palette.textPrimary))
        .padding(12).glass(in: RoundedRectangle(cornerRadius: Metrics.cardRadius)).padding(.horizontal, Metrics.screenMargin)
    }
}
