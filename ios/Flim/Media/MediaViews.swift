// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVKit
import FlimCoreBindings
import FlimKit
import PhotosUI
import SwiftUI
import UniformTypeIdentifiers

/// Pictures from the core, decrypted in memory and kept for a short while only.
final class PictureCache: Sendable {
    static let shared = PictureCache()
    private let cache = NSCache<NSNumber, UIImage>()

    func picture(id: Int64, core: any MediaReading) async -> UIImage? {
        if let found = cache.object(forKey: NSNumber(value: id)) { return found }
        guard let data = try? await background({ try core.attachmentContents(attachmentId: id) }), let image = UIImage(data: data) else { return nil }
        cache.setObject(image, forKey: NSNumber(value: id))
        return image
    }

    func forget() { cache.removeAllObjects() }
}

/// What reading an attachment needs from the core.
protocol MediaReading: Sendable {
    func attachmentContents(attachmentId: Int64) throws -> Data?
    func attachmentOpen(attachmentId: Int64) throws -> String?
    func attachmentClose(path: String) throws
    func fetchAttachment(attachmentId: Int64) throws
}

extension Core: MediaReading {}

private struct CoreKey: EnvironmentKey {
    static let defaultValue: (any MediaReading)? = nil
}

private struct SetupKey: EnvironmentKey {
    static let defaultValue: @MainActor () -> Void = {}
}

private struct ViewerKey: EnvironmentKey {
    static let defaultValue: @MainActor (Int64) -> Void = { _ in }
}

extension EnvironmentValues {
    var mediaCore: (any MediaReading)? {
        get { self[CoreKey.self] }
        set { self[CoreKey.self] = newValue }
    }

    /// Opens the transcription choice (decision 024).
    var openTranscriptionSetup: @MainActor () -> Void {
        get { self[SetupKey.self] }
        set { self[SetupKey.self] = newValue }
    }

    /// Opens the viewer at this attachment.
    var openViewer: @MainActor (Int64) -> Void {
        get { self[ViewerKey.self] }
        set { self[ViewerKey.self] = newValue }
    }
}

/// The attachments of a message (decisions 016 and 017).
struct MessageMedia: View {
    let item: MessageItem
    @Environment(\.palette) private var palette

    var body: some View {
        let attachments = item.message.attachments.filter { !$0.voiceMessage }
        VStack(alignment: .leading, spacing: 6) {
            if item.message.viewOnce && !attachments.isEmpty {
                ViewOnceRow(item: item)
            } else {
                let visual = attachments.filter { $0.contentType.hasPrefix("image/") || $0.contentType.hasPrefix("video/") }
                if visual.count == 1 {
                    let size = MediaLayout.single(width: visual[0].width, height: visual[0].height, bubbleWidth: 240)
                    AttachmentTile(attachment: visual[0]).frame(width: size.width, height: size.height)
                } else if visual.count > 1 {
                    MediaGrid(attachments: visual)
                }
                ForEach(attachments.filter { !visual.contains($0) }, id: \.id) { FileRow(attachment: $0) }
            }
            if let voice = item.voiceAttachment { VoiceMessageView(item: item, attachment: voice) }
        }
    }
}

struct MediaGrid: View {
    let attachments: [FlimCoreBindings.Attachment]

    var body: some View {
        let layout = MediaLayout.grid(count: attachments.count)
        let rows: [Range<Int>] = layout.rows.reduce(into: []) { result, cells in
            let start = result.last?.upperBound ?? 0
            result.append(start..<start + cells)
        }
        VStack(spacing: 3) {
            ForEach(rows, id: \.lowerBound) { range in
                HStack(spacing: 3) {
                    ForEach(range, id: \.self) { at in
                        AttachmentTile(attachment: attachments[at]).frame(width: range.count == 1 ? 240 : 118.5, height: 118.5)
                            .overlay {
                                if layout.more > 0, at == 3 {
                                    Color.black.opacity(0.5).overlay { Text("+\(layout.more)").font(.title2.bold()).foregroundStyle(.white) }
                                }
                            }
                    }
                }
            }
        }
        .frame(width: 240)
    }
}

