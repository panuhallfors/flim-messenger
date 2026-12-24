// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// One short page (decision 019, board S60). The rest stays in Signal.
struct SettingsScreen: View {
    let model: SettingsModel
    let environment: AppEnvironment
    let setup: TranscriptionSetupModel
    @State private var showingLogInfo = false
    @State private var logURL: URL?
    @State private var asksToUnlink = false
    @State private var blocked: BlockedListModel?
    @State private var showingBlocked = false
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    if let profile = model.profile, !profile.name.isEmpty || profile.picture != nil {
                        Card {
                            HStack(spacing: 14) {
                                if let data = profile.picture, let image = UIImage(data: data) {
                                    Image(uiImage: image).resizable().scaledToFill().frame(width: 56, height: 56).clipShape(Circle())
                                } else {
                                    AvatarView(content: .initials(DisplayName.text(profile.name).initials), size: 56)
                                }
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(profile.name).font(.flim(Typography.rowName))
                                    Text("settings.profile.note").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                                }
                                Spacer()
                            }.padding(14)
                        }
                    }
                    section("settings.voice") {
                        NavigationLink {
                            TranscriptionScreen(model: setup, transcriber: environment.briefs.transcriber)
                        } label: {
                            row("settings.transcription") {
                                Text(methodName(setup.inUse)).foregroundStyle(Color(palette.textSecondary))
                                Image(systemName: "chevron.right").foregroundStyle(Color(palette.textSecondary))
                            }
                        }.buttonStyle(.plain)
                        RowDivider(inset: 16)
                        row("settings.summaries") {
                            Picker("settings.summaries", selection: Binding(get: { model.summaries }, set: { value in Task { await model.setSummaries(value) } })) {
                                Text("settings.summaries.ask").tag(SummaryChoice.ask)
                                Text("settings.on").tag(SummaryChoice.on)
                                Text("settings.off").tag(SummaryChoice.off)
                            }.labelsHidden()
                        }
                    }
                    section("settings.appearance") {
                        row("settings.appearance") {
                            Picker("settings.appearance", selection: Binding(get: { environment.appearance }, set: { environment.appearance = $0 })) {
                                Text("settings.appearance.system").tag(Appearance.system)
                                Text("settings.appearance.light").tag(Appearance.light)
                                Text("settings.appearance.dark").tag(Appearance.dark)
                            }.labelsHidden()
                        }
                    }
                    section("settings.notifications") {
                        toggle("settings.reactions", model.reactionNotifications) { await model.setReactionNotifications($0) }
                    }
                    section("settings.privacy") {
                        toggle("settings.readReceipts", model.readReceipts, note: "settings.readReceipts.note") { await model.setReadReceipts($0) }
                        RowDivider(inset: 16)
                        toggle("settings.typing", model.typingIndicators) { await model.setTypingIndicators($0) }
                        RowDivider(inset: 16)
                        toggle("settings.linkPreviews", model.linkPreviews, note: "settings.linkPreviews.note") { await model.setLinkPreviews($0) }
                        RowDivider(inset: 16)
                        Button { showingBlocked = true } label: {
                            row("settings.blocked") { Text(model.blockedCount, format: .number).foregroundStyle(Color(palette.textSecondary)); Image(systemName: "chevron.right").foregroundStyle(Color(palette.textSecondary)) }
                        }.buttonStyle(.plain)
                    }
                    Text("settings.signalNotTold").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin + 4)
                    section("settings.about") {
                        row("settings.version") {
                            if environment.updates.hasQuietRow { Text("settings.updateAvailable").foregroundStyle(Color(palette.accent)) }
                            Text(Self.version).foregroundStyle(Color(palette.textSecondary))
                        }
                        RowDivider(inset: 16)
                        link("settings.source", Endpoints.sourceCode)
                        RowDivider(inset: 16)
                        link("settings.privacyPolicy", Endpoints.privacyPolicy)
                        RowDivider(inset: 16)
                        Button { showingLogInfo = true } label: { row("settings.saveLog") { Image(systemName: "square.and.arrow.up").foregroundStyle(Color(palette.textSecondary)) } }.buttonStyle(.plain)
                    }
                    Card {
                        Button(role: .destructive) { asksToUnlink = true } label: {
                            Text("settings.unlink").foregroundStyle(Color(palette.critical)).frame(maxWidth: .infinity, minHeight: 52)
                        }
                    }
                }
                .padding(.vertical, 12)
            }
            .background(Canvas())
            .navigationTitle("settings.title")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("common.done") { dismiss() } } }
            .navigationDestination(isPresented: $showingBlocked) {
                if let blocked { BlockedListScreen(model: blocked) }
            }
        }
        .task { await model.loadProfile() }
        .task {
            await model.load()
            blocked = BlockedListModel(source: environment.core)
        }
        .alert("settings.log.title", isPresented: $showingLogInfo) {
            Button("settings.log.share") {
                Task { logURL = await model.logFile(in: FileManager.default.temporaryDirectory) }
            }
            Button("common.cancel", role: .cancel) {}
        } message: {
            Text("settings.log.message")
        }
        .sheet(item: $logURL) { url in ShareSheet(items: [url]) }
        .alert("settings.unlink.title", isPresented: $asksToUnlink) {
            Button("settings.unlink", role: .destructive) { Task { await environment.app.unlink() } }
            Button("common.cancel", role: .cancel) {}
        } message: {
            Text("settings.unlink.message")
        }
    }

    private func methodName(_ kind: MethodKind?) -> LocalizedStringKey {
        switch kind {
        case .device?: "transcription.device"
        case .custom?: "transcription.custom"
        case .flim?: "transcription.flim"
        case nil: "transcription.none"
        }
    }

    private static var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    private func section(_ title: LocalizedStringKey, @ViewBuilder content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin + 4)
            Card { content() }
        }
    }

    private func row(_ title: LocalizedStringKey, @ViewBuilder trailing: () -> some View) -> some View {
        HStack { Text(title).foregroundStyle(Color(palette.textPrimary)); Spacer(); trailing() }.padding(.horizontal, 16).frame(minHeight: 52)
    }

    private func toggle(_ title: LocalizedStringKey, _ value: Bool, note: LocalizedStringKey? = nil, set: @escaping @Sendable (Bool) async -> Void) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Toggle(title, isOn: Binding(get: { value }, set: { new in Task { await set(new) } })).tint(Color(palette.controlAccent))
            if let note { Text(note).font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
        }.padding(.horizontal, 16).padding(.vertical, 8).frame(minHeight: 52)
    }

    private func link(_ title: LocalizedStringKey, _ address: String) -> some View {
        Button { if let url = URL(string: address) { openURL(url) } } label: {
            row(title) { Image(systemName: "arrow.up.right").foregroundStyle(Color(palette.textSecondary)) }
        }.buttonStyle(.plain)
    }
}

