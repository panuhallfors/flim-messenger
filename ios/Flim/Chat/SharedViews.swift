// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Contacts
import ContactsUI
import CoreLocation
import FlimCoreBindings
import FlimKit
import SwiftUI

private struct PollsKey: EnvironmentKey { static let defaultValue: (any PollSource & CardSource)? = nil }
private struct GroupLinkKey: EnvironmentKey { static let defaultValue: @MainActor (String) -> Void = { _ in } }

extension EnvironmentValues {
    /// Where polls and contact cards are read and voted in.
    var sharedCore: (any PollSource & CardSource)? {
        get { self[PollsKey.self] }
        set { self[PollsKey.self] = newValue }
    }

    /// Opens the sheet of a Signal group link.
    var openGroupLink: @MainActor (String) -> Void {
        get { self[GroupLinkKey.self] }
        set { self[GroupLinkKey.self] = newValue }
    }
}

/// A poll in a bubble (decision 016): the question, each choice with a bar, and one tap to vote.
struct PollBubble: View {
    let messageID: Int64
    let outgoing: Bool
    @State private var model: PollModel?
    @Environment(\.sharedCore) private var core
    @Environment(\.palette) private var palette
    @State private var asksToClose = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let view = model?.view {
                Label(view.allowMultiple ? "poll.multiple" : "poll.single", systemImage: "chart.bar")
                    .font(.system(size: 12.5, weight: .semibold)).foregroundStyle(Color(palette.textSecondary))
                Text(view.question).font(.system(size: Typography.bubbleText.size, weight: .semibold)).foregroundStyle(Color(palette.textPrimary))
                ForEach(Array(view.options.enumerated()), id: \.offset) { index, option in
                    Button { Task { await model?.tap(index) } } label: { choice(option, view: view) }
                        .buttonStyle(.plain).disabled(view.closed)
                }
                HStack {
                    Text(view.closed ? "poll.closed" : "poll.votes \(Int(view.voters))")
                    Spacer()
                    if outgoing && !view.closed {
                        Button("poll.close") { asksToClose = true }.font(.system(size: 13, weight: .semibold))
                    }
                }
                .font(.system(size: 12.5)).foregroundStyle(Color(palette.textSecondary))
                if model?.failed == true { Text("poll.notCounted").font(.system(size: 12.5)).foregroundStyle(Color(palette.critical)) }
            } else {
                Text("poll.loading").foregroundStyle(Color(palette.textSecondary))
            }
        }
        .frame(minWidth: 230, alignment: .leading)
        .task(id: messageID) {
            guard model == nil, let core else { return }
            let loaded = PollModel(messageID: messageID, source: core)
            model = loaded
            await loaded.load()
        }
        .confirmationDialog("poll.close.title", isPresented: $asksToClose, titleVisibility: .visible) {
            Button("poll.close") { Task { await model?.close() } }
            Button("common.cancel", role: .cancel) {}
        }
    }

    private func choice(_ option: PollOption, view: PollView) -> some View {
        let share = PollModel.share(of: option, in: view)
        return HStack(spacing: 8) {
            Image(systemName: option.mine ? (view.allowMultiple ? "checkmark.square.fill" : "checkmark.circle.fill") : (view.allowMultiple ? "square" : "circle"))
                .foregroundStyle(Color(option.mine ? palette.controlAccent : palette.textSecondary))
            Text(option.text).foregroundStyle(Color(palette.textPrimary)).multilineTextAlignment(.leading)
            Spacer(minLength: 8)
            Text(option.voters.count, format: .number).font(.system(size: 13, weight: .semibold)).foregroundStyle(Color(palette.textSecondary))
        }
        .padding(.horizontal, 10).padding(.vertical, 8)
        .background(alignment: .leading) {
            GeometryReader { proxy in
                RoundedRectangle(cornerRadius: 10).fill(Color(palette.avatarBackground).opacity(0.5)).frame(width: proxy.size.width * share)
            }
        }
        .background(RoundedRectangle(cornerRadius: 10).strokeBorder(Color(palette.surfaceBorder), lineWidth: 1))
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(option.mine ? .isSelected : [])
    }
}