/// One photo or video: the picture, a play button for video, and what to do while it is not here.
struct AttachmentTile: View {
    let attachment: FlimCoreBindings.Attachment
    @Environment(\.mediaCore) private var core
    @Environment(\.openViewer) private var openViewer
    @Environment(\.palette) private var palette
    @State private var image: UIImage?
    @State private var fetching = false

    var body: some View {
        ZStack {
            Color(palette.avatarBackground)
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
            } else if attachment.state == .waiting {
                Button { fetch() } label: {
                    Image(systemName: fetching ? "hourglass" : "arrow.down.circle").font(.system(size: 30)).foregroundStyle(Color(palette.icon))
                }
                .accessibilityLabel("media.download")
            } else if attachment.state == .failed {
                Button { fetch() } label: { Image(systemName: "exclamationmark.arrow.circlepath").font(.system(size: 28)).foregroundStyle(Color(palette.critical)) }
                    .accessibilityLabel("common.retry")
            }
            if attachment.contentType.hasPrefix("video/"), attachment.state == .present {
                Image(systemName: "play.fill").foregroundStyle(.white).padding(14).background(.black.opacity(0.45), in: Circle())
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: 12))
        .onTapGesture { if attachment.state == .present { openViewer(attachment.id) } }
        .accessibilityAddTraits(.isButton)
        .task(id: attachment.state) {
            guard attachment.state == .present, attachment.contentType.hasPrefix("image/"), let core else { return }
            image = await PictureCache.shared.picture(id: attachment.id, core: core)
        }
    }

    private func fetch() {
        guard let core, !fetching else { return }
        fetching = true
        Task {
            _ = try? await background { try core.fetchAttachment(attachmentId: attachment.id) }
            fetching = false
        }
    }
}

struct FileRow: View {
    let attachment: FlimCoreBindings.Attachment
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon).font(.system(size: 22)).foregroundStyle(Color(palette.icon))
            VStack(alignment: .leading, spacing: 1) {
                Text(attachment.fileName ?? String(localized: "media.file")).font(.system(size: 15, weight: .medium)).lineLimit(1)
                Text(MediaLayout.size(bytes: attachment.size)).font(.system(size: 12.5)).foregroundStyle(Color(palette.textSecondary))
            }
        }
        .frame(minWidth: 200, alignment: .leading)
    }

    private var icon: String {
        switch MediaLayout.FileKind(contentType: attachment.contentType, fileName: attachment.fileName) {
        case .pdf: "doc.richtext"
        case .document: "doc.text"
        case .spreadsheet: "tablecells"
        case .archive: "archivebox"
        case .audio: "waveform"
        case .other: "doc"
        }
    }
}

/// A view-once message: opened once, then gone, on all the user's devices.
struct ViewOnceRow: View {
    let item: MessageItem
    @Environment(\.palette) private var palette

    var body: some View {
        Label("media.viewOnce", systemImage: "flame").font(.system(size: 15, weight: .medium)).foregroundStyle(Color(palette.textSecondary))
    }
}

/// Voice messages are decision 017's; shown there.
struct VoiceMessageView: View {
    let item: MessageItem
    let attachment: FlimCoreBindings.Attachment

    @Environment(\.openTranscriptionSetup) private var openSetup

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            VoicePlayerView(item: item, attachment: attachment)
            BriefLine(messageID: item.message.id, openSetup: openSetup)
        }
    }
}

