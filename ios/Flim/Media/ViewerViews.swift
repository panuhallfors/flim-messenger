// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVKit
import FlimCoreBindings
import FlimKit
import Photos
import SwiftUI
import UniformTypeIdentifiers

/// A photo or video in full (boards S30 to S32): who sent it and when, a tap
/// hides or shows the controls, dragging down closes, and the bar under it
/// shares, forwards, saves and replies.
struct MediaViewer: View {
    @Bindable var model: ViewerModel
    let environment: AppEnvironment
    /// Called with the message to reply to, after the viewer has closed.
    let reply: (StoredMessage) -> Void
    let close: () -> Void
    @State private var controlsHidden = false
    @State private var drag = 0.0
    @State private var forwarding: ForwardModel?
    @State private var sharing: SharedFile?
    /// The copy that was handed out, removed when the sheet has closed however it closed.
    @State private var handedOut: SharedFile?
    @State private var noteToken = UUID()
    @State private var note: LocalizedStringKey?
    @Environment(\.palette) private var palette

    var body: some View {
        ZStack {
            Color.black.opacity(1 - min(drag / 400, 0.6)).ignoresSafeArea()
            TabView(selection: $model.index) {
                ForEach(Array(model.items.enumerated()), id: \.element.id) { offset, item in
                    ViewerPage(attachment: item.attachment, current: offset == model.index, controlsHidden: $controlsHidden).tag(offset)
                }
            }
            .tabViewStyle(.page(indexDisplayMode: .never))
            .offset(y: drag)
            .gesture(DragGesture().onChanged { drag = max($0.translation.height, 0) }.onEnded { value in
                if value.translation.height > 120 { close() } else { withAnimation { drag = 0 } }
            })
            if !controlsHidden {
                VStack(spacing: 0) {
                    header
                    Spacer()
                    footer
                }
                .opacity(1 - min(drag / 200, 1))
                .transition(.opacity)
            }
        }
        .environment(\.mediaCore, environment.core)
        .statusBarHidden(controlsHidden)
        .sheet(item: $forwarding) { forward in ForwardSheet(model: forward) { close() } }
        .sheet(item: $sharing, onDismiss: {
            if let file = handedOut {
                handedOut = nil
                let core = environment.core
                Task { await file.close(core) }
            }
        }) { file in ShareSheet(url: file.url) { sharing = nil } }
    }

    private var header: some View {
        HStack {
            GlassCircleButton(systemImage: "xmark", label: "common.close", surface: .media, action: close)
            Spacer()
            if let item = model.current {
                VStack(spacing: 1) {
                    Text(sender(item)).font(.system(size: 17, weight: .semibold)).foregroundStyle(.white)
                    HStack(spacing: 4) {
                        Text(verbatim: ViewerText.when(item.message.sentAt))
                        Text(verbatim: "·")
                        Text("viewer.position \(model.position.number) \(model.position.of)")
                    }
                    .font(.flim(Typography.footnote)).foregroundStyle(.white.opacity(0.7))
                }
            }
            Spacer()
            Color.clear.frame(width: Metrics.Composer.buttonSize, height: 1)
        }
        .padding(.horizontal, 20).padding(.top, 8)
    }

    private var footer: some View {
        VStack(spacing: 14) {
            if let note { Text(note).font(.flim(Typography.footnote)).foregroundStyle(.white).padding(.horizontal, 14).padding(.vertical, 6).background(.black.opacity(0.6), in: Capsule()) }
            if let caption = model.current?.caption, !caption.isEmpty {
                Text(caption).font(.system(size: 17)).foregroundStyle(.white).multilineTextAlignment(.center).lineLimit(3).padding(.horizontal, 24)
            }
            if model.items.count > 1 { strip }
            HStack {
                action("square.and.arrow.up", "viewer.share", enabled: true) { Task { await share() } }
                Spacer()
                action("arrowshape.turn.up.right", "viewer.forward", enabled: model.canForward) { forward() }
                Spacer()
                action("arrow.down.to.line", "viewer.save", enabled: true) { Task { await save() } }
                Spacer()
                action("arrowshape.turn.up.left", "viewer.reply", enabled: model.canReply) {
                    if let message = model.current?.message { close(); reply(message) }
                }
            }
            .padding(.horizontal, 30)
        }
        .padding(.bottom, 12)
    }