/// A shared contact (decision 016): the name and numbers, with a way to keep it in Contacts.
struct ContactCardBubble: View {
    let messageID: Int64
    @State private var model: CardModel?
    @State private var saved = false
    @Environment(\.sharedCore) private var core
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 10) {
                AvatarView(content: .initials(DisplayName.text(model?.name ?? "").initials), size: 40)
                Text(model?.name ?? "").font(.system(size: Typography.bubbleText.size, weight: .semibold))
            }
            ForEach(model?.card?.numbers ?? [], id: \.self) { number in
                Text(number).font(.system(size: 15)).foregroundStyle(Color(palette.link))
            }
            ForEach(model?.card?.emails ?? [], id: \.self) { email in
                Text(email).font(.system(size: 15)).foregroundStyle(Color(palette.textSecondary))
            }
            if let card = model?.card {
                Button { Task { saved = await ContactKeeper.save(card) } } label: {
                    Label(saved ? "contact.saved" : "contact.save", systemImage: saved ? "checkmark" : "person.crop.circle.badge.plus")
                        .font(.system(size: 14, weight: .semibold))
                }
                .disabled(saved)
            }
        }
        .frame(minWidth: 220, alignment: .leading)
        .task(id: messageID) {
            guard model == nil, let core else { return }
            let loaded = CardModel(messageID: messageID, source: core)
            model = loaded
            await loaded.load()
        }
    }
}

/// Saves a card to the phone's Contacts, if the user lets it.
enum ContactKeeper {
    static func save(_ card: FlimCoreBindings.ContactCard) async -> Bool {
        let store = CNContactStore()
        guard (try? await store.requestAccess(for: .contacts)) == true else { return false }
        let contact = CNMutableContact()
        contact.givenName = card.givenName
        contact.familyName = card.familyName
        contact.phoneNumbers = card.numbers.map { CNLabeledValue(label: CNLabelPhoneNumberMobile, value: CNPhoneNumber(stringValue: $0)) }
        contact.emailAddresses = card.emails.map { CNLabeledValue(label: CNLabelHome, value: $0 as NSString) }
        let request = CNSaveRequest()
        request.add(contact, toContainerWithIdentifier: nil)
        return (try? store.execute(request)) != nil
    }
}

/// The phone's own contact picker; the card sent holds what the user chose.
struct ContactPicker: UIViewControllerRepresentable {
    let picked: (FlimCoreBindings.ContactCard) -> Void
    let cancelled: () -> Void

    func makeUIViewController(context: Context) -> CNContactPickerViewController {
        let picker = CNContactPickerViewController()
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_ controller: CNContactPickerViewController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(picked: picked, cancelled: cancelled) }

    final class Coordinator: NSObject, CNContactPickerDelegate {
        let picked: (FlimCoreBindings.ContactCard) -> Void
        let cancelled: () -> Void

        init(picked: @escaping (FlimCoreBindings.ContactCard) -> Void, cancelled: @escaping () -> Void) {
            self.picked = picked
            self.cancelled = cancelled
        }

        func contactPicker(_ picker: CNContactPickerViewController, didSelect contact: CNContact) {
            picked(
                FlimCoreBindings.ContactCard(
                    givenName: contact.givenName, familyName: contact.familyName,
                    numbers: contact.phoneNumbers.map { $0.value.stringValue }, emails: contact.emailAddresses.map { $0.value as String }))
        }

        func contactPickerDidCancel(_ picker: CNContactPickerViewController) { cancelled() }
    }
}

/// Where the user is, once, when they choose to share a place (decision 016).
@MainActor
final class PlaceFinder: NSObject, ObservableObject, @preconcurrency CLLocationManagerDelegate {
    enum State: Equatable { case waiting, found(Double, Double), refused, failed }
    @Published private(set) var state = State.waiting
    private let manager = CLLocationManager()

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyHundredMeters
    }

    func start() {
        switch manager.authorizationStatus {
        case .notDetermined: manager.requestWhenInUseAuthorization()
        case .denied, .restricted: state = .refused
        default: manager.requestLocation()
        }
    }

    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        switch manager.authorizationStatus {
        case .denied, .restricted: state = .refused
        case .authorizedWhenInUse, .authorizedAlways: manager.requestLocation()
        default: break
        }
    }

    func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let place = locations.last else { return }
        state = .found(place.coordinate.latitude, place.coordinate.longitude)
    }

    func locationManager(_ manager: CLLocationManager, didFailWithError error: any Swift.Error) { state = .failed }
}