/// The tray under "+" (board S24): Gallery, Camera, File, Contact, Location and Poll (decision 016).
struct AttachTray: View {
    let chooseFiles: ([OutgoingFile]) -> Void
    let camera: () -> Void
    let contact: () -> Void
    let location: () -> Void
    let poll: () -> Void
    @State private var pickedItems: [PhotosPickerItem] = []
    @State private var importing = false
    @Environment(\.palette) private var palette
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 14) {
            SheetHeader(title: "media.attach", close: { dismiss() })
            Card {
                PhotosPicker(selection: $pickedItems, maxSelectionCount: MediaSendModel.maximumItems, matching: .any(of: [.images, .videos])) { row("media.gallery", "photo.on.rectangle") }
                RowDivider(inset: 14)
                Button { camera() } label: { row("media.camera", "camera") }.buttonStyle(.plain)
                RowDivider(inset: 14)
                Button { importing = true } label: { row("media.fileRow", "doc") }.buttonStyle(.plain)
                RowDivider(inset: 14)
                Button { contact() } label: { row("media.contact", "person.crop.circle") }.buttonStyle(.plain)
                RowDivider(inset: 14)
                Button { location() } label: { row("media.location", "mappin.and.ellipse") }.buttonStyle(.plain)
                RowDivider(inset: 14)
                Button { poll() } label: { row("media.poll", "chart.bar") }.buttonStyle(.plain)
            }
            Spacer()
        }
        .background(Color(palette.sheetCanvas))
        .presentationDetents([.medium, .large])
        .fileImporter(isPresented: $importing, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            guard let urls = try? result.get() else { return }
            let files = urls.compactMap { try? MediaPreparer.file(at: $0) }
            if !files.isEmpty { chooseFiles(files) }
        }
        .onChange(of: pickedItems) { _, items in
            guard !items.isEmpty else { return }
            Task {
                var files: [OutgoingFile] = []
                for item in items { if let file = try? await MediaPreparer.prepare(item, quality: .standard) { files.append(file) } }
                pickedItems = []
                if !files.isEmpty { chooseFiles(files) }
            }
        }
    }

    private func row(_ title: LocalizedStringKey, _ image: String) -> some View {
        HStack { Image(systemName: image).frame(width: 28); Text(title); Spacer() }.padding(14).foregroundStyle(Color(palette.textPrimary))
    }
}

/// Before sending (board S26): caption, standard or high quality, view once.
struct MediaPreview: View {
    @Bindable var model: MediaSendModel
    let close: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                GlassCircleButton(systemImage: "xmark", label: "common.cancel", surface: .media) { MediaPreparer.clean(model.items.map(\.file)); close() }
                Spacer()
                Picker("media.quality", selection: $model.quality) {
                    Text("media.standard").tag(SendQuality.standard)
                    Text("media.high").tag(SendQuality.high)
                }.pickerStyle(.segmented).frame(width: 180)
            }
            .padding(.horizontal, Metrics.screenMargin).padding(.top, 12)
            if model.failure != nil { Text("media.failed").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.critical)) }
            ScrollView(.horizontal) {
                HStack(spacing: 8) {
                    ForEach(model.items) { item in
                        PreviewThumbnail(file: item.file).overlay(alignment: .topTrailing) {
                            Button { model.remove(item) } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.white, .black.opacity(0.5)) }.padding(4)
                        }
                    }
                }.padding(.horizontal, Metrics.screenMargin)
            }
            Spacer()
            HStack(spacing: 8) {
                TextField("media.caption", text: $model.caption, axis: .vertical).padding(.horizontal, 16).frame(minHeight: 42)
                    .background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: 21))
                if model.viewOnceAllowed {
                    Button { model.setViewOnce(!model.viewOnce) } label: {
                        Image(systemName: model.viewOnce ? "flame.fill" : "flame").frame(width: 42, height: 42).glass(in: Circle())
                    }.accessibilityLabel("media.viewOnce")
                }
                PrimaryCircleButton(systemImage: "paperplane", label: "chat.send") {
                    Task { await model.send(); if model.sent { MediaPreparer.clean(model.items.map(\.file)); close() } }
                }
            }
            .padding(.horizontal, 12).padding(.bottom, 8)
        }
        .background(Canvas())
    }
}

