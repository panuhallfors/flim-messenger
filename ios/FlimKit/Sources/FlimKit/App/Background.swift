// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Synchronization

/// Runs a blocking call of the core off the main thread and gives the result back.
/// The core's calls open a database or wait for the network, so none of them
/// belongs on the main thread.
public func background<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
    try await Task.detached(priority: .userInitiated) { try work() }.value
}

/// Tells the screens that something stored has changed: a fetch brought
/// messages, or the user did something. Each listener gets its own stream, and
/// changes that come close together are folded into one.
public final class ChangeCenter: Sendable {
    private let listeners = Mutex<[UUID: AsyncStream<Void>.Continuation]>([:])

    public init() {}

    /// A stream that yields once for each burst of changes. Ends when the caller stops listening.
    public func changes() -> AsyncStream<Void> {
        let id = UUID()
        return AsyncStream(Void.self, bufferingPolicy: .bufferingNewest(1)) { continuation in
            listeners.withLock { $0[id] = continuation }
            continuation.onTermination = { [weak self] _ in
                _ = self?.listeners.withLock { $0.removeValue(forKey: id) }
            }
        }
    }

    public func post() {
        let all = listeners.withLock { Array($0.values) }
        for continuation in all { continuation.yield() }
    }
}
