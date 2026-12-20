// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// Contact info (board S40) and group info (board S41), opened from the chat's name.
struct ChatInfoScreen: View {
    let info: ChatInfoModel
    let conversation: ConversationModel
    let trust: TrustModel
    let environment: AppEnvironment
    @State private var showingTimer = false
    @State private var showingSafety = false
    @State private var asking = false
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    VStack(spacing: 10) {
                        AvatarView(content: info.kind == .group ? .group : .initials(info.name.initials), size: 96)
                        Text(Words.name(info.name)).font(.flim(Typography.heroName)).multilineTextAlignment(.center)
                        if info.kind == .group { Text("chat.members \(info.members.count)").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
                    }
                    .padding(.top, 20)
                    if !info.description.isEmpty {
                        Card { Text(info.description).font(.system(size: 15.5)).padding(14).frame(maxWidth: .infinity, alignment: .leading) }
                    }
                    Card {
                        row("info.disappearing", detail: info.kind == .group ? timerText(info.timer) : timerText(conversation.disappearingSeconds)) { showingTimer = true }
                            .disabled(info.kind == .group && !(info.permissions?.canEditDetails ?? false))
                        if info.kind == .person {
                            RowDivider(inset: 14)
                            row("info.safetyNumber", detail: info.verified ? String(localized: "info.verified") : "") { showingSafety = true }
                        }
                        RowDivider(inset: 14)
                        row("info.media", detail: "\(info.mediaCount)") {}
                    }
                    if info.kind == .group {
                        Card {
                            ForEach(Array(info.members.enumerated()), id: \.element.id) { index, member in
                                if index > 0 { RowDivider() }
                                HStack(spacing: 13) {
                                    AvatarView(content: .initials(member.name.initials), size: 38)
                                    Text(member.isYou ? String(localized: "info.you") : Words.name(member.name)).font(.flim(Typography.rowName))
                                    Spacer()
                                    if member.admin { Text("info.admin").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
                                }
                                .padding(12)
                            }
                        }
                    }
                    Card {
                        Button(role: .destructive) { asking = true } label: {
                            Text(trust.state == .blocked ? "blocked.unblock" : (info.kind == .group ? "info.blockGroup" : "info.block"))
                                .frame(maxWidth: .infinity, alignment: .leading).padding(14)
                        }
                    }
                }
                .padding(.bottom, 30)
            }
            .background(Canvas())
            .navigationTitle(info.kind == .group ? "info.groupTitle" : "info.contactTitle")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("common.done") { dismiss() } } }
            .confirmationDialog(trust.state == .blocked ? "blocked.unblockPerson.message" : "info.block.message", isPresented: $asking, titleVisibility: .visible) {
                Button(trust.state == .blocked ? "blocked.unblock" : "info.block", role: trust.state == .blocked ? nil : .destructive) {
                    Task { if trust.state == .blocked { await trust.unblock() } else { await trust.block() }; await info.load() }
                }
                Button("common.cancel", role: .cancel) {}
            }
            .sheet(isPresented: $showingTimer) { DisappearingScreen(current: conversation.disappearingSeconds) { seconds in
                Task { await conversation.setTimer(seconds: seconds); await info.load() }
            } }
            .sheet(isPresented: $showingSafety) { SafetyNumberScreen(model: SafetyNumberModel(chatID: info.chatID, source: environment.core)) }
        }
        .task { await info.load() }
    }

    private func timerText(_ seconds: UInt32) -> String {
        seconds == 0 ? String(localized: "info.timerOff") : TimerFormat.text(seconds: seconds)
    }

    private func row(_ title: LocalizedStringKey, detail: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack { Text(title); Spacer(); Text(detail).foregroundStyle(Color(palette.textSecondary)); Image(systemName: "chevron.right").font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary)) }
                .padding(14)
        }
        .buttonStyle(.plain)
    }
}

/// Disappearing messages (board S43): off, the common choices, or a custom time.
struct DisappearingScreen: View {
    let current: UInt32
    let choose: (UInt32) -> Void
    @State private var customMinutes = 10
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "info.disappearing", close: { dismiss() })
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    Text("info.disappearing.message").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                    Card {
                        ForEach(Array(TimerFormat.common.enumerated()), id: \.element) { index, seconds in
                            if index > 0 { RowDivider(inset: 14) }
                            Button { choose(seconds); dismiss() } label: {
                                HStack {
                                    Text(seconds == 0 ? String(localized: "info.timerOff") : TimerFormat.text(seconds: seconds))
                                    Spacer()
                                    if seconds == current { Image(systemName: "checkmark").foregroundStyle(Color(palette.controlAccent)) }
                                }.padding(14)
                            }.buttonStyle(.plain)
                        }
                        RowDivider(inset: 14)
                        Stepper("info.customMinutes \(customMinutes)", value: $customMinutes, in: 1...10_080).padding(14)
                        Button("info.setCustom") { choose(UInt32(customMinutes * 60)); dismiss() }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .padding(.top, 16)
            }
        }
        .background(Color(palette.sheetCanvas))
    }
}
