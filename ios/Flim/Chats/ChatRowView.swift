// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimKit
import SwiftUI

/// One row of the list (decision 010, board S10): picture, name, time, two lines of preview.
struct ChatRowView: View {
    let row: ChatRow
    @Environment(\.palette) private var palette

    private var avatar: AvatarView.Content {
        switch row.kind {
        case .group: .group
        case .person:
            if case .noteToSelf = row.name { .initials("") } else { .initials(row.name.initials) }
        }
    }

    var body: some View {
        HStack(alignment: .top, spacing: 13) {
            Group {
                if case .noteToSelf = row.name {
                    AvatarView(content: .initials("")).overlay { Image(systemName: "bookmark").foregroundStyle(Color(palette.avatarForeground)) }
                } else {
                    AvatarView(content: avatar)
                }
            }
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(Words.name(row.name)).font(.flim(Typography.rowName)).foregroundStyle(Color(palette.textPrimary)).lineLimit(1)
                    if row.pinned { Image(systemName: "pin").font(.system(size: 12)).foregroundStyle(Color(palette.textSecondary)) }
                    if row.isRequest {
                        Text("chats.request").font(.system(size: 11.5, weight: .semibold)).foregroundStyle(Color(palette.avatarForeground))
                            .padding(.horizontal, 7).padding(.vertical, 2).background(Color(palette.avatarBackground), in: RoundedRectangle(cornerRadius: 6))
                    }
                    Spacer(minLength: 0)
                    Text(Words.time(row.time))
                        .font(.flim(row.isUnread ? Typography.timestampUnread : Typography.timestamp))
                        .foregroundStyle(Color(row.isUnread ? palette.unreadStrong : palette.textTimestamp))
                }
                HStack(alignment: .top, spacing: 10) {
                    row.previewText(palette: palette)
                        .font(.flim(Typography.preview))
                        .foregroundStyle(Color(palette.textSecondary))
                        .lineLimit(Typography.previewLines)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if row.muted { Image(systemName: "bell.slash").font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary)).padding(.top, 3) }
                    mark
                }
            }
        }
        .padding(.horizontal, 15)
        .padding(.top, 14)
        .padding(.bottom, 13)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var mark: some View {
        switch row.unread {
        case .none: EmptyView()
        case .count(let count): UnreadMark(count: row.muted ? nil : count).opacity(row.muted ? 0.6 : 1).overlay { if row.muted { Text(count, format: .number).font(.system(size: 12, weight: .semibold)).foregroundStyle(Color(palette.canvas)) } }
        case .dot: UnreadMark(count: nil)
        }
    }
}
