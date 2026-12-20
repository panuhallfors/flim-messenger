// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import SwiftUI
import XCTest

@testable import Flim

/// Compares a screen with its reference picture (decision 006). A screen is drawn
/// on the board's 390 × 844 pt phone, in light and in dark, in English and in
/// Finnish. A missing reference is recorded and the test fails once, so that a
/// person looks at it next to the board in `specs/boards/` before keeping it.
enum Snapshot {
    static let size = CGSize(width: 390, height: 844)

    @MainActor
    static func check<Content: View>(
        _ name: String, file: StaticString = #filePath, line: UInt = #line, @ViewBuilder _ content: () -> Content
    ) {
        let view = content()
        for scheme in [ColorScheme.light, .dark] {
            for language in ["en", "fi"] {
                let label = "\(name)-\(scheme == .dark ? "dark" : "light")-\(language)"
                let framed = view
                    .environment(\.colorScheme, scheme)
                    .environment(\.locale, Locale(identifier: language))
                    .flimTheme()
                    .frame(width: size.width, height: size.height)
                    .background(Color(uiColor: scheme == .dark ? .black : .white))
                let renderer = ImageRenderer(content: framed)
                renderer.scale = 2
                guard let png = renderer.uiImage?.pngData() else {
                    XCTFail("\(label): nothing was drawn", file: file, line: line)
                    continue
                }
                let folder = URL(fileURLWithPath: "\(file)").deletingLastPathComponent().appending(path: "__Snapshots__")
                let reference = folder.appending(path: "\(label).png")
                if let expected = try? Data(contentsOf: reference) {
                    XCTAssertTrue(similar(expected, png), "\(label) differs from its reference", file: file, line: line)
                } else {
                    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                    try? png.write(to: reference)
                    XCTFail("\(label): recorded a new reference. Compare it with the board, then run again.", file: file, line: line)
                }
            }
        }
    }

    /// Equal pictures, allowing for the tiny differences between machines.
    private static func similar(_ a: Data, _ b: Data) -> Bool {
        guard let x = UIImage(data: a)?.cgImage, let y = UIImage(data: b)?.cgImage, x.width == y.width, x.height == y.height else { return false }
        guard let pa = pixels(x), let pb = pixels(y), pa.count == pb.count else { return false }
        var different = 0
        for index in stride(from: 0, to: pa.count, by: 4) where abs(Int(pa[index]) - Int(pb[index])) > 3 || abs(Int(pa[index + 1]) - Int(pb[index + 1])) > 3 || abs(Int(pa[index + 2]) - Int(pb[index + 2])) > 3 {
            different += 1
        }
        return Double(different) / Double(pa.count / 4) < 0.002
    }

    private static func pixels(_ image: CGImage) -> [UInt8]? {
        var data = [UInt8](repeating: 0, count: image.width * image.height * 4)
        guard let context = CGContext(
            data: &data, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return nil }
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return data
    }
}
