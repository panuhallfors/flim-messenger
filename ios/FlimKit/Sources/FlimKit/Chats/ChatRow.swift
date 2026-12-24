// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// What an attachment is, for a preview line ("4 photos").
public enum AttachmentSummary: Equatable, Sendable {
    case photos(Int)
    case videos(Int)
    case gif
    case files(Int)
    case voiceMessage
    case viewOnce

    /// The summary of a message's attachments, or `nil` when it has none.
    public static func of(_ message: StoredMessage) -> AttachmentSummary? {
        guard !message.attachments.isEmpty else { return nil }
        if message.viewOnce { return .viewOnce }
        if message.attachments.contains(where: { $0.voiceMessage }) { return .voiceMessage }
        if message.attachments.count == 1, message.attachments[0].gif { return .gif }
        let photos = message.attachments.filter { $0.contentType.hasPrefix("image/") }.count
        let videos = message.attachments.filter { $0.contentType.hasPrefix("video/") }.count
        if photos == message.attachments.count { return .photos(photos) }
        if videos == message.attachments.count { return .videos(videos) }
        return .files(message.attachments.count)
    }
}

/// The preview line of a row: the first that applies of draft, request, missed
/// call and the latest message (decision 010).
public enum RowPreview: Equatable, Sendable {
    case draft(String)
    case request(text: String?)
    case missedCall(CallKind)
    case voice(title: String?)
    case attachment(AttachmentSummary, caption: String?)
    case text(String)
    case deleted
    /// A poll, by its question (decision 016).
    case poll(String)
    /// A contact card, by the name (decision 016).
    case contact(String)
    /// Something Flim cannot show (decision 013).
    case unsupported
    /// A quiet line: a timer, a pin, a group change.
    case event(ChatEvent)
    /// Who is in a group nothing has been said in: the user first, if a member.
    case members([DisplayName], you: Bool, more: Int)
    case empty
}

public enum UnreadMark: Equatable, Sendable {
    case none
    case count(Int)
    /// Marked unread by hand, in Signal.
    case dot
}

/// Everything a row shows, made from the core's summary.
public struct ChatRow: Identifiable, Equatable, Sendable {
    public let id: String
    public var name: DisplayName
    public var kind: ChatKind
    public var preview: RowPreview
    /// The sender's first name before the preview, in groups.
    public var senderFirstName: String?
    public var time: TimeLabeler.Label?
    public var unread: UnreadMark
    public var muted: Bool
    public var pinned: Bool
    public var isRequest: Bool
    public var hasDraft: Bool

    /// Unread is told by weight and the mark, not by colour alone.
    public var isUnread: Bool { unread != .none }

    /// - Parameters:
    ///   - senderName: the name of the sender of the latest message, in a group.
    ///   - voiceTitle: the title of the latest message when it is a voice message with one.
    public static func make(
        _ summary: ChatSummary, senderName: DisplayName? = nil, voiceTitle: String? = nil, labeler: TimeLabeler
    ) -> ChatRow {
        let kind = ChatKind(chatID: summary.chatId)
        let unread: UnreadMark =
            summary.unread > 0 ? .count(Int(summary.unread)) : (summary.markedUnread ? .dot : .none)
        let hasDraft = !(summary.draft ?? "").isEmpty
        let latest = summary.latest
        return ChatRow(
            id: summary.chatId,
            name: DisplayName(summary.title, noteToSelf: summary.noteToSelf),
            kind: kind,
            preview: preview(summary, voiceTitle: voiceTitle),
            senderFirstName: kind == .group && !hasDraft && latest?.outgoing == false ? senderName?.firstName : nil,
            time: latest.map { labeler.label(forMilliseconds: $0.sentAt) } ?? (summary.activity > 0 ? labeler.label(forMilliseconds: summary.activity) : nil),
            unread: unread, muted: summary.muted, pinned: summary.pinned, isRequest: summary.request, hasDraft: hasDraft)
    }

    static func preview(_ summary: ChatSummary, voiceTitle: String?) -> RowPreview {
        if let draft = summary.draft, !draft.isEmpty { return .draft(draft) }
        let latest = summary.latest
        if summary.request {
            return .request(text: latest.flatMap { $0.kind == .text && !$0.body.isEmpty ? $0.body : nil })
        }
        guard let latest else { return .empty }
        switch latest.kind {
        case .unsupported: return .unsupported
        case .poll: return latest.deleted ? .deleted : .poll(latest.body)
        case .contact: return latest.deleted ? .deleted : .contact(latest.body)
        case .event:
            guard let event = chatEvent(body: latest.body) else { return .empty }
            if case .call(let line) = event, line.outcome == .missed { return .missedCall(line.kind) }
            return .event(event)
        case .text:
            if latest.deleted { return .deleted }
            if let attachment = AttachmentSummary.of(latest) {
                if attachment == .voiceMessage {
                    let title = voiceTitle.flatMap { $0.isEmpty ? nil : $0 }
                    return .voice(title: title)
                }
                return .attachment(attachment, caption: latest.body.isEmpty ? nil : latest.body)
            }
            return .text(latest.body)
        }
    }
}

extension ChatRow {
    /// Where the divider goes: after the pinned chats there is no divider in
    /// the card, so this is only for tests and accessibility.
    public static func pinnedFirst(_ rows: [ChatRow]) -> Bool {
        var seenUnpinned = false
        for row in rows {
            if !row.pinned { seenUnpinned = true } else if seenUnpinned { return false }
        }
        return true
    }
}
