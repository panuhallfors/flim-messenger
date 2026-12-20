// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation
import Testing

/// Decision 005: every text exists in English and Finnish, and the app uses
/// only texts that exist. Checks the catalogs and the Swift sources in the checkout.
@Suite("005 languages") struct StringCatalogTests {
    private static let ios = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()

    private struct Catalog {
        let name: String
        let strings: [String: [String: String]]  // key -> language -> value
    }

    private static func load(_ relative: String) throws -> Catalog {
        let data = try Data(contentsOf: ios.appending(path: relative))
        let root = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        let entries = try #require(root["strings"] as? [String: Any])
        var strings: [String: [String: String]] = [:]
        for (key, entry) in entries {
            let localizations = ((entry as? [String: Any])?["localizations"] as? [String: Any]) ?? [:]
            var values: [String: String] = [:]
            for (language, localization) in localizations {
                let unit = (localization as? [String: Any])?["stringUnit"] as? [String: Any]
                if let value = unit?["value"] as? String, unit?["state"] as? String == "translated" { values[language] = value }
            }
            strings[key] = values
        }
        return Catalog(name: relative, strings: strings)
    }

    private static let catalogs = ["Flim/Localizable.xcstrings", "NotificationService/Localizable.xcstrings"]

    /// `%@`, `%lld`, `%1$@` and so on, in order of appearance, without the positions.
    private static func placeholders(_ text: String) -> [String] {
        let pattern = try! NSRegularExpression(pattern: "%(?:\\d+\\$)?(?:ll)?[@dsfu]")
        let range = NSRange(text.startIndex..., in: text)
        return pattern.matches(in: text, range: range).map {
            String(text[Range($0.range, in: text)!]).replacingOccurrences(of: "\\d+\\$", with: "", options: .regularExpression)
        }
    }

    @Test(arguments: catalogs)
    func everyTextIsInEnglishAndFinnish(path: String) throws {
        let catalog = try Self.load(path)
        for (key, values) in catalog.strings.sorted(by: { $0.key < $1.key }) {
            for language in ["en", "fi"] {
                #expect(!(values[language] ?? "").isEmpty, "\(path): \(key) has no \(language) text")
            }
            if let en = values["en"], let fi = values["fi"] {
                #expect(
                    Self.placeholders(en).sorted() == Self.placeholders(fi).sorted(),
                    "\(path): \(key) has different placeholders in English and Finnish")
            }
        }
    }

    @Test func theAppUsesOnlyTextsThatExist() throws {
        let known = try Self.catalogs.map { try Self.load($0) }.flatMap { $0.strings.keys }
        // A key is `area.name`, where the area is the first part of some catalog key.
        let areas = Set(known.map { String($0.split(separator: ".").first ?? "") })
        let literal = try NSRegularExpression(pattern: "\"([a-z][A-Za-z0-9]*(?:\\.[A-Za-z0-9]+)+)(?: [^\"]*)?\"")
        let knownBase = Set(known.map { String($0.split(separator: " ").first ?? "") })

        // Identifiers that look like keys: the app group.
        let notTexts: Set<String> = ["group.me.flim"]
        var missing: [String] = []
        for folder in ["Flim", "NotificationService", "Shared"] {
            let directory = Self.ios.appending(path: folder)
            let files = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
            for file in files where file.pathExtension == "swift" {
                let text = try String(contentsOf: file, encoding: .utf8)
                for match in literal.matches(in: text, range: NSRange(text.startIndex..., in: text)) {
                    let key = String(text[Range(match.range(at: 1), in: text)!])
                    if areas.contains(String(key.split(separator: ".").first ?? "")) && !knownBase.contains(key) && !notTexts.contains(key) {
                        missing.append("\(file.lastPathComponent): \(key)")
                    }
                }
            }
        }
        #expect(missing.isEmpty, "Texts used but not in a catalog: \(missing.sorted())")
    }

    /// What is shared by the app and the notification extension needs its texts in both catalogs.
    @Test func sharedCodeHasItsTextsInBothCatalogs() throws {
        let literal = try NSRegularExpression(pattern: "\"(notification\\.[A-Za-z0-9]+)(?: [^\"]*)?\"")
        let directory = Self.ios.appending(path: "Shared")
        let files = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)?.compactMap { $0 as? URL } ?? []
        var used: Set<String> = []
        for file in files where file.pathExtension == "swift" {
            let text = try String(contentsOf: file, encoding: .utf8)
            for match in literal.matches(in: text, range: NSRange(text.startIndex..., in: text)) {
                used.insert(String(text[Range(match.range(at: 1), in: text)!]))
            }
        }
        #expect(!used.isEmpty)
        for path in Self.catalogs {
            let catalog = try Self.load(path)
            let bases = Set(catalog.strings.keys.map { String($0.split(separator: " ").first ?? "") })
            for key in used { #expect(bases.contains(key), "\(path) lacks \(key)") }
        }
    }

    @Test func englishIsTheSourceLanguage() throws {
        for path in Self.catalogs {
            let data = try Data(contentsOf: Self.ios.appending(path: path))
            let root = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
            #expect(root["sourceLanguage"] as? String == "en")
        }
    }
}
