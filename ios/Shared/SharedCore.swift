// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Security

/// What the app and the notification extension share: the database directory in
/// the app group and its key in the keychain (decision 009).
enum SharedCore {
    // The generated core bindings declare `Error` in this target, so a bare
    // `Error` would be that enum and this would be read as a raw-value type.
    enum Failure: Swift.Error, Sendable {
        case noAppGroup
        case noKey
        case keychain(OSStatus)
    }

    static func directory() throws -> URL {
        guard let group = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: "group.me.flim")
        else { throw Failure.noAppGroup }
        var directory = group.appending(path: "Flim", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(
            at: directory, withIntermediateDirectories: true,
            attributes: [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication])
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try directory.setResourceValues(values)
        return directory
    }

    /// Opens the core. Only the app may make the key, so that the extension
    /// never starts a second, empty account.
    static func open(creatingKey: Bool) throws -> Core {
        let key = try storedKey() ?? (creatingKey ? makeKey() : nil)
        guard let key else { throw Failure.noKey }
        let path = try directory().path(percentEncoded: false)
        // The log is for finding faults: without it Flim still works (decision 019).
        try? startLogging(directory: path)
        return try Core(directory: path, key: key)
    }

    // A fresh dictionary each call. A stored `[CFString: Any]` is not
    // `Sendable`, so Swift 6 rejects it as shared mutable state.
    private static var item: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "me.flim.database",
            kSecAttrAccount as String: "key",
        ]
    }

    /// Forgets the key when the user unlinks, so that nothing is left (decision 009).
    static func deleteKey() {
        SecItemDelete(item as CFDictionary)
    }

    private static func storedKey() throws -> Data? {
        var query = item
        query[kSecReturnData as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess else { throw Failure.keychain(status) }
        return result as? Data
    }

    private static func makeKey() throws -> Data {
        var key = Data(count: Int(databaseKeyLength()))
        let random = key.withUnsafeMutableBytes { SecRandomCopyBytes(kSecRandomDefault, $0.count, $0.baseAddress!) }
        guard random == errSecSuccess else { throw Failure.keychain(random) }
        var attributes = item
        attributes[kSecValueData as String] = key
        attributes[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(attributes as CFDictionary, nil)
        guard status == errSecSuccess else { throw Failure.keychain(status) }
        return key
    }
}