    private var strip: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(Array(model.items.enumerated()), id: \.element.id) { offset, item in
                        ViewerThumbnail(attachment: item.attachment, size: 44, selected: offset == model.index)
                            .onTapGesture { withAnimation { model.index = offset } }
                            .id(offset)
                    }
                }
                .padding(.horizontal, 20)
            }
            .onChange(of: model.index) { _, index in withAnimation { proxy.scrollTo(index, anchor: .center) } }
            .onAppear { proxy.scrollTo(model.index, anchor: .center) }
        }
        .frame(height: 48)
    }

    private func action(_ image: String, _ label: LocalizedStringKey, enabled: Bool, _ run: @escaping () -> Void) -> some View {
        GlassCircleButton(systemImage: image, label: label, size: 44, surface: .media, action: run).disabled(!enabled).opacity(enabled ? 1 : 0.35)
    }

    private func sender(_ item: ViewerItem) -> String {
        item.senderName.map(Words.name) ?? String(localized: "info.you")
    }

    private func forward() {
        guard let id = model.current?.message.id else { return }
        forwarding = ForwardModel(messageIDs: [id], source: environment.core)
    }

    /// The picture or video, copied out of the core for as long as the sheet is open.
    private func share() async {
        let core = environment.core
        guard let item = model.current,
            let path = try? await background({ try core.attachmentOpen(attachmentId: item.attachment.id) })
        else { return flash("viewer.failed") }
        let file = SharedFile(url: URL(fileURLWithPath: path), path: path)
        handedOut = file
        sharing = file
    }

    private func save() async {
        guard let item = model.current else { return }
        switch await PhotoSaver.save(item.attachment, core: environment.core) {
        case .saved: flash("viewer.saved")
        case .refused: flash("viewer.photosRefused")
        case .failed: flash("viewer.failed")
        }
    }

    private func flash(_ text: LocalizedStringKey) {
        note = text
        let token = UUID()
        noteToken = token
        Task {
            try? await Task.sleep(for: .seconds(2))
            if noteToken == token { note = nil }
        }
    }
}

/// A small picture of one item: for the strip in the viewer and the grid of everything shared (S33).
struct ViewerThumbnail: View {
    let attachment: FlimCoreBindings.Attachment
    let size: CGFloat?
    var selected = false
    @Environment(\.mediaCore) private var core
    @Environment(\.palette) private var palette
    @State private var image: UIImage?

    var body: some View {
        ZStack {
            Color(palette.avatarBackground)
            if let image { Image(uiImage: image).resizable().scaledToFill() }
            if attachment.contentType.hasPrefix("video/") {
                Image(systemName: "play.fill").font(.system(size: (size ?? 60) * 0.3)).foregroundStyle(.white)
                    .padding((size ?? 60) * 0.18).background(.black.opacity(0.45), in: Circle())
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: size == nil ? 0 : 10))
        .overlay { if selected { RoundedRectangle(cornerRadius: 10).stroke(.white, lineWidth: 2) } }
        .contentShape(Rectangle())
        .task(id: attachment.id) {
            guard attachment.contentType.hasPrefix("image/"), let core else { return }
            image = await PictureCache.shared.picture(id: attachment.id, core: core)
        }
    }
}

enum ViewerText {
    /// "Today at 9:38": the day in words when it is near.
    static func when(_ sentAt: UInt64) -> String {
        let formatter = DateFormatter()
        formatter.doesRelativeDateFormatting = true
        formatter.dateStyle = .medium
        formatter.timeStyle = .short
        return formatter.string(from: Date(timeIntervalSince1970: Double(sentAt) / 1000))
    }
}

/// A decrypted copy handed to the share sheet, removed when it closes.
struct SharedFile: Identifiable {
    let id = UUID()
    let url: URL
    let path: String

    func close(_ core: any MediaReading) async {
        _ = try? await background { try core.attachmentClose(path: path) }
    }
}

struct ShareSheet: UIViewControllerRepresentable {
    let url: URL
    let finished: () -> Void

    func makeUIViewController(context: Context) -> UIActivityViewController {
        let controller = UIActivityViewController(activityItems: [url], applicationActivities: nil)
        controller.completionWithItemsHandler = { _, _, _, _ in finished() }
        return controller
    }

    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// Saving to the photo library, which asks only to add and only when the user taps Save.
enum PhotoSaver {
    enum Result { case saved, refused, failed }

    static func save(_ attachment: FlimCoreBindings.Attachment, core: any MediaReading) async -> Result {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else { return .refused }
        guard let path = try? await background({ try core.attachmentOpen(attachmentId: attachment.id) }) else { return .failed }
        defer { Task { _ = try? await background { try core.attachmentClose(path: path) } } }
        let video = attachment.contentType.hasPrefix("video/")
        let type = UTType(mimeType: attachment.contentType)?.identifier
        do {
            try await PHPhotoLibrary.shared().performChanges {
                let options = PHAssetResourceCreationOptions()
                options.uniformTypeIdentifier = type
                PHAssetCreationRequest.forAsset().addResource(with: video ? .video : .photo, fileURL: URL(fileURLWithPath: path), options: options)
            }
            return .saved
        } catch {
            return .failed
        }
    }
}
