// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Security

/// What the app and the notification extension share: the database directory in
/// the app group and its key in the keychain (decision 009).
enum SharedCore {
    enum Failure: Error {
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
        return try Core(directory: directory().path(percentEncoded: false), key: key)
    }

    private static let item: [CFString: Any] = [
        kSecClass: kSecClassGenericPassword,
        kSecAttrService: "me.flim.database",
        kSecAttrAccount: "key",
    ]

    private static func storedKey() throws -> Data? {
        var query = item
        query[kSecReturnData] = true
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
        attributes[kSecValueData] = key
        attributes[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let status = SecItemAdd(attributes as CFDictionary, nil)
        guard status == errSecSuccess else { throw Failure.keychain(status) }
        return key
    }
}
