// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import UserNotifications

/// Started by a push. Fetches in the core's notification mode and shows what
/// arrived (decisions 002, 020 and 022).
final class NotificationService: UNNotificationServiceExtension {
    override func didReceive(
        _ request: UNNotificationRequest,
        withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void
    ) {
        let content = UNMutableNotificationContent()
        content.title = "Flim"
        content.body = String(localized: "notification.newMessage")
        content.sound = .default

        let started = ContinuousClock.now
        do {
            // Blocks this thread for less than the 30 seconds iOS allows: the
            // core returns 20 seconds after the queue is empty, or at 25.
            let report = try SharedCore.open(creatingKey: false)
                .fetch(notificationMode: true, timeoutSeconds: 25, lingerSeconds: 20)
            if let message = report.newMessages.first {
                content.title = String(message.sender.prefix(8))
                content.body = message.body.isEmpty ? content.body : message.body
                content.threadIdentifier = message.chatId
            }
            ProbeLog.add(
                "push: \(report.envelopes) envelopes, \(report.newMessages.count) new, "
                    + "queue emptied \(report.queueEmptied), ran \(started.duration(to: .now).components.seconds) s, "
                    + "peak \(ProbeLog.peakMegabytes().formatted(.number.precision(.fractionLength(1)))) MB")
        } catch {
            // The kind of failure only: a description could name an account.
            let kind = String(describing: error).prefix { $0 != "(" }
            ProbeLog.add("push failed: \(kind)")
        }
        contentHandler(content)
    }
}
