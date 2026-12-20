// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation

/// How photos and videos sit in a bubble (decision 016, board S28).
public enum MediaLayout {
    /// One photo keeps its shape, but never takes more height than this
    /// multiple of its width.
    public static let tallestSingle = 1.25
    public static let widestSingle = 2.0

    /// The size of a single photo or video in a bubble of the given width.
    public static func single(width: UInt32?, height: UInt32?, bubbleWidth: Double) -> (width: Double, height: Double) {
        guard let width, let height, width > 0, height > 0 else { return (bubbleWidth, bubbleWidth * 0.75) }
        let ratio = Double(height) / Double(width)
        let clamped = min(max(ratio, 1 / widestSingle), tallestSingle)
        return (bubbleWidth, bubbleWidth * clamped)
    }

    /// Several photos form a grid: the number of cells in each row, and how
    /// many more are hidden behind a "+N" on the last cell (at most four are shown).
    public static func grid(count: Int) -> (rows: [Int], more: Int) {
        switch count {
        case ..<1: return ([], 0)
        case 1: return ([1], 0)
        case 2: return ([2], 0)
        case 3: return ([1, 2], 0)
        case 4: return ([2, 2], 0)
        default: return ([2, 2], count - 4)
        }
    }

    /// "1:05" for a video's length.
    public static func duration(seconds: Double) -> String {
        let total = max(Int(seconds.rounded()), 0)
        let hours = total / 3600
        let minutes = (total % 3600) / 60
        let rest = total % 60
        return hours > 0
            ? String(format: "%d:%02d:%02d", hours, minutes, rest) : String(format: "%d:%02d", minutes, rest)
    }

    /// "1.2 MB" for a file's size.
    public static func size(bytes: UInt64, locale: Locale = .current) -> String {
        Int64(bytes).formatted(.byteCount(style: .file).locale(locale))
    }

    /// What a file shows beside its name: the kind in words from the content type.
    public enum FileKind: Equatable, Sendable {
        case pdf, document, spreadsheet, archive, audio, other

        public init(contentType: String, fileName: String?) {
            let ext = (fileName as NSString?)?.pathExtension.lowercased() ?? ""
            if contentType == "application/pdf" || ext == "pdf" { self = .pdf }
            else if ["doc", "docx", "odt", "txt", "rtf", "pages"].contains(ext) || contentType.hasPrefix("text/") { self = .document }
            else if ["xls", "xlsx", "csv", "ods", "numbers"].contains(ext) { self = .spreadsheet }
            else if ["zip", "rar", "7z", "gz", "tar"].contains(ext) { self = .archive }
            else if contentType.hasPrefix("audio/") { self = .audio }
            else { self = .other }
        }
    }
}

/// How a picture is made smaller before it is sent: "standard" or "high" quality.
public enum SendQuality: Equatable, Sendable, CaseIterable {
    case standard
    case high

    /// The longest side in pixels.
    public var longestSide: Double { self == .standard ? 1600 : 4096 }
    public var jpegQuality: Double { self == .standard ? 0.75 : 0.9 }

    /// The size to draw a picture at, never larger than it is.
    public func target(width: Double, height: Double) -> (width: Double, height: Double) {
        let longest = max(width, height)
        guard longest > longestSide else { return (width, height) }
        let scale = longestSide / longest
        return ((width * scale).rounded(), (height * scale).rounded())
    }
}

/// Which formats the core can clean and which the app must re-make as JPEG
/// first (HEIC and the like), and what a video needs (decision 016).
public enum MediaPreparation: Equatable, Sendable {
    /// The core cleans it.
    case sendAsIs
    /// Re-draw it as JPEG, which also drops where it was taken.
    case convertToJPEG
    /// Export it again without its metadata.
    case exportVideo
    /// A file Flim does not look into.
    case file

    public static func of(contentType: String) -> MediaPreparation {
        let type = contentType.lowercased()
        if ["image/jpeg", "image/jpg", "image/png", "image/webp", "image/gif"].contains(type) { return .sendAsIs }
        if type.hasPrefix("image/") { return .convertToJPEG }
        if type.hasPrefix("video/") { return .exportVideo }
        return .file
    }
}

/// When a received attachment is fetched without being asked (decision 016):
/// photos and files by themselves on Wi-Fi; on a mobile network photos do, and
/// large items wait for a tap. Until a request is accepted nothing is fetched.
public struct AutoDownload: Sendable {
    public static let mobileLimit: UInt64 = 5_000_000

    public static func shouldFetch(contentType: String, size: UInt64, onWifi: Bool, accepted: Bool) -> Bool {
        guard accepted else { return false }
        if onWifi { return true }
        return contentType.hasPrefix("image/") && size <= mobileLimit
    }
}
