// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import PhotosUI
import SwiftUI

/// A person to choose from, by account and the name to show.
struct Person: Identifiable, Equatable {
    let id: String
    let name: String
}

extension AppEnvironment {
    /// The phone book Signal has synced, from A to Z.
    func people() async -> [Person] {
        let core = core
        let loaded = (try? await background { try core.contacts() }) ?? []
        return loaded.map { Person(id: $0.id, name: Words.name(DisplayName(Title(name: $0.name, number: $0.number)))) }
            .sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
    }
}

/// A picture chosen for a group, made small enough to send.
enum GroupPicture {
    static func data(from item: PhotosPickerItem) async -> Data? {
        guard let data = try? await item.loadTransferable(type: Data.self), let image = UIImage(data: data) else { return nil }
        let longest = max(image.size.width, image.size.height)
        let scale = min(1, 1024 / longest)
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
        let resized = UIGraphicsImageRenderer(size: size).image { _ in image.draw(in: CGRect(origin: .zero, size: size)) }
        return resized.jpegData(compressionQuality: 0.8)
    }
}

/// Choosing people from the contacts, with a search field. Those in `excluding` are left out.
struct PeoplePicker: View {
    let people: [Person]
    var excluding: Set<String> = []
    let chosen: [String]
    let toggle: (String) -> Void
    @State private var text = ""
    @Environment(\.palette) private var palette

    private var shown: [Person] {
        let rest = people.filter { !excluding.contains($0.id) }
        return text.isEmpty ? rest : rest.filter { $0.name.localizedCaseInsensitiveContains(text) }
    }

    var body: some View {
        VStack(spacing: 0) {
            TextField("chats.search", text: $text).padding(.horizontal, 16).frame(height: 44).glass(in: Capsule())
                .padding(.horizontal, Metrics.screenMargin).padding(.top, 12)
            ScrollView {
                Card {
                    ForEach(Array(shown.enumerated()), id: \.element.id) { index, person in
                        if index > 0 { RowDivider() }
                        Button { toggle(person.id) } label: {
                            HStack(spacing: 13) {
                                AvatarView(content: .initials(DisplayName.text(person.name).initials))
                                Text(person.name).font(.flim(Typography.rowName))
                                Spacer()
                                Image(systemName: chosen.contains(person.id) ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(Color(chosen.contains(person.id) ? palette.controlAccent : palette.textSecondary))
                            }.padding(12)
                        }.buttonStyle(.plain)
                    }
                }.padding(.top, 14)
            }
        }
    }
}

/// A new group (boards S13 and S14): the people first, then the name and the rest.
struct GroupCreateScreen: View {
    @State var model: GroupCreateModel
    let people: [Person]
    let opened: (String) -> Void
    @State private var naming = false
    @State private var pickedPicture: PhotosPickerItem?
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            if naming { details } else { choosing }
        }
        .background(Color(palette.sheetCanvas))
        .onChange(of: pickedPicture) { _, item in
            guard let item else { return }
            Task { model.picture = await GroupPicture.data(from: item) }
        }
    }

    private var choosing: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.new", close: { dismiss() }, confirm: { naming = true }, confirmEnabled: !model.chosen.isEmpty)
            PeoplePicker(people: people, chosen: model.chosen, toggle: model.toggle)
        }
    }

    private var details: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.details", close: { naming = false }, confirm: {
                Task { if await model.create(), let created = model.created { dismiss(); opened(created.chatId) } }
            }, confirmEnabled: model.canCreate)
            ScrollView {
                VStack(spacing: 14) {
                    let picture = model.picture
                    PhotosPicker(selection: $pickedPicture, matching: .images) {
                        if let data = picture, let image = UIImage(data: data) {
                            Image(uiImage: image).resizable().scaledToFill().frame(width: 96, height: 96).clipShape(Circle())
                        } else {
                            AvatarView(content: .group, size: 96).overlay(alignment: .bottomTrailing) { Image(systemName: "camera.circle.fill").font(.system(size: 28)) }
                        }
                    }
                    .accessibilityLabel("group.picture")
                    Card { TextField("group.name", text: $model.title).padding(14) }
                    Card { TextField("group.description", text: $model.description, axis: .vertical).padding(14) }
                    Card {
                        Picker("info.disappearing", selection: $model.timer) {
                            ForEach(TimerFormat.common, id: \.self) { seconds in
                                Text(seconds == 0 ? String(localized: "info.timerOff") : TimerFormat.text(seconds: seconds)).tag(seconds)
                            }
                        }.padding(14)
                    }
                    if model.failed { Text("group.createFailed").foregroundStyle(Color(palette.critical)) }
                }
                .padding(.top, 16).padding(.horizontal, Metrics.screenMargin)
            }
        }
    }
}

