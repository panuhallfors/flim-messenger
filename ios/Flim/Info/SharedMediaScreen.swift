// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import QuickLook
import SwiftUI

/// Everything shared in a chat (board S33): media, files and links, by month.
struct SharedMediaScreen: View {
    @State var model: SharedMediaModel
    let info: ChatInfoModel
    let environment: AppEnvironment
    @State private var kind = SharedKind.media
    @State private var viewing: ViewerModel?
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(spacing: 12) {
            Picker("info.media", selection: $kind) {
                Text("shared.media").tag(SharedKind.media)
                Text("shared.files").tag(SharedKind.files)
                Text("shared.links").tag(SharedKind.links)
            }
            .pickerStyle(.segmented).padding(.horizontal, Metrics.screenMargin)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 8, pinnedViews: []) {
                    ForEach(model.sections) { section in
                        Text(section.title).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color(palette.textSecondary))
                            .padding(.horizontal, Metrics.screenMargin + 4).padding(.top, 10)
                        content(section)
                    }
                    if model.loaded && model.sections.isEmpty {
                        Text(emptyText).foregroundStyle(Color(palette.textSecondary)).frame(maxWidth: .infinity).padding(.top, 60)
                    }
                }
            }
        }
        .background(Canvas())
        .navigationTitle(Words.name(info.name))
        .navigationBarTitleDisplayMode(.inline)
        .environment(\.mediaCore, environment.core)
        .task(id: kind) { await model.load(kind) }
        .fullScreenCover(item: $viewing) { set in MediaViewer(model: set, environment: environment, reply: { _ in }) { viewing = nil } }
    }

    private var emptyText: LocalizedStringKey {
        switch kind {
        case .media: "shared.emptyMedia"
        case .files: "shared.emptyFiles"
        case .links: "shared.emptyLinks"
        }
    }

    @ViewBuilder private func content(_ section: SharedMediaModel.Section) -> some View {
        switch kind {
        case .media:
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 3), count: 3), spacing: 3) {
                ForEach(section.messages, id: \.id) { message in
                    ForEach(message.attachments.filter { $0.contentType.hasPrefix("image/") || $0.contentType.hasPrefix("video/") }, id: \.id) { attachment in
                        ViewerThumbnail(attachment: attachment, size: nil).onTapGesture { open(attachment) }
                    }
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 16)).padding(.horizontal, Metrics.screenMargin)
        case .files:
            Card {
                ForEach(Array(section.messages.enumerated()), id: \.element.id) { index, message in
                    if index > 0 { RowDivider(inset: 14) }
                    ForEach(message.attachments.filter { !$0.contentType.hasPrefix("image/") && !$0.contentType.hasPrefix("video/") && !$0.voiceMessage }, id: \.id) { attachment in
                        FileRow(attachment: attachment).padding(14).frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
        case .links:
            Card {
                ForEach(Array(section.messages.enumerated()), id: \.element.id) { index, message in
                    if index > 0 { RowDivider(inset: 14) }
                    if let link = SharedMediaModel.link(of: message), let url = URL(string: link.url) {
                        Link(destination: url) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(link.title).font(.system(size: 16, weight: .medium)).lineLimit(2)
                                Text(url.host ?? link.url).font(.flim(Typography.footnote)).foregroundStyle(Color(palette.textSecondary)).lineLimit(1)
                            }
                            .padding(14).frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
    }

    private func open(_ attachment: FlimCoreBindings.Attachment) {
        let all = model.sections.flatMap(\.messages)
        let entries = all.map { (message: $0, sender: info.senderName(of: $0)) }
        viewing = ViewerModel(items: ViewerModel.items(from: entries), around: attachment.id, replyAllowed: false)
    }
}

/// The system's viewer for a file (decision 016).
struct FilePreview: UIViewControllerRepresentable {
    let url: URL
    let finished: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(url: url, finished: finished) }

    func makeUIViewController(context: Context) -> QLPreviewController {
        let controller = QLPreviewController()
        controller.dataSource = context.coordinator
        return controller
    }

    func updateUIViewController(_ controller: QLPreviewController, context: Context) {}

    static func dismantleUIViewController(_ controller: QLPreviewController, coordinator: Coordinator) { coordinator.finished() }

    final class Coordinator: NSObject, QLPreviewControllerDataSource {
        let url: URL
        let finished: () -> Void
        init(url: URL, finished: @escaping () -> Void) { self.url = url; self.finished = finished }
        func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }
        func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem { url as NSURL }
    }
}
