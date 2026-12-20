// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// An open chat (decisions 011 and 012): header, timeline and composer. The strip is the popup's.
struct ConversationScreen: View {
    @Bindable var model: ConversationModel
    let trust: TrustModel
    let confirmSend: () async -> Bool
    let openInfo: () -> Void
    let close: () -> Void
    @State private var asksToConfirm = false
    let recording: RecordingModel
    @State private var showingTray = false
    @State private var showingCamera = false
    @State private var sending: MediaSendModel?
    @State private var viewing: ViewerSet?
    let environment: AppEnvironment
    @State private var actions: MessageItem?
    @State private var forwarding: ForwardModel?
    @State private var showingContacts = false
    @State private var showingLocation = false
    @State private var showingPoll = false
    @State private var joining: GroupJoinModel?
    @State private var scrollTarget: String?
    @Environment(\.palette) private var palette
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        VStack(spacing: 0) {
            header
            timeline
            if let typing = typingLine { typing }
            if trust.state == .request {
                RequestBar(model: trust, close: close)
            } else if trust.state == .blocked {
                BlockedBar(model: trust, isGroup: model.isGroup)
            } else if model.canWrite {
                Composer(model: model, send: send, attach: { showingTray = true }, camera: { showingCamera = true }, recording: recording)
            } else {
                Text("chat.onlyAdminsWrite").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(16)
            }
        }
        .background(Canvas())
        .overlay {
            if let item = actions {
                MessageActions(item: item, model: model, forward: { forwarding = ForwardModel(messageIDs: [$0.id], source: environment.core) }) { actions = nil }
            }
        }
        .task {
            await model.load()
            await model.restoreDraft()
            await model.markRead()
            while !Task.isCancelled {
                await model.refreshTyping()
                try? await Task.sleep(for: .seconds(2))
            }
        }
        .onDisappear { Task { await model.leave() } }
        .task { await trust.load() }
        .environment(\.mediaCore, environment.core)
        .environment(\.sharedCore, environment.core)
        .environment(\.openGroupLink) { link in joining = GroupJoinModel(link: link, source: environment.core) }
        .environment(\.playNext) { ended in
            let entries: [PlaybackPlanner.Entry?] = model.items.compactMap { item -> PlaybackPlanner.Entry?? in
                guard case .message(let message) = item else { return nil }
                guard let voice = message.voiceAttachment else { return .some(nil) }
                return .some(PlaybackPlanner.Entry(attachmentID: voice.id, messageID: message.message.id, played: voice.played, outgoing: message.outgoing))
            }
            if let next = PlaybackPlanner.next(after: ended, in: entries), let core = environment.core as? (any MediaReading & VoicePlayed) {
                PlaybackCenter.shared.toggle(attachmentID: next, core: core, onEnd: { _ in })
            }
        }
        .environment(\.openViewer) { id in viewing = ViewerSet.make(around: id, in: model.items) }
        .sheet(isPresented: $showingTray) {
            AttachTray(
                chooseFiles: { files in
                    showingTray = false
                    sending = MediaSendModel(chatID: model.chatID, replyTo: model.replyingTo?.id, files: files, source: environment.core)
                },
                camera: { showingTray = false; showingCamera = true },
                contact: { showingTray = false; showingContacts = true },
                location: { showingTray = false; showingLocation = true },
                poll: { showingTray = false; showingPoll = true })
        }
        .sheet(isPresented: $showingContacts) {
            ContactPicker(picked: { card in showingContacts = false; Task { await model.sendContact(card) } }, cancelled: { showingContacts = false })
                .ignoresSafeArea()
        }
        .sheet(isPresented: $showingLocation) {
            LocationSheet { latitude, longitude in Task { await model.sendLocation(latitude: latitude, longitude: longitude) } }
        }
        .sheet(isPresented: $showingPoll) { PollComposer { draft in Task { await model.sendPoll(draft) } } }
        .sheet(item: $forwarding) { forward in ForwardSheet(model: forward) { Task { await model.load() } } }
        .sheet(item: $joining) { join in
            JoinGroupSheet(model: join) { chatID in joining = nil; environment.pendingChat = chatID }
        }
        .fullScreenCover(isPresented: $showingCamera) {
            CameraPicker { movie, picture in
                showingCamera = false
                Task {
                    if let movie, let file = try? await MediaPreparer.exportVideo(movie) {
                        sending = MediaSendModel(chatID: model.chatID, replyTo: model.replyingTo?.id, files: [file], source: environment.core)
                    } else if let picture, let data = picture.jpegData(compressionQuality: 1), let file = try? MediaPreparer.image(data, contentType: "image/jpeg", quality: .standard) {
                        sending = MediaSendModel(chatID: model.chatID, replyTo: model.replyingTo?.id, files: [file], source: environment.core)
                    }
                }
            }.ignoresSafeArea()
        }
        .fullScreenCover(item: $sending) { send in
            MediaPreview(model: send) {
                if send.sent { model.cancelReply() }
                sending = nil
                Task { await model.load() }
            }
        }
        .fullScreenCover(item: $viewing) { set in
            MediaViewer(attachments: set.attachments, index: set.index) { viewing = nil }.environment(\.mediaCore, environment.core)
        }
        .alert("chat.safetyChanged.title", isPresented: $asksToConfirm) {
            Button("chat.safetyChanged.send") { Task { if await confirmSend() { await model.send() } } }
            Button("common.cancel", role: .cancel) {}
        } message: {
            Text("chat.safetyChanged.message")
        }
    }

    /// Sending to someone whose safety number changed needs a confirmation first (decision 015).
    private func send() async {
        if !(await model.send()) { asksToConfirm = true }
    }

    private var header: some View {
        VStack(spacing: 0) {
            Button(action: openInfo) {
                HStack(spacing: 10) {
                    AvatarView(content: model.isGroup ? .group : .initials(model.title.initials), size: Metrics.Header.avatar)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(Words.name(model.title)).font(.system(size: 17, weight: .semibold)).foregroundStyle(Color(palette.textPrimary))
                        if let subtitle { Text(subtitle).font(.system(size: 12.5)).foregroundStyle(Color(palette.textSecondary)) }
                    }
                    Spacer()
                }
                .padding(.horizontal, Metrics.screenMargin).padding(.vertical, 10)
            }
            .buttonStyle(.plain)
            RainbowLine()
        }
        .background(Color(palette.headerBar))
    }

    private var subtitle: String? {
        if model.isGroup, let members = model.members { return String(localized: "chat.members \(members)") }
        if model.disappearingSeconds > 0 { return TimerFormat.text(seconds: model.disappearingSeconds) }
        return nil
    }

    private var typingLine: Text? {
        guard !model.typingNames.isEmpty else { return nil }
        return Text("chat.typing \(model.typingNames.joined(separator: ", "))").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
    }

    private var timeline: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(spacing: 4) {
                    if model.hasEarlier {
                        Button("chat.earlier") { Task { await model.loadEarlier() } }.font(.flim(Typography.footnote)).padding(8)
                    }
                    ForEach(model.items) { item in row(item).id(item.id) }
                }
                .padding(.vertical, 10)
            }
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: model.openAtItem) { _, target in if let target { proxy.scrollTo(target, anchor: .top) } }
            .onChange(of: model.items.last?.id) { _, last in if let last { withAnimation { proxy.scrollTo(last, anchor: .bottom) } } }
            .onChange(of: scrollTarget) { _, target in if let target { withAnimation { proxy.scrollTo(target, anchor: .center) }; scrollTarget = nil } }
        }
    }

    @ViewBuilder private func row(_ item: TimelineItem) -> some View {
        switch item {
        case .day(let label, _):
            Text(Words.time(label)).font(.system(size: 12.5, weight: .semibold)).foregroundStyle(Color(palette.textSecondary)).padding(.vertical, 8)
        case .unreadLine:
            Text("chat.unreadLine").font(.system(size: 12.5, weight: .semibold)).foregroundStyle(Color(palette.textSecondary)).padding(.vertical, 8)
        case .event(let description, _):
            Text(Words.event(description)).font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center)
                .padding(.vertical, 6).padding(.horizontal, 30)
        case .message(let message):
            SwipeToReply(enabled: message.canReply, reply: { model.reply(to: message) }) {
                BubbleView(
                    item: message,
                    jumpToQuote: { quote in
                        if let original = model.original(of: quote) { scrollTarget = TimelineItem.message(original).id }
                    },
                    retry: { Task { await model.retry(message) } })
            }
            .onLongPressGesture(minimumDuration: 0.35) {
                UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                actions = message
            }
        }
    }
}