extension URL: @retroactive Identifiable {
    public var id: String { absoluteString }
}

/// The system's share sheet.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]
    var finished: () -> Void = {}

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: items, applicationActivities: nil)
        controller.completionWithItemsHandler = { _, _, _, _ in finished() }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// The quiet banner while a call rings: no sound, no buttons to answer (decision 018).
struct CallBanner: View {
    let model: CallBannerModel
    @Environment(\.palette) private var palette

    var body: some View {
        if let banner = model.banner {
            HStack(spacing: 10) {
                Image(systemName: banner.kind == .video ? "video" : "phone").foregroundStyle(Color(palette.icon))
                VStack(alignment: .leading, spacing: 1) {
                    Text(title(banner)).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color(palette.textPrimary))
                    Text(banner.kind == .group ? "call.banner.useSignalJoin" : "call.banner.useSignal").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                }
                Spacer()
                GlassCircleButton(systemImage: "xmark", label: "common.dismiss", size: 28) { model.dismiss() }
            }
            .padding(12).glass(in: RoundedRectangle(cornerRadius: Metrics.cardRadius)).padding(.horizontal, Metrics.screenMargin)
            .accessibilityElement(children: .combine)
        }
    }

    private func title(_ banner: CallBannerModel.Banner) -> String {
        let name = Words.name(banner.name)
        return banner.kind == .group ? String(localized: "call.banner.group \(name)") : String(localized: "call.banner.person \(name)")
    }
}
