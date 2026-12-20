// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import Synchronization
import UserNotifications

/// Started by a push. Fetches in the core's notification mode and shows what
/// arrived (decisions 002, 020 and 022).
final class NotificationService: UNNotificationServiceExtension {
    override func didReceive(
        _ request: UNNotificationRequest,
        withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void
    ) {
        // What iOS shows if nothing new is found in time (decision 022).
        var content = UNMutableNotificationContent()
        content.title = String(localized: "notification.newMessage")
        content.sound = .default

        let started = ContinuousClock.now
        do {
            // Blocks this thread for less than the 30 seconds iOS allows: the
            // core returns 20 seconds after the queue is empty, or at 25.
            let core = try SharedCore.open(creatingKey: false)
            // While the app is open it listens and holds the lock: what arrives
            // is in the database within moments (decision 035).
            let report: FetchReport?
            let notices: [Notice]
            do {
                report = try core.fetch(notificationMode: true, timeoutSeconds: 25, lingerSeconds: 20)
                // The core says what to show, once; the first notice is this push's.
                notices = try core.noticesDue(openChat: nil)
            } catch FlimCoreBindings.Error.Busy {
                report = nil
                notices = try WhileAppListens.notices(limit: .seconds(20), interval: .milliseconds(500)) { try core.noticesDue(openChat: nil) }
            }
            let hide = Mutex(false)
            let semaphore = DispatchSemaphore(value: 0)
            UNUserNotificationCenter.current().getNotificationSettings { settings in
                hide.withLock { $0 = settings.showPreviewsSetting == .never }
                semaphore.signal()
            }
            semaphore.wait()
            let hidden = hide.withLock { $0 }
            let all = notices.map { NotificationContent($0) }.map { hidden ? $0.hidingPreview() : $0 }
            if let first = all.first {
                content = NoticePresentation.content(first)
                // Any others from this fetch are added as notifications of their own.
                for other in all.dropFirst() {
                    UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: other.key, content: NoticePresentation.content(other), trigger: nil))
                }
            }
            ProbeLog.add(
                "push: \(report?.envelopes ?? 0) envelopes, \(report?.newMessages.count ?? 0) new, \(notices.count) due, "
                    + "queue emptied \(report?.queueEmptied ?? false), app listening \(report == nil), ran \(started.duration(to: .now).components.seconds) s, "
                    + "peak \(ProbeLog.peakMegabytes().formatted(.number.precision(.fractionLength(1)))) MB")
        } catch {
            // The kind of failure only: a description could name an account.
            let kind = String(describing: error).prefix { $0 != "(" }
            ProbeLog.add("push failed: \(kind)")
        }
        contentHandler(content)
    }
}
