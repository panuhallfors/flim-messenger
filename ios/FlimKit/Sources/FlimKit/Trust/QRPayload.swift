// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Foundation

/// Reads the bytes of a QR code in byte mode from its error-corrected payload.
/// Signal's safety-number code holds raw bytes, which the camera's text value
/// would damage, so the app reads the payload and takes the bytes from it.
public enum QRPayload {
    /// - Parameters:
    ///   - payload: the data bits of the symbol, from mode indicator on.
    ///   - version: the symbol version, 1 to 40.
    /// - Returns: the bytes, or `nil` if the first segment is not byte mode.
    public static func byteModeData(payload: Data, version: Int) -> Data? {
        var reader = BitReader(payload)
        guard reader.read(4) == 0b0100 else { return nil }
        let countBits = version <= 9 ? 8 : 16
        guard let count = reader.read(countBits) else { return nil }
        var bytes = Data()
        for _ in 0..<count {
            guard let byte = reader.read(8) else { return nil }
            bytes.append(UInt8(byte))
        }
        return bytes
    }

    private struct BitReader {
        let data: Data
        var position = 0

        init(_ data: Data) { self.data = data }

        mutating func read(_ bits: Int) -> Int? {
            guard position + bits <= data.count * 8 else { return nil }
            var value = 0
            for _ in 0..<bits {
                let byte = data[data.startIndex + position / 8]
                let bit = Int(byte >> (7 - UInt8(position % 8))) & 1
                value = value << 1 | bit
                position += 1
            }
            return value
        }
    }
}