/// The group's name, description and picture (board S41).
struct GroupDetailsScreen: View {
    let edit: GroupEditModel
    let info: ChatInfoModel
    @State private var title = ""
    @State private var text = ""
    @State private var pickedPicture: PhotosPickerItem?
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.edit", close: { dismiss() }, confirm: {
                Task {
                    var done = true
                    if title != Words.name(info.name) { done = await edit.rename(title) && done }
                    if text != info.description { done = await edit.describe(text) && done }
                    await info.load()
                    if done { dismiss() }
                }
            }, confirmEnabled: !title.trimmingCharacters(in: .whitespaces).isEmpty)
            ScrollView {
                VStack(spacing: 14) {
                    let picture = edit.picture
                    PhotosPicker(selection: $pickedPicture, matching: .images) {
                        if let data = picture, let image = UIImage(data: data) {
                            Image(uiImage: image).resizable().scaledToFill().frame(width: 96, height: 96).clipShape(Circle())
                        } else {
                            AvatarView(content: .group, size: 96)
                        }
                    }
                    .accessibilityLabel("group.picture")
                    if edit.picture != nil { Button("group.removePicture", role: .destructive) { Task { await edit.setPicture(nil) } } }
                    Card { TextField("group.name", text: $title).padding(14) }
                    Card { TextField("group.description", text: $text, axis: .vertical).padding(14) }
                    failure
                }
                .padding(.top, 16).padding(.horizontal, Metrics.screenMargin)
            }
        }
        .background(Color(palette.sheetCanvas))
        .onAppear { title = Words.name(info.name); text = info.description }
        .onChange(of: pickedPicture) { _, item in
            guard let item else { return }
            Task { if let data = await GroupPicture.data(from: item) { await edit.setPicture(data) } }
        }
    }

    @ViewBuilder private var failure: some View {
        if let failure = edit.failure { Text(failure == .notAllowed ? "group.notAllowed" : "group.notDone").foregroundStyle(Color(palette.critical)) }
    }
}

/// Who may do what in the group, and writing for admins only (board S41).
struct GroupRulesScreen: View {
    let edit: GroupEditModel
    let info: ChatInfoModel
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.rules", close: { dismiss() })
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Card {
                        choice("group.rules.editDetails", info.state?.whoCanEditDetails ?? .members) { await edit.setWhoCanEditDetails($0) }
                        RowDivider(inset: 14)
                        choice("group.rules.addMembers", info.state?.whoCanAddMembers ?? .members) { await edit.setWhoCanAddMembers($0) }
                        RowDivider(inset: 14)
                        Toggle("group.rules.announcements", isOn: Binding(get: { info.announcementsOnly }, set: { value in
                            Task { await edit.setAnnouncementsOnly(value); await info.load() }
                        })).padding(14)
                    }
                    Text("group.rules.note").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                    if let failure = edit.failure { Text(failure == .notAllowed ? "group.notAllowed" : "group.notDone").foregroundStyle(Color(palette.critical)).padding(.horizontal, Metrics.screenMargin) }
                }
                .padding(.top, 16)
            }
        }
        .background(Color(palette.sheetCanvas))
    }

    private func choice(_ title: LocalizedStringKey, _ current: Who, set: @escaping @Sendable (Who) async -> Bool) -> some View {
        HStack {
            Text(title)
            Spacer()
            Picker(title, selection: Binding(get: { current == .admins ? Who.admins : Who.members }, set: { who in
                Task { _ = await set(who); await info.load() }
            })) {
                Text("group.who.members").tag(Who.members)
                Text("group.who.admins").tag(Who.admins)
            }.labelsHidden()
        }.padding(14)
    }
}

