// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVFoundation
import FlimCoreBindings
import FlimKit
import PencilKit
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Makes what the user chose ready to send: pictures re-drawn without where
/// they were taken, videos exported without their metadata, files copied
/// (decision 016). The files live in a temporary folder that is emptied after sending.
enum MediaPreparer {
    enum Failure: Swift.Error { case unreadable }

    static var folder: URL {
        let url = FileManager.default.temporaryDirectory.appending(path: "outgoing", directoryHint: .isDirectory)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    /// Removes the temporary files, after the core has made its own copies.
    static func clean(_ files: [OutgoingFile]) {
        for file in files { try? FileManager.default.removeItem(atPath: file.path) }
    }

    static func prepare(_ item: PhotosPickerItem, quality: SendQuality) async throws -> OutgoingFile {
        let type = item.supportedContentTypes.first
        if let type, type.conforms(to: .movie) {
            guard let movie = try await item.loadTransferable(type: PickedMovie.self) else { throw Failure.unreadable }
            return try await exportVideo(movie.url)
        }
        guard let data = try await item.loadTransferable(type: Data.self) else { throw Failure.unreadable }
        return try image(data, contentType: type?.preferredMIMEType ?? "image/jpeg", quality: quality)
    }

    /// Pictures the core can clean are sent as they are unless they are too large;
    /// the others, such as HEIC, are drawn again as JPEG, which drops the metadata.
    static func image(_ data: Data, contentType: String, quality: SendQuality) throws -> OutgoingFile {
        let preparation = MediaPreparation.of(contentType: contentType)
        guard let picture = UIImage(data: data) else { throw Failure.unreadable }
        let size = quality.target(width: picture.size.width * picture.scale, height: picture.size.height * picture.scale)
        let animated = contentType == "image/gif"
        if preparation == .sendAsIs, animated || (picture.size.width * picture.scale <= quality.longestSide && picture.size.height * picture.scale <= quality.longestSide) {
            let name = "\(UUID().uuidString).\(UTType(mimeType: contentType)?.preferredFilenameExtension ?? "jpg")"
            let url = folder.appending(path: name)
            try data.write(to: url)
            return OutgoingFile(path: url.path(percentEncoded: false), contentType: contentType, fileName: nil, voiceMessage: false, width: UInt32(size.width), height: UInt32(size.height))
        }
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let drawn = UIGraphicsImageRenderer(size: CGSize(width: size.width, height: size.height), format: format).jpegData(withCompressionQuality: quality.jpegQuality) { _ in
            picture.draw(in: CGRect(x: 0, y: 0, width: size.width, height: size.height))
        }
        let url = folder.appending(path: "\(UUID().uuidString).jpg")
        try drawn.write(to: url)
        return OutgoingFile(path: url.path(percentEncoded: false), contentType: "image/jpeg", fileName: nil, voiceMessage: false, width: UInt32(size.width), height: UInt32(size.height))
    }

    /// The copy of a prepared picture that is sent at standard quality; anything else is as it is.
    static func lowered(_ file: OutgoingFile) throws -> OutgoingFile {
        guard file.contentType.hasPrefix("image/"), file.contentType != "image/gif" else { return file }
        let data = try Data(contentsOf: URL(fileURLWithPath: file.path))
        return try image(data, contentType: file.contentType, quality: .standard)
    }

    /// A picture with a drawing on it, as a JPEG the size of the picture.
    static func drawn(_ picture: UIImage, drawing: PKDrawing, canvas: CGRect) throws -> OutgoingFile {
        let pixels = CGSize(width: picture.size.width * picture.scale, height: picture.size.height * picture.scale)
        let format = UIGraphicsImageRendererFormat.default()
        format.scale = 1
        let scale = pixels.width / max(canvas.width, 1)
        var strokes = UIImage()
        UITraitCollection(userInterfaceStyle: .light).performAsCurrent { strokes = drawing.image(from: canvas, scale: scale) }
        let data = UIGraphicsImageRenderer(size: pixels, format: format).jpegData(withCompressionQuality: SendQuality.high.jpegQuality) { _ in
            picture.draw(in: CGRect(origin: .zero, size: pixels))
            strokes.draw(in: CGRect(origin: .zero, size: pixels))
        }
        let url = folder.appending(path: "\(UUID().uuidString).jpg")
        try data.write(to: url)
        return OutgoingFile(path: url.path(percentEncoded: false), contentType: "image/jpeg", fileName: nil, voiceMessage: false, width: UInt32(pixels.width), height: UInt32(pixels.height))
    }

    /// Exports a video again without its metadata, so that where it was filmed is not sent.
    static func exportVideo(_ source: URL) async throws -> OutgoingFile {
        let asset = AVURLAsset(url: source)
        guard let session = AVAssetExportSession(asset: asset, presetName: AVAssetExportPresetHighestQuality) else { throw Failure.unreadable }
        let url = folder.appending(path: "\(UUID().uuidString).mp4")
        session.metadata = []
        session.metadataItemFilter = .forSharing()
        try await session.export(to: url, as: .mp4)
        let size = try await asset.loadTracks(withMediaType: .video).first?.load(.naturalSize) ?? .zero
        return OutgoingFile(path: url.path(percentEncoded: false), contentType: "video/mp4", fileName: nil, voiceMessage: false, width: UInt32(size.width), height: UInt32(size.height))
    }

    /// A file from the Files app: copied, so that the app can read it after the picker closes.
    static func file(at source: URL) throws -> OutgoingFile {
        let scoped = source.startAccessingSecurityScopedResource()
        defer { if scoped { source.stopAccessingSecurityScopedResource() } }
        let target = folder.appending(path: "\(UUID().uuidString)-\(source.lastPathComponent)")
        try FileManager.default.copyItem(at: source, to: target)
        let type = UTType(filenameExtension: source.pathExtension)?.preferredMIMEType ?? "application/octet-stream"
        return OutgoingFile(path: target.path(percentEncoded: false), contentType: type, fileName: source.lastPathComponent, voiceMessage: false, width: nil, height: nil)
    }
}

/// A video from the photo picker, copied to a place the app can read.
struct PickedMovie: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(contentType: .movie) { movie in SentTransferredFile(movie.url) } importing: { received in
            let copy = MediaPreparer.folder.appending(path: "\(UUID().uuidString).\(received.file.pathExtension)")
            try FileManager.default.copyItem(at: received.file, to: copy)
            return PickedMovie(url: copy)
        }
    }
}