struct PreviewThumbnail: View {
    let file: OutgoingFile
    var body: some View {
        Group {
            if file.contentType.hasPrefix("image/"), let image = UIImage(contentsOfFile: file.path) {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                Image(systemName: file.contentType.hasPrefix("video/") ? "video" : "doc").font(.largeTitle).frame(maxWidth: .infinity, maxHeight: .infinity).background(.quaternary)
            }
        }
        .frame(width: 200, height: 260).clipShape(RoundedRectangle(cornerRadius: 16))
    }
}

/// The system camera, for a photo or a video. A camera of Flim's own, with tap for a photo and hold for a video, replaces it later.
struct CameraPicker: UIViewControllerRepresentable {
    let picked: (URL?, UIImage?) -> Void

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let controller = UIImagePickerController()
        controller.sourceType = .camera
        controller.mediaTypes = [UTType.image.identifier, UTType.movie.identifier]
        controller.delegate = context.coordinator
        return controller
    }

    func updateUIViewController(_ controller: UIImagePickerController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(picked) }

    final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let picked: (URL?, UIImage?) -> Void
        init(_ picked: @escaping (URL?, UIImage?) -> Void) { self.picked = picked }

        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            picker.dismiss(animated: true)
            picked(info[.mediaURL] as? URL, info[.originalImage] as? UIImage)
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
            picker.dismiss(animated: true)
            picked(nil, nil)
        }
    }
}

/// A photo or video in full (boards S30 to S32): a tap hides or shows the controls, dragging down closes.
struct MediaViewer: View {
    let attachments: [FlimCoreBindings.Attachment]
    @State var index: Int
    let close: () -> Void
    @State private var controlsHidden = false
    @State private var drag = 0.0
    @Environment(\.mediaCore) private var core

    var body: some View {
        ZStack(alignment: .top) {
            Color.black.opacity(1 - min(drag / 400, 0.6)).ignoresSafeArea()
            TabView(selection: $index) {
                ForEach(Array(attachments.enumerated()), id: \.element.id) { offset, attachment in
                    ViewerPage(attachment: attachment, current: offset == index, controlsHidden: $controlsHidden).tag(offset)
                }
            }
            .tabViewStyle(.page(indexDisplayMode: .never))
            .offset(y: drag)
            .gesture(DragGesture().onChanged { drag = max($0.translation.height, 0) }.onEnded { value in
                if value.translation.height > 120 { close() } else { withAnimation { drag = 0 } }
            })
            if !controlsHidden {
                HStack { GlassCircleButton(systemImage: "xmark", label: "common.close", surface: .media, action: close); Spacer() }.padding(20)
            }
        }
        .statusBarHidden(controlsHidden)
    }
}

private struct ViewerPage: View {
    let attachment: FlimCoreBindings.Attachment
    let current: Bool
    @Binding var controlsHidden: Bool
    @Environment(\.mediaCore) private var core
    @State private var image: UIImage?
    @State private var player: AVPlayer?
    @State private var path: String?

    var body: some View {
        Group {
            if attachment.contentType.hasPrefix("video/") {
                if let player { VideoPlayer(player: player) } else { ProgressView() }
            } else if let image {
                Image(uiImage: image).resizable().scaledToFit()
            } else {
                ProgressView()
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { controlsHidden.toggle() }
        .task(id: current) {
            guard let core else { return }
            // Only the page on the screen plays: the ones next to it wait.
            if !current { player?.pause(); return }
            if attachment.contentType.hasPrefix("video/") {
                if let player { player.play(); return }
                if let opened = try? await background({ try core.attachmentOpen(attachmentId: attachment.id) }) {
                    path = opened
                    player = AVPlayer(url: URL(fileURLWithPath: opened))
                    player?.play()
                }
            } else {
                image = await PictureCache.shared.picture(id: attachment.id, core: core)
            }
        }
        .onDisappear {
            player?.pause()
            player = nil
            if let path, let core {
                self.path = nil
                Task { _ = try? await background { try core.attachmentClose(path: path) } }
            }
        }
    }
}
