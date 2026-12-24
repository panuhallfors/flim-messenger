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
    @State private var edit: GroupEditModel?
    @State private var showingDetails = false
    @State private var showingRules = false
    @State private var showingLink = false
    @State private var showingAdd = false
    @State private var showingShared = false
    @State private var asksToLeave = false
    @State private var leaveBlocked = false
    @State private var memberToRemove: ChatInfoModel.Member?
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            sheets
                .confirmationDialog("group.leave.message", isPresented: $asksToLeave, titleVisibility: .visible) {
                    Button("group.leave", role: .destructive) { Task { if await edit?.leave() == true { dismiss() } } }
                    Button("common.cancel", role: .cancel) {}
                }
                .alert("group.leave.pickAdmin", isPresented: $leaveBlocked) { Button("common.done", role: .cancel) {} }
                .confirmationDialog("group.removeMember.message", isPresented: removing, titleVisibility: .visible) {
                    Button("group.removeMember", role: .destructive) {
                        if let member = memberToRemove { Task { await edit?.remove(member.id); await info.load() } }
                        memberToRemove = nil
                    }
                    Button("common.cancel", role: .cancel) { memberToRemove = nil }
                }
                .navigationDestination(isPresented: $showingShared) {
                    SharedMediaScreen(model: SharedMediaModel(chatID: info.chatID, source: environment.core), info: info, environment: environment)
                }
                .sheet(isPresented: $showingSafety) { SafetyNumberScreen(model: SafetyNumberModel(chatID: info.chatID, source: environment.core)) }
        }
        .task {
            await info.load()
            if info.kind == .group {
                let model = GroupEditModel(chatID: info.chatID, source: environment.core)
                edit = model
                await model.loadPicture()
                await model.loadLink()
            }
        }
    }

    private var page: some View {
        ScrollView {
            VStack(spacing: 18) {
                identity
                if !info.description.isEmpty {
                    Card { Text(info.description).font(.system(size: 15.5)).padding(14).frame(maxWidth: .infinity, alignment: .leading) }
                }
                overview
                if info.kind == .group, let edit {
                    groupSections(edit)
                }
                Card {
                    Button(role: .destructive) { asking = true } label: {
                        Text(blockRowTitle).frame(maxWidth: .infinity, alignment: .leading).padding(14)
                    }
                }
            }
            .padding(.bottom, 30)
        }
        .background(Canvas())
        .navigationTitle(screenTitle)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .confirmationAction) { Button("common.done") { dismiss() } } }
    }

    /// The page with what edits it. The modifiers are in two parts so that the compiler can type-check them.
    private var sheets: some View {
        page
            .confirmationDialog(blockMessage, isPresented: $asking, titleVisibility: .visible) {
                Button(blockAction, role: blockRole) { Task { await toggleBlock() } }
                Button("common.cancel", role: .cancel) {}
            }
            .sheet(isPresented: $showingTimer) {
                DisappearingScreen(current: timer) { seconds in Task { await setTimer(seconds) } }
            }
            .sheet(isPresented: $showingDetails) { if let edit { GroupDetailsScreen(edit: edit, info: info) } }
            .sheet(isPresented: $showingRules) { if let edit { GroupRulesScreen(edit: edit, info: info) } }
            .sheet(isPresented: $showingLink) { if let edit { GroupLinkScreen(edit: edit, info: info) } }
            .sheet(isPresented: $showingAdd) { if let edit { AddMembersScreen(edit: edit, info: info, environment: environment) } }
    }

    private var identity: some View {
        VStack(spacing: 10) {
            AvatarView(content: info.kind == .group ? .group : .initials(info.name.initials), size: 96)
            Text(Words.name(info.name)).font(.flim(Typography.heroName)).multilineTextAlignment(.center)
            if info.kind == .group { Text("chat.members \(info.members.count)").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
        }
        .padding(.top, 20)
    }

    private var overview: some View {
        Card {
            row("info.disappearing", detail: timerText(timer)) { showingTimer = true }
                .disabled(info.kind == .group && !(info.permissions?.canEditDetails ?? false))
            if case .person = info.kind {
                RowDivider(inset: 14)
                row("info.safetyNumber", detail: info.verified ? String(localized: "info.verified") : "") { showingSafety = true }
            }
            RowDivider(inset: 14)
            row("info.media", detail: "\(info.mediaCount)") { showingShared = true }
        }
    }

    private var timer: UInt32 { info.kind == .group ? info.timer : conversation.disappearingSeconds }
    private var blocked: Bool { trust.state == .blocked }
    private var screenTitle: LocalizedStringKey { info.kind == .group ? "info.groupTitle" : "info.contactTitle" }
    private var blockRowTitle: LocalizedStringKey { blocked ? "blocked.unblock" : (info.kind == .group ? "info.blockGroup" : "info.block") }
    private var blockMessage: LocalizedStringKey { blocked ? "blocked.unblockPerson.message" : "info.block.message" }
    private var blockAction: LocalizedStringKey { blocked ? "blocked.unblock" : "info.block" }
    private var blockRole: ButtonRole? { blocked ? nil : .destructive }

    private var removing: Binding<Bool> {
        Binding(get: { memberToRemove != nil }, set: { if !$0 { memberToRemove = nil } })
    }

    private func toggleBlock() async {
        if blocked { await trust.unblock() } else { await trust.block() }
        await info.load()
    }

    private func setTimer(_ seconds: UInt32) async {
        if info.kind == .group { await edit?.setTimer(seconds) } else { await conversation.setTimer(seconds: seconds) }
        await info.load()
    }

    @ViewBuilder private func groupSections(_ edit: GroupEditModel) -> some View {
        let permissions = info.permissions
        if permissions?.canEditDetails == true {
            Card { row("group.edit", detail: "") { showingDetails = true } }
        }
        if !info.requests.isEmpty && permissions?.canManageMembers == true {
            VStack(alignment: .leading, spacing: 8) {
                Text("group.requests").font(.flim(Typography.sectionHeader)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                Card {
                    ForEach(Array(info.requests.enumerated()), id: \.element.id) { index, person in
                        if index > 0 { RowDivider() }
                        HStack(spacing: 10) {
                            AvatarView(content: .initials(person.name.initials), size: 38)
                            Text(Words.name(person.name)).font(.flim(Typography.rowName))
                            Spacer()
                            Button { Task { await edit.deny(person.id); await info.load() } } label: { Image(systemName: "xmark.circle") }.accessibilityLabel("group.deny")
                            Button { Task { await edit.approve(person.id); await info.load() } } label: { Image(systemName: "checkmark.circle.fill") }.accessibilityLabel("group.approve")
                        }.padding(12)
                    }
                }
            }
        }
        Card {
            if permissions?.canAddMembers == true {
                row("group.addMembers", detail: "") { showingAdd = true }
                RowDivider()
            }
            ForEach(Array(info.members.enumerated()), id: \.element.id) { index, member in
                if index > 0 { RowDivider() }
                HStack(spacing: 13) {
                    AvatarView(content: .initials(member.name.initials), size: 38)
                    Text(member.isYou ? String(localized: "info.you") : Words.name(member.name)).font(.flim(Typography.rowName))
                    Spacer()
                    if member.admin { Text("info.admin").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)) }
                }
                .padding(12)
                .contextMenu {
                    if permissions?.canManageMembers == true && !member.isYou {
                        Button(member.admin ? "group.removeAdmin" : "group.makeAdmin", systemImage: "star") {
                            Task { await edit.setAdmin(member.id, !member.admin); await info.load() }
                        }
                        Button("group.removeMember", systemImage: "person.badge.minus", role: .destructive) { memberToRemove = member }
                    }
                }
            }
            ForEach(info.invitations) { person in
                RowDivider()
                HStack(spacing: 13) {
                    AvatarView(content: .initials(person.name.initials), size: 38)
                    Text(Words.name(person.name)).font(.flim(Typography.rowName))
                    Spacer()
                    Text("group.invited").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                }.padding(12)
            }
        }
        if permissions?.canManageLink == true {
            Card {
                row("group.link", detail: (info.state?.linkAccess ?? .nobody) == .nobody ? String(localized: "info.timerOff") : "") { showingLink = true }
                RowDivider(inset: 14)
                row("group.rules", detail: "") { showingRules = true }
            }
        }
        if let failure = edit.failure {
            Text(failure == .notAllowed ? "group.notAllowed" : "group.notDone").foregroundStyle(Color(palette.critical)).padding(.horizontal, Metrics.screenMargin)
        }
        if permissions?.canLeave == true {
            Card {
                Button(role: .destructive) {
                    if permissions?.mustPickAdminBeforeLeaving == true { leaveBlocked = true } else { asksToLeave = true }
                } label: { Text("group.leave").frame(maxWidth: .infinity, alignment: .leading).padding(14) }
            }
        }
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

/// Adding people to a group from the contacts (board S41).
struct AddMembersScreen: View {
    let edit: GroupEditModel
    let info: ChatInfoModel
    let environment: AppEnvironment
    @State private var people: [Person] = []
    @State private var chosen: [String] = []
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.addMembers", close: { dismiss() }, confirm: {
                Task {
                    let done = await edit.add(chosen)
                    await info.load()
                    // Those added stay added; the rest can be tried again.
                    if done { dismiss() } else if !edit.notAdded.isEmpty { chosen = edit.notAdded }
                }
            }, confirmEnabled: !chosen.isEmpty)
            PeoplePicker(people: people, excluding: Set(info.members.map(\.id)), chosen: chosen) { id in
                if let index = chosen.firstIndex(of: id) { chosen.remove(at: index) } else { chosen.append(id) }
            }
            if let failure = edit.failure { Text(failure == .notAllowed ? "group.notAllowed" : "group.notDone").foregroundStyle(Color(palette.critical)).padding() }
        }
        .background(Color(palette.sheetCanvas))
        .task { people = await environment.people() }
    }
}