/// "Send my location": shown once the phone has it, sent as a link to a map.
struct LocationSheet: View {
    let send: (Double, Double) -> Void
    @StateObject private var finder = PlaceFinder()
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 18) {
            SheetHeader(title: "location.title", close: { dismiss() })
            Spacer()
            switch finder.state {
            case .waiting:
                ProgressView()
                Text("location.finding").foregroundStyle(Color(palette.textSecondary))
            case .found(let latitude, let longitude):
                Image(systemName: "mappin.and.ellipse").font(.system(size: 44)).foregroundStyle(Color(palette.controlAccent))
                Text("location.sendNote").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary))
                    .multilineTextAlignment(.center).padding(.horizontal, 30)
                Button("location.send") { send(latitude, longitude); dismiss() }.buttonStyle(.borderedProminent)
            case .refused:
                Text("location.refused").foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center).padding(.horizontal, 30)
            case .failed:
                Text("location.failed").foregroundStyle(Color(palette.textSecondary)).multilineTextAlignment(.center).padding(.horizontal, 30)
            }
            Spacer()
        }
        .background(Color(palette.sheetCanvas))
        .presentationDetents([.medium])
        .onAppear { finder.start() }
    }
}

/// A new poll (decision 016): a question, 2 to 10 choices, and whether more than one may be chosen.
struct PollComposer: View {
    let send: (PollDraft) -> Void
    @State private var draft = PollDraft()
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "poll.new", close: { dismiss() }, confirm: { send(draft); dismiss() }, confirmEnabled: draft.canSend)
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Card { TextField("poll.question", text: $draft.question, axis: .vertical).padding(14) }
                    Text("poll.choices").font(.flim(Typography.sectionHeader)).foregroundStyle(Color(palette.textSecondary)).padding(.horizontal, Metrics.screenMargin)
                    Card {
                        ForEach(draft.options.indices, id: \.self) { index in
                            if index > 0 { RowDivider(inset: 14) }
                            HStack {
                                TextField("poll.choice", text: $draft.options[index])
                                if draft.options.count > 2 {
                                    Button { draft.removeOption(at: index) } label: { Image(systemName: "minus.circle") }
                                        .accessibilityLabel("poll.removeChoice")
                                }
                            }.padding(14)
                        }
                        if draft.canAddOption {
                            RowDivider(inset: 14)
                            Button { draft.addOption() } label: { Label("poll.addChoice", systemImage: "plus") .padding(14).frame(maxWidth: .infinity, alignment: .leading) }
                        }
                    }
                    Card { Toggle("poll.allowMultiple", isOn: $draft.allowMultiple).padding(14) }
                }
                .padding(.top, 16)
            }
        }
        .background(Color(palette.sheetCanvas))
    }
}

/// Where a message goes (decision 012): the chats to choose from, then Send.
struct ForwardSheet: View {
    @State var model: ForwardModel
    let done: () -> Void
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 0) {
            SheetHeader(title: "forward.title", close: { dismiss() }, confirm: { Task { await model.send(); if model.sent { done(); dismiss() } } }, confirmEnabled: model.canSend)
            ScrollView {
                Card {
                    ForEach(Array(model.candidates.enumerated()), id: \.element.id) { index, chat in
                        if index > 0 { RowDivider() }
                        Button { model.toggle(chat.id) } label: {
                            HStack(spacing: 13) {
                                AvatarView(content: ChatKind(chatID: chat.id) == .group ? .group : .initials(chat.name.initials))
                                Text(Words.name(chat.name)).font(.flim(Typography.rowName))
                                Spacer()
                                Image(systemName: model.chosen.contains(chat.id) ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(Color(model.chosen.contains(chat.id) ? palette.controlAccent : palette.textSecondary))
                            }.padding(12)
                        }.buttonStyle(.plain)
                    }
                }.padding(.top, 16)
                if model.failed { Text("forward.failed").foregroundStyle(Color(palette.critical)).padding() }
            }
        }
        .background(Color(palette.sheetCanvas))
        .task { await model.load() }
    }
}
