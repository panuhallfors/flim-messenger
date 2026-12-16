// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Observation
import UserNotifications

/// Passes the code from the core's thread to the screen.
private final class CodeObserver: LinkObserver {
    private let show: @Sendable (String) -> Void

    init(show: @escaping @Sendable (String) -> Void) {
        self.show = show
    }

    func code(url: String) {
        show(url)
    }
}

@MainActor
@Observable
final class ProofModel {
    var isLinked = false
    var isBusy = false
    var linkingURL: String?
    var messages: [StoredMessage] = []
    var log = ""
    var failure: String?
    var pushToken: String?

    /// Runs a blocking core call off the main thread, then reloads the screen.
    private func run(_ call: @escaping @Sendable (Core) throws -> Void) async {
        isBusy = true
        failure = nil
        do {
            try await Task.detached {
                try call(SharedCore.open(creatingKey: true))
            }.value
        } catch {
            failure = String(describing: error)
        }
        await reload()
        isBusy = false
    }

    func reload() async {
        let loaded = await Task.detached { () -> (Bool, [StoredMessage])? in
            guard let core = try? SharedCore.open(creatingKey: true), let linked = try? core.isLinked() else {
                return nil
            }
            return (linked, (try? core.recentMessages(limit: 20)) ?? [])
        }.value
        if let loaded {
            (isLinked, messages) = loaded
        }
        log = ProbeLog.read()
    }

    func link() async {
        _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge])
        let observer = CodeObserver { url in
            Task { @MainActor in self.linkingURL = url }
        }
        await run { try $0.link(deviceName: "Flim on iPhone", observer: observer) }
        linkingURL = nil
    }

    func fetch() async {
        await run { core in
            let report = try core.fetch(notificationMode: false, timeoutSeconds: 60, lingerSeconds: 2)
            ProbeLog.add("app: \(report.envelopes) envelopes, \(report.newMessages.count) new")
        }
    }

    func send(_ text: String, to chat: String) async {
        await run { try $0.sendText(chatId: chat, text: text) }
    }

    func unlink() async {
        await run { try $0.unlink() }
    }
}
