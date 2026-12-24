// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Observation

/// Signal's private lookups. `Core` does them; tests give their own.
public protocol FindPeopleSource: Sendable {
    func findByUsername(username: String) throws -> String?
    func findByPhoneNumber(number: String) throws -> String?
}

extension Core: FindPeopleSource {}

/// "Find by username" and "Find by phone number" in New chat (decision 010).
@MainActor
@Observable
public final class FindPersonModel: Identifiable {
    public enum Kind: Equatable, Sendable {
        case username, phoneNumber
    }

    public enum State: Equatable, Sendable {
        case typing
        case looking
        /// Signal found nobody: nothing more is offered.
        case nobody
        /// What was typed is not a username, or a number with its country code.
        case invalid
        case failed
    }

    public let kind: Kind
    public private(set) var state = State.typing
    public var text = "" {
        didSet { if text != oldValue, state != .looking { state = .typing } }
    }

    private let source: any FindPeopleSource

    public init(kind: Kind, source: any FindPeopleSource) {
        self.kind = kind
        self.source = source
    }

    public var canFind: Bool { state != .looking && !text.trimmingCharacters(in: .whitespaces).isEmpty }

    /// The chat with the person, or `nil` with `state` saying why not.
    public func find() async -> String? {
        guard canFind else { return nil }
        state = .looking
        let source = source
        let kind = kind
        let text = text
        do {
            let chat = try await background {
                switch kind {
                case .username: try source.findByUsername(username: text)
                case .phoneNumber: try source.findByPhoneNumber(number: text)
                }
            }
            state = chat == nil ? .nobody : .typing
            return chat
        } catch FlimCoreBindings.Error.Invalid {
            state = .invalid
        } catch {
            state = .failed
        }
        return nil
    }
}
