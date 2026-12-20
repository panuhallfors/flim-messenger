// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import CoreImage.CIFilterBuiltins
import SwiftUI

/// A QR code, dark on white in both appearances so that it scans (decision 006).
struct QRCodeView: View {
    let text: String

    var body: some View {
        if let image = Self.image(for: text) {
            Image(uiImage: image)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .accessibilityLabel("link.qrLabel")
        }
    }

    static func image(for text: String) -> UIImage? { image(for: Data(text.utf8)) }

    static func image(for message: Data) -> UIImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = message
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 8, y: 8))
        guard let cgImage = CIContext().createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
}
