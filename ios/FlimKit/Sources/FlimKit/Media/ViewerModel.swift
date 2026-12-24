// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// A photo or video in the viewer, with the message it came with.
public struct ViewerItem: Identifiable, Equatable, Sendable {
    public var attachment: FlimCoreBindings.Attachment
    public var message: StoredMessage
    /// Who sent it; nil for the user.
    public var senderName: DisplayName?

    public var id: Int64 { attachment.id }
    public var caption: String { message.body }

    public init(attachment: FlimCoreBindings.Attachment, message: StoredMessage, senderName: DisplayName?) {
        self.attachment = attachment
        self.message = message
        self.senderName = senderName
    }
}

/// Full-screen viewing (boards S30 to S32): who sent it and when, where it is in
/// the set, and what can be done with it: share, forward, save, reply.
@MainActor
@Observable
public final class ViewerModel {
    public let items: [ViewerItem]
    public var index: Int
    /// Replying leads back to the chat; where the viewer was opened from
    /// somewhere else, it is not offered.
    public let replyAllowed: Bool

    /// The photos and videos of these messages that are on the phone, in the
    /// order given. What is seen once or was deleted is never in a set.
    public nonisolated static func items(from messages: [(message: StoredMessage, sender: DisplayName?)]) -> [ViewerItem] {
        messages.flatMap { entry -> [ViewerItem] in
            guard !entry.message.viewOnce, !entry.message.deleted else { return [] }
            return entry.message.attachments
                .filter { ($0.contentType.hasPrefix("image/") || $0.contentType.hasPrefix("video/")) && $0.state == .present }
                .map { ViewerItem(attachment: $0, message: entry.message, senderName: entry.sender) }
        }
    }

    /// Nil when this attachment is not in the set.
    public init?(items: [ViewerItem], around attachmentID: Int64, replyAllowed: Bool) {
        guard let index = items.firstIndex(where: { $0.id == attachmentID }) else { return nil }
        self.items = items
        self.index = index
        self.replyAllowed = replyAllowed
    }

    public var current: ViewerItem? { items.indices.contains(index) ? items[index] : nil }

    /// The place in the set, counted from 1.
    public var position: (number: Int, of: Int) { (index + 1, items.count) }

    public var canForward: Bool { current.map { MessageRules.canForward($0.message) } ?? false }

    public var canReply: Bool {
        guard replyAllowed, let message = current?.message else { return false }
        return !message.deleted && message.kind != .event && ![.failed, .sending].contains(message.state)
    }

    /// Whether this one is a video.
    public var isVideo: Bool { current?.attachment.contentType.hasPrefix("video/") ?? false }
}
