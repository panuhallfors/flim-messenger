// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// Words made from what the core says, in the phone's language (decision 005).
enum Words {
    static func name(_ name: DisplayName) -> String {
        switch name {
        case .text(let text): text
        case .noteToSelf: String(localized: "chats.noteToSelf")
        case .unknown: String(localized: "chats.unknownName")
        }
    }

    static func event(_ description: EventDescription) -> String {
        let format = NSLocalizedString(description.key, comment: "")
        return description.arguments.isEmpty ? format : String(format: format, arguments: description.arguments)
    }

    static func event(_ event: ChatEvent, names: [String: DisplayName] = [:]) -> String {
        Self.event(
            EventDescription.of(event, name: { id in names[id].map(name) ?? String(localized: "chats.unknownName") }))
    }

    static func attachment(_ summary: AttachmentSummary) -> String {
        switch summary {
        case .photos(let count): String(localized: "chats.photos \(count)")
        case .videos(let count): String(localized: "chats.videos \(count)")
        case .gif: String(localized: "chats.gif")
        case .files(let count): String(localized: "chats.files \(count)")
        case .voiceMessage: String(localized: "chats.voiceMessage")
        case .viewOnce: String(localized: "chats.viewOnce")
        }
    }

    static func time(_ label: TimeLabeler.Label?) -> String {
        switch label {
        case .time(let text), .weekday(let text), .date(let text): text
        case .yesterday: String(localized: "chats.yesterday")
        case nil: ""
        }
    }
}

extension ChatRow {
    var iconName: String? {
        switch preview {
        case .voice: "mic"
        case .attachment(let summary, _):
            switch summary {
            case .photos, .gif, .viewOnce: "camera"
            case .videos: "video"
            case .files: "doc"
            case .voiceMessage: "mic"
            }
        case .missedCall: "phone"
        default: nil
        }
    }

    /// The preview line, as one text.
    func previewText(palette: Palette) -> Text {
        var line = Text(verbatim: "")
        if let sender = senderFirstName { line = Text(verbatim: "\(sender): ") }
        switch preview {
        case .draft(let text):
            return joined(Text("chats.draft").foregroundStyle(Color(palette.accentDraft)).fontWeight(.semibold), Text(verbatim: " \(text)"))
        case .request(let text): return joined(line, Text(verbatim: text ?? ""))
        case .missedCall(let kind):
            let key: LocalizedStringKey = kind == .video ? "chat.call.videoMissed" : (kind == .group ? "chat.call.group" : "chat.call.voiceMissed")
            return Text(key).foregroundStyle(Color(palette.critical))
        case .voice(let title):
            let content = title.map { Text($0) } ?? Text("chats.voiceMessage")
            return joined(line, Text(Image(systemName: "mic")), Text(verbatim: " "), content)
        case .attachment(let summary, let caption):
            let words = Words.attachment(summary)
            let tail = caption.map { Text(verbatim: " · \($0)") } ?? Text(verbatim: "")
            return joined(line, Text(Image(systemName: iconName ?? "paperclip")), Text(verbatim: " \(words)"), tail)
        case .text(let text): return joined(line, Text(text))
        case .deleted: return joined(line, Text("chats.deleted"))
        case .poll(let question): return joined(line, Text(Image(systemName: "chart.bar")), Text(verbatim: " \(question)"))
        case .contact(let name): return joined(line, Text(Image(systemName: "person.crop.circle")), Text(verbatim: " \(name)"))
        case .unsupported: return joined(line, Text("chats.unsupported"))
        case .event(let event): return Text(Words.event(event))
        case .members(let names, let you, let more):
            var words = names.map { $0.firstName ?? Words.name($0) }
            if you { words.insert(String(localized: "chats.you"), at: 0) }
            if more > 0 { words.append(String(localized: "chats.andOthers \(more)")) }
            return Text(verbatim: words.formatted(.list(type: .and, width: .narrow)))
        case .empty: return Text(verbatim: "")
        }
    }
}

/// Texts one after another, each keeping its own style.
private func joined(_ parts: Text...) -> Text {
    parts.reduce(Text(verbatim: "")) { line, part in Text("\(line)\(part)") }
}
