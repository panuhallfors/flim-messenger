// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import UserNotifications

/// How a notice becomes a notification, in the app and in the extension that a
/// push starts (decisions 020 and 022). The texts are in both string catalogs.
enum NoticePresentation {
    static func name(_ name: DisplayName) -> String {
        switch name {
        case .text(let text): text
        case .noteToSelf: String(localized: "notification.noteToSelf")
        case .unknown: String(localized: "notification.someone")
        }
    }

    static func content(_ notice: NotificationContent) -> UNMutableNotificationContent {
        let content = UNMutableNotificationContent()
        let who = name(notice.sender)
        content.title = notice.group ?? who
        content.threadIdentifier = notice.threadID
        content.userInfo = ["chat": notice.chatID]
        content.sound = .default
        switch notice.body {
        case .text(let text):
            content.body = notice.group == nil ? text : "\(who): \(text)"
        case .voice(let title):
            let line = "🎙 " + (title ?? String(localized: "notification.voiceMessage"))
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
        }
        return content
    }
}
