// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import AVKit
import FlimCoreBindings
import FlimKit
import PencilKit
import PhotosUI
import SwiftUI

/// Before sending (board S26): the picture large, the others under it, a pencil
/// to draw, HD, view once, a caption, a voice caption, and who it goes to.
struct MediaPreview: View {
    @Bindable var model: MediaSendModel
    let recipient: DisplayName
    let isGroup: Bool
    let close: () -> Void
    @State private var drawing: DrawingTarget?
    @State private var added: [PhotosPickerItem] = []
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 10) {
            HStack(spacing: 10) {
                GlassCircleButton(systemImage: "xmark", label: "common.cancel", surface: .media) { leave() }
                Spacer()
                if model.current?.original != nil {
                    GlassCircleButton(systemImage: "arrow.uturn.backward", label: "media.drawUndo", surface: .media) {
                        if let drawn = model.undoDrawing() { MediaPreparer.clean([drawn]) }
                    }
                }
                if let item = model.current, item.canDraw {
                    GlassCircleButton(systemImage: "pencil", label: "media.draw", surface: .media) { drawing = DrawingTarget(file: item.original ?? item.file) }
                }
                Button { model.quality = model.quality == .high ? .standard : .high } label: {
                    Text("media.hd").font(.system(size: 16, weight: .bold)).foregroundStyle(model.quality == .high ? Color(palette.controlAccent) : .white)
                        .frame(width: Metrics.Composer.buttonSize, height: Metrics.Composer.buttonSize).glass(in: Circle(), on: .media)
                }
                .accessibilityLabel("media.high").accessibilityAddTraits(model.quality == .high ? .isSelected : [])
            }
            .padding(.horizontal, Metrics.screenMargin).padding(.top, 8)
            if model.failure != nil { Text("media.failed").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.critical)) }
            if let item = model.current { PreviewPicture(file: item.file).id(item.id).frame(maxWidth: .infinity, maxHeight: .infinity) } else { Spacer() }
            strip
            if model.voiceCaption != nil || model.recordingCaption || model.microphoneDenied { voiceLine }
            HStack(spacing: 8) {
                if model.viewOnceAllowed {
                    Button { model.setViewOnce(!model.viewOnce) } label: {
                        Text(verbatim: "1×").font(.system(size: 16, weight: .bold)).foregroundStyle(model.viewOnce ? Color(palette.controlAccent) : .white)
                            .frame(width: 42, height: 42).glass(in: Circle(), on: .media)
                    }
                    .accessibilityLabel("media.viewOnce").accessibilityAddTraits(model.viewOnce ? .isSelected : [])
                }
                TextField("media.caption", text: $model.caption, axis: .vertical).padding(.horizontal, 16).frame(minHeight: 42)
                    .background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: 21))
                GlassCircleButton(systemImage: "paperplane", label: "chat.send", size: 42, surface: .media) { Task { await send() } }
                    .disabled(!model.canSend).opacity(model.canSend ? 1 : 0.4)
                Button { Task { await model.toggleVoiceCaption() } } label: {
                    Image(systemName: model.recordingCaption ? "stop.fill" : "mic").font(.system(size: 20))
                        .foregroundStyle(model.recordingCaption ? .white : .black).frame(width: 52, height: 52)
                        .background(model.recordingCaption ? Color(palette.critical) : .white, in: Circle())
                }
                .accessibilityLabel(model.recordingCaption ? "media.voiceStop" : "media.voice")
            }
            .padding(.horizontal, 12)
            HStack {
                Label(Words.name(recipient), systemImage: isGroup ? "person.2" : "person").font(.system(size: 15, weight: .medium)).foregroundStyle(.white)
                    .padding(.horizontal, 14).frame(height: 38).glass(in: Capsule(), on: .media)
                Spacer()
            }
            .padding(.horizontal, 12).padding(.bottom, 8)
        }
        .background(Color.black.ignoresSafeArea())
        .environment(\.colorScheme, .dark)
        .fullScreenCover(item: $drawing) { target in
            DrawingScreen(file: target.file) { drawn in
                if let drawn, let earlier = model.replaceSelected(with: drawn) { MediaPreparer.clean([earlier]) }
                drawing = nil
            }
        }
        .onChange(of: added) { _, items in
            guard !items.isEmpty else { return }
            Task {
                for item in items { if let file = try? await MediaPreparer.prepare(item, quality: .high) { model.add(file) } }
                added = []
            }
        }
    }

    private var strip: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(Array(model.items.enumerated()), id: \.element.id) { offset, item in
                    PreviewThumbnail(file: item.file, selected: offset == model.selected)
                        .overlay(alignment: .topTrailing) {
                            if model.items.count > 1 {
                                Button { MediaPreparer.clean([item.file] + (item.original.map { [$0] } ?? [])); model.remove(item) } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.white, .black.opacity(0.6)) }
                                    .accessibilityLabel("media.remove").padding(2)
                            }
                        }
                        .onTapGesture { model.select(offset) }
                }
                if model.items.count < MediaSendModel.maximumItems {
                    let tile = Color(palette.surface.top)
                    PhotosPicker(selection: $added, maxSelectionCount: MediaSendModel.maximumItems - model.items.count, matching: .any(of: [.images, .videos])) {
                        Image(systemName: "plus").font(.system(size: 22)).foregroundStyle(.white).frame(width: 54, height: 54)
                            .background(tile, in: RoundedRectangle(cornerRadius: 10))
                    }
                    .accessibilityLabel("media.addMore")
                }
            }
            .padding(.horizontal, Metrics.screenMargin)
        }
        .frame(height: 58)
    }

    private var voiceLine: some View {
        HStack(spacing: 8) {
            if model.recordingCaption {
                Image(systemName: "circle.fill").foregroundStyle(Color(palette.critical)).font(.system(size: 10))
                Text("media.recording")
            } else if let clip = model.voiceCaption {
                Image(systemName: "waveform")
                Text(MediaLayout.duration(seconds: clip.duration))
                Button { model.removeVoiceCaption() } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.white, .black.opacity(0.6)) }
                    .accessibilityLabel("media.voiceRemove")
            } else {
                Text("media.microphoneDenied").foregroundStyle(Color(palette.critical))
            }
            Spacer()
        }
        .font(.flim(Typography.footnote)).foregroundStyle(.white).padding(.horizontal, Metrics.screenMargin)
    }

    private func leave() {
        model.discardVoiceCaption()
        MediaPreparer.clean(model.files)
        close()
    }

    private func send() async {
        await model.send()
        if model.sent {
            MediaPreparer.clean(model.files)
            close()
        }
    }
}