/// Dragging a message to the right starts a reply (decision 012). A light haptic
/// marks the point where letting go will reply; letting go earlier springs back.
struct SwipeToReply<Content: View>: View {
    let enabled: Bool
    let reply: () -> Void
    @ViewBuilder var content: Content
    @State private var offset = 0.0
    @State private var passed = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.palette) private var palette

    private let threshold = 64.0

    var body: some View {
        ZStack(alignment: .leading) {
            if offset > 8 {
                Image(systemName: "arrowshape.turn.up.left").foregroundStyle(Color(palette.textSecondary))
                    .opacity(min(offset / threshold, 1)).padding(.leading, 12)
            }
            content.offset(x: offset)
        }
        .accessibilityAction(named: Text("chat.reply")) { if enabled { reply() } }
        .simultaneousGesture(
            DragGesture(minimumDistance: 16, coordinateSpace: .local)
                .onChanged { drag in
                    // Mostly vertical movement scrolls; the edge of the screen is the way back.
                    guard enabled, drag.startLocation.x > EdgeSwipe.edgeWidth, abs(drag.translation.width) > abs(drag.translation.height) * 1.6 else { return }
                    offset = min(max(drag.translation.width, 0), threshold * 1.4)
                    if offset >= threshold, !passed {
                        passed = true
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    } else if offset < threshold { passed = false }
                }
                .onEnded { _ in
                    if offset >= threshold { reply() }
                    withAnimation(reduceMotion ? .none : .spring(duration: 0.25)) { offset = 0 }
                    passed = false
                })
    }
}

/// The photos and videos of a chat, to page through from the one tapped.
struct ViewerSet: Identifiable {
    let id = UUID()
    let attachments: [FlimCoreBindings.Attachment]
    let index: Int

    @MainActor static func make(around attachmentID: Int64, in items: [TimelineItem]) -> ViewerSet? {
        var all: [FlimCoreBindings.Attachment] = []
        for case .message(let item) in items where !item.message.viewOnce {
            all += item.message.attachments.filter { ($0.contentType.hasPrefix("image/") || $0.contentType.hasPrefix("video/")) && $0.state == .present }
        }
        guard let index = all.firstIndex(where: { $0.id == attachmentID }) else { return nil }
        return ViewerSet(attachments: all, index: index)
    }
}

extension MediaSendModel: @retroactive Identifiable {
    public nonisolated var id: ObjectIdentifier { ObjectIdentifier(self) }
}

extension ForwardModel: @retroactive Identifiable {
    public nonisolated var id: ObjectIdentifier { ObjectIdentifier(self) }
}

extension GroupJoinModel: @retroactive Identifiable {
    public nonisolated var id: String { link }
}
