// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import FlimCoreBindings
import SwiftUI

/// The composer (decision 006): glass "+", the field, glass camera, primary mic.
/// With text in the field the camera hides and the mic becomes Send.
struct Composer: View {
    @Bindable var model: ConversationModel
    let send: () async -> Void
    var attach: () -> Void = {}
    var camera: () -> Void = {}
    let recording: RecordingModel
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 6) {
            if let reply = model.replyingTo { banner(text: reply.message.body, systemImage: "arrowshape.turn.up.left", cancel: model.cancelReply) }
            if model.editing != nil { banner(text: String(localized: "chat.editing"), systemImage: "pencil", cancel: model.cancelEditing) }
            if let preview = model.linkPreview {
                HStack { LinkPreviewCard(preview: preview); GlassCircleButton(systemImage: "xmark", label: "chat.removePreview", size: 28, action: model.removePreview) }
                    .padding(.horizontal, Metrics.screenMargin)
            }
            if recording.state != .idle && recording.state != .denied && recording.state != .askingPermission {
                RecordingBar(model: recording)
            } else {
            if recording.state == .denied { Text("recording.denied").font(.flim(Typography.footnote)).foregroundStyle(Color(palette.critical)).padding(.horizontal, Metrics.screenMargin) }
            HStack(alignment: .bottom, spacing: 8) {
                GlassCircleButton(systemImage: "plus", label: "chat.attach", size: Metrics.Composer.plusSize, action: attach)
                TextField("chat.message", text: $model.text, axis: .vertical)
                    .focused($focused)
                    .lineLimit(1...6)
                    .padding(.horizontal, 16).frame(minHeight: Metrics.Composer.fieldHeight)
                    .background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: Metrics.Composer.fieldRadius))
                    .overlay {
                        RoundedRectangle(cornerRadius: Metrics.Composer.fieldRadius)
                            .strokeBorder(Color(palette.controlAccent).opacity(focused ? 0.45 : 0), lineWidth: 1)
                    }
                    .tint(Color(palette.controlAccent))
                if model.text.isEmpty {
                    GlassCircleButton(systemImage: "camera", label: "chat.takePhoto", action: camera)
                    RecordButton(model: recording)
                } else {
                    PrimaryCircleButton(systemImage: "paperplane", label: "chat.send") { Task { await send() } }
                        .disabled(!model.canSend)
                }
            }
            .padding(.horizontal, 12)
            }
        }
        .padding(.vertical, 8)
    }

    private func banner(text: String, systemImage: String, cancel: @escaping () -> Void) -> some View {
        HStack(spacing: 8) {
            Image(systemName: systemImage).foregroundStyle(Color(palette.accent))
            Text(text).font(.system(size: 14)).lineLimit(1).foregroundStyle(Color(palette.textBrief))
            Spacer()
            GlassCircleButton(systemImage: "xmark", label: "common.cancel", size: 28, action: cancel)
        }
        .padding(.horizontal, Metrics.screenMargin)
    }
}

/// Holding a message dims the rest and shows the reactions and the menu (board S23).
struct MessageActions: View {
    let item: MessageItem
    @Bindable var model: ConversationModel
    let forward: (MessageItem) -> Void
    let close: () -> Void
    @State private var showingInfo = false
    @State private var earlier: [String]?
    @Environment(\.palette) private var palette

    static let common = ["👍", "❤️", "😂", "😮", "😢", "🙏"]

    var body: some View {
        ZStack {
            Color.black.opacity(0.35).ignoresSafeArea().onTapGesture(perform: close)
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 8) {
                    ForEach(Self.common, id: \.self) { emoji in
                        Button { Task { await model.react(emoji, on: item); close() } } label: {
                            Text(emoji).font(.system(size: 26)).padding(6)
                                .background(item.reactions.first { $0.mine }?.emoji == emoji ? Color(palette.avatarBackground) : .clear, in: Circle())
                        }
                    }
                }
                .padding(8).glass(in: Capsule())
                VStack(spacing: 0) {
                    if item.canReply { action("chat.reply", "arrowshape.turn.up.left") { model.reply(to: item); close() } }
                    if !item.message.body.isEmpty { action("common.copy", "doc.on.doc") { UIPasteboard.general.string = item.message.body; close() } }
                    if MessageRules.canEdit(item.message, now: Date()) { action("chat.edit", "pencil") { model.startEditing(item); close() } }
                    if item.voiceAttachment != nil { BriefMenuRows(messageID: item.message.id, close: close) }
                    if item.isEdited { action("chat.earlierVersions", "clock.arrow.circlepath") { Task { earlier = await model.earlierVersions(of: item) } } }
                    if MessageRules.canForward(item.message) { action("chat.forward", "arrowshape.turn.up.right") { forward(item); close() } }
                    action("chat.deleteForMe", "trash") { Task { await model.deleteForMe(item); close() } }
                    if MessageRules.canDeleteForEveryone(item.message, now: Date()) {
                        action("chat.deleteForEveryone", "trash", role: .destructive) { Task { await model.deleteForEveryone(item); close() } }
                    }
                }
                .background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: Metrics.cardRadius))
                if let earlier {
                    VStack(alignment: .leading, spacing: 4) { ForEach(earlier, id: \.self) { Text($0).font(.system(size: 14)) } }
                        .padding(12).background(Color(palette.surface.top), in: RoundedRectangle(cornerRadius: 12))
                }
            }
            .padding(.horizontal, Metrics.screenMargin).frame(maxWidth: 340)
        }
        .transition(.opacity)
    }

    private func action(_ title: LocalizedStringKey, _ image: String, role: ButtonRole? = nil, _ run: @escaping () -> Void) -> some View {
        Button(role: role, action: run) {
            HStack { Text(title); Spacer(); Image(systemName: image) }.padding(.horizontal, 16).frame(minHeight: 46)
        }
        .buttonStyle(.plain)
    }
}
