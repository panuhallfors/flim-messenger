// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import Foundation
import Security

/// Keeps the transcription setup. Keys and the invitation code are in the
/// Keychain, this phone only and never synced; the rest is in ordinary settings
/// (decision 024).
final class KeychainMethodStore: MethodStore {
    private let service = "me.flim.transcription"
    private var defaults: UserDefaults { .standard }
    private enum Name {
        static let transcriptionKey = "customTranscriptionKey"
        static let summaryKey = "customSummaryKey"
        static let code = "flimCode"
        static let inUse = "briefInUse"
        static let custom = "briefCustom"
        static let device = "briefDeviceConfirmed"
    }

    func load() -> MethodSettings {
        var settings = MethodSettings()
        settings.inUse = defaults.string(forKey: Name.inUse).flatMap(MethodKind.init(rawValue:))
        settings.deviceConfirmed = defaults.bool(forKey: Name.device)
        settings.flimCode = read(Name.code)
        if let fields = defaults.dictionary(forKey: Name.custom) as? [String: String] {
            var server = CustomServer()
            server.transcriptionAddress = fields["transcriptionAddress"] ?? ""
            server.transcriptionModel = fields["transcriptionModel"] ?? ""
            server.summaryAddress = fields["summaryAddress"] ?? ""
            server.summaryModel = fields["summaryModel"] ?? ""
            server.transcriptionKey = read(Name.transcriptionKey) ?? ""
            server.summaryKey = read(Name.summaryKey) ?? ""
            settings.custom = server
        }
        return settings
    }

    func save(_ settings: MethodSettings) {
        defaults.set(settings.inUse?.rawValue, forKey: Name.inUse)
        defaults.set(settings.deviceConfirmed, forKey: Name.device)
        write(Name.code, settings.flimCode)
        if let server = settings.custom {
            defaults.set(
                [
                    "transcriptionAddress": server.transcriptionAddress, "transcriptionModel": server.transcriptionModel,
                    "summaryAddress": server.summaryAddress, "summaryModel": server.summaryModel,
                ], forKey: Name.custom)
            write(Name.transcriptionKey, server.transcriptionKey)
            write(Name.summaryKey, server.summaryKey.isEmpty ? nil : server.summaryKey)
        } else {
            defaults.removeObject(forKey: Name.custom)
            write(Name.transcriptionKey, nil)
            write(Name.summaryKey, nil)
        }
    }

    /// Removes everything: unlinking and "delete everything" leave no keys behind.
    func erase() { save(MethodSettings()) }

    private func query(_ name: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: name]
    }

    private func read(_ name: String) -> String? {
        var request = query(name)
        request[kSecReturnData as String] = true
        request[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: AnyObject?
        guard SecItemCopyMatching(request as CFDictionary, &result) == errSecSuccess, let data = result as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    private func write(_ name: String, _ value: String?) {
        SecItemDelete(query(name) as CFDictionary)
        guard let value, let data = value.data(using: .utf8) else { return }
        var item = query(name)
        item[kSecValueData as String] = data
        // This phone only: never in a backup or on another device.
        item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(item as CFDictionary, nil)
    }
}