struct DrawingTarget: Identifiable {
    let id = UUID()
    let file: OutgoingFile
}

/// The picture shown large: a still, or a video that plays on a tap.
struct PreviewPicture: View {
    let file: OutgoingFile
    @State private var player: AVPlayer?

    var body: some View {
        Group {
            if file.contentType.hasPrefix("image/"), let image = UIImage(contentsOfFile: file.path) {
                Image(uiImage: image).resizable().scaledToFit()
            } else if file.contentType.hasPrefix("video/") {
                if let player { VideoPlayer(player: player) } else { Color.clear }
            } else {
                Image(systemName: "doc").font(.system(size: 60)).foregroundStyle(.white)
            }
        }
        .task { if file.contentType.hasPrefix("video/") { player = AVPlayer(url: URL(fileURLWithPath: file.path)) } }
        .onDisappear { player?.pause() }
    }
}

struct PreviewThumbnail: View {
    let file: OutgoingFile
    var selected = false

    var body: some View {
        Group {
            if file.contentType.hasPrefix("image/"), let image = UIImage(contentsOfFile: file.path) {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                Image(systemName: file.contentType.hasPrefix("video/") ? "video" : "doc").font(.title3).foregroundStyle(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity).background(.quaternary)
            }
        }
        .frame(width: 54, height: 54).clipShape(RoundedRectangle(cornerRadius: 10))
        .overlay { if selected { RoundedRectangle(cornerRadius: 10).stroke(.white, lineWidth: 2) } }
    }
}

/// Drawing on a picture with the pencil or a finger. Opening it again starts a
/// new drawing on the picture as it was.
struct DrawingScreen: View {
    let file: OutgoingFile
    /// The picture with the drawing, or nil if the user left without it.
    let finished: (OutgoingFile?) -> Void
    @State private var canvas = PKCanvasView()
    @State private var frame = CGRect.zero
    @State private var failed = false
    @Environment(\.palette) private var palette

    var body: some View {
        let picture = UIImage(contentsOfFile: file.path)
        VStack(spacing: 0) {
            HStack {
                Button("common.cancel") { finished(nil) }
                Spacer()
                GlassCircleButton(systemImage: "arrow.uturn.backward", label: "media.drawUndo", surface: .media) { canvas.undoManager?.undo() }
                Spacer()
                Button("common.done") { done(picture) }.fontWeight(.semibold)
            }
            .foregroundStyle(.white).padding(.horizontal, Metrics.screenMargin).padding(.vertical, 8)
            if failed { Text("media.failed").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.critical)) }
            GeometryReader { space in
                if let picture {
                    let fitted = Self.fit(picture.size, in: space.size)
                    ZStack {
                        Image(uiImage: picture).resizable().frame(width: fitted.width, height: fitted.height)
                        DrawingCanvas(canvas: canvas).frame(width: fitted.width, height: fitted.height)
                            .onAppear { frame = CGRect(origin: .zero, size: fitted) }
                            .onChange(of: fitted) { _, size in frame = CGRect(origin: .zero, size: size) }
                    }
                    .frame(width: space.size.width, height: space.size.height)
                }
            }
        }
        .background(Color.black.ignoresSafeArea())
        .environment(\.colorScheme, .dark)
    }

    private func done(_ picture: UIImage?) {
        guard let picture else { return finished(nil) }
        if canvas.drawing.bounds.isEmpty { return finished(nil) }
        guard let drawn = try? MediaPreparer.drawn(picture, drawing: canvas.drawing, canvas: frame) else {
            failed = true
            return
        }
        finished(drawn)
    }

    static func fit(_ size: CGSize, in space: CGSize) -> CGSize {
        guard size.width > 0, size.height > 0 else { return .zero }
        let scale = min(space.width / size.width, space.height / size.height)
        return CGSize(width: size.width * scale, height: size.height * scale)
    }
}

/// PencilKit's canvas with the system's tool picker, which brings the pens, colours and eraser.
struct DrawingCanvas: UIViewRepresentable {
    let canvas: PKCanvasView

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeUIView(context: Context) -> PKCanvasView {
        canvas.drawingPolicy = .anyInput
        canvas.backgroundColor = .clear
        canvas.isOpaque = false
        // Ink keeps the colour that was chosen, whatever the screen around it looks like.
        canvas.overrideUserInterfaceStyle = .light
        let picker = PKToolPicker()
        picker.colorUserInterfaceStyle = .light
        picker.addObserver(canvas)
        picker.setVisible(true, forFirstResponder: canvas)
        context.coordinator.picker = picker
        DispatchQueue.main.async { canvas.becomeFirstResponder() }
        return canvas
    }

    func updateUIView(_ view: PKCanvasView, context: Context) {}

    final class Coordinator {
        var picker: PKToolPicker?
    }
}
