// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// How a chat or a person is named everywhere in Flim (decision 010). The core
/// has already picked the first of nickname, address-book name, profile name,
/// number and username that exists; this turns it into something to show.
public enum DisplayName: Equatable, Sendable {
    case text(String)
    /// Note to Self, in the user's language: the app words it.
    case noteToSelf
    /// Nothing is known about them.
    case unknown

    public init(_ title: Title, noteToSelf: Bool = false) {
        if noteToSelf {
            self = .noteToSelf
        } else if let name = title.name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty {
            self = .text(name)
        } else if let number = title.number, !number.isEmpty {
            self = .text(number)
        } else {
            self = .unknown
        }
    }

    /// The first name, for "Anni: …" in a group's preview.
    public var firstName: String? {
        guard case .text(let text) = self else { return nil }
        return text.split(separator: " ").first.map(String.init)
    }

    /// The letters in a picture without a photo: the first letter of up to two words.
    public var initials: String {
        guard case .text(let text) = self else { return "" }
        let letters = text.split(separator: " ").prefix(2).compactMap { $0.first }
        let result = String(letters).uppercased()
        return result.first.map { $0.isLetter ? String(result.prefix(letters.count == 1 ? 1 : 2)) : "" } ?? ""
    }
}

public enum ChatKind: Equatable, Sendable {
    case person(id: String)
    case group

    public init(chatID: String) {
        if chatID.hasPrefix("g:") {
            self = .group
        } else {
            self = .person(id: String(chatID.dropFirst(2)))
        }
    }

    /// The chat with a person, by account identifier.
    public static func chatID(forPerson id: String) -> String { "c:\(id)" }
}