/// The group link (board S41): off, on for anyone, or on with an admin's approval; share and reset.
struct GroupLinkScreen: View {
    let edit: GroupEditModel
    let info: ChatInfoModel
    @State private var asksToReset = false
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    private var current: Who { info.state?.linkAccess ?? .nobody }

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "group.link", close: { dismiss() })
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Card {
                        Toggle("group.link.on", isOn: Binding(get: { current != .nobody }, set: { on in
                            Task { await edit.setLink(on ? .anyone : .nobody); await info.load() }
                        })).padding(14)
                        if current != .nobody {
                            RowDivider(inset: 14)
                            Toggle("group.link.approve", isOn: Binding(get: { current == .admins }, set: { on in
                                Task { await edit.setLink(on ? .admins : .anyone); await info.load() }
                            })).padding(14)
                        }
                    }
                    if current != .nobody, let link = edit.link, let url = URL(string: link) {
                        Card {
                            ShareLink(item: url) { Label("group.link.share", systemImage: "square.and.arrow.up").padding(14).frame(maxWidth: .infinity, alignment: .leading) }
                            RowDivider(inset: 14)
                            Button(role: .destructive) { asksToReset = true } label: {
                                Label("group.link.reset", systemImage: "arrow.triangle.2.circlepath").padding(14).frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                    }
                    if let failure = edit.failure { Text(failure == .notAllowed ? "group.notAllowed" : "group.notDone").foregroundStyle(Color(palette.critical)).padding(.horizontal, Metrics.screenMargin) }
                }
                .padding(.top, 16)
            }
        }
        .background(Color(palette.sheetCanvas))
        .task { await edit.loadLink() }
        .confirmationDialog("group.link.reset.message", isPresented: $asksToReset, titleVisibility: .visible) {
            Button("group.link.reset", role: .destructive) { Task { await edit.resetLink() } }
            Button("common.cancel", role: .cancel) {}
        }
    }
}

/// A link to a group in a message: opens what the group is before joining.
struct GroupLinkButton: View {
    let link: String
    @Environment(\.openGroupLink) private var open
    @Environment(\.palette) private var palette

    var body: some View {
        Button { open(link) } label: {
            Label("group.link.open", systemImage: "person.2").font(.system(size: 14, weight: .semibold)).foregroundStyle(Color(palette.link))
        }
        .buttonStyle(.plain)
    }
}

/// What a group link shows (decision 014), with "Join" or "Ask to join".
struct JoinGroupSheet: View {
    @State var model: GroupJoinModel
    let joined: (String) -> Void
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 16) {
            SheetHeader(title: "group.join", close: { dismiss() })
            Spacer()
            if let info = model.info {
                AvatarView(content: .group, size: 96)
                Text(info.title).font(.flim(Typography.heroName)).multilineTextAlignment(.center)
                Text("chat.members \(Int(info.memberCount))").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                if !info.description.isEmpty { Text(info.description).multilineTextAlignment(.center).padding(.horizontal, 30) }
                switch model.outcome {
                case .asked: Text("group.join.asked").foregroundStyle(Color(palette.textSecondary))
                case .joined, nil:
                    if info.waiting {
                        Text("group.join.waiting").foregroundStyle(Color(palette.textSecondary))
                    } else {
                        Button(info.needsApproval ? "group.join.ask" : "group.join.button") { Task { await model.join() } }
                            .buttonStyle(.borderedProminent).disabled(model.working)
                    }
                }
            } else if model.failed {
                Text("group.join.failed").foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, 30)
            } else {
                ProgressView()
            }
            Spacer()
        }
        .background(Color(palette.sheetCanvas))
        .presentationDetents([.medium])
        .task { await model.load() }
        .onChange(of: model.outcome) { _, outcome in
            if case .joined(let chat) = outcome { dismiss(); joined(chat) }
        }
    }
}
