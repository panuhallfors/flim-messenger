// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import BackgroundTasks
import FlimKit
import Network
import UserNotifications

/// Puts Flim's notifications on the screen with the system's own (decision 020).
/// Nothing leaves the phone: the texts are made here, from what the core says.
final class SystemNoticeBoard: NoticeBoard {
    private let center = UNUserNotificationCenter.current()

    /// Asks once, when the first notification could be shown.
    func requestPermission() async {
        _ = try? await center.requestAuthorization(options: [.alert, .badge, .sound])
    }

    func show(_ notifications: [NotificationContent]) async {
        await requestPermission()
        for notice in notifications {
            let content = UNMutableNotificationContent()
            let who = Words.name(notice.sender)
            content.title = notice.group ?? who
            content.threadIdentifier = notice.threadID
            content.userInfo = ["chat": notice.chatID]
            content.sound = .default
            switch notice.body {
            case .text(let text):
                content.body = notice.group == nil ? text : "\(who): \(text)"
            case .voice(let title):
                let line = title.map { "🎙 \($0)" } ?? "🎙 " + String(localized: "notification.voiceMessage")
                content.body = notice.group == nil ? line : "\(who): \(line)"
            case .request:
                content.title = who
                content.body = String(localized: "notification.request")
            case .reaction(let emoji):
                content.body = String(localized: "notification.reaction \(who) \(emoji)")
            case .missedCall:
                content.body = String(localized: "notification.missedCall \(who)")
            case .newMessage:
                content.title = String(localized: "notification.newMessage")
                content.body = ""
            }
            // The same key replaces the earlier one, so a message never notifies twice.
            try? await center.add(UNNotificationRequest(identifier: notice.key, content: content, trigger: nil))
        }
    }

    func remove(keys: [String]) async {
        center.removeDeliveredNotifications(withIdentifiers: keys)
    }

    func setBadge(_ count: Int) async {
        try? await center.setBadgeCount(count)
    }

    func scheduleRefresh(notBefore: Date) async {
        let request = BGAppRefreshTaskRequest(identifier: RefreshSchedule.taskIdentifier)
        request.earliestBeginDate = notBefore
        try? BGTaskScheduler.shared.submit(request)
    }

    func hidesPreviews() async -> Bool {
        // The phone's own setting: with previews hidden only "New message" is shown.
        let settings = await center.notificationSettings()
        return settings.showPreviewsSetting == .never
    }

    func onWifi() async -> Bool {
        await withCheckedContinuation { continuation in
            let monitor = NWPathMonitor()
            let queue = DispatchQueue(label: "me.flim.path")
            let once = OnceBox()
            monitor.pathUpdateHandler = { path in
                guard once.take() else { return }
                monitor.cancel()
                continuation.resume(returning: path.status == .satisfied && !path.isExpensive && !path.isConstrained)
            }
            monitor.start(queue: queue)
        }
    }
}

/// Lets only the first caller through.
final class OnceBox: Sendable {
    private let done = Mutex(false)
    func take() -> Bool { done.withLock { let first = !$0; $0 = true; return first } }
}

import Synchronization
