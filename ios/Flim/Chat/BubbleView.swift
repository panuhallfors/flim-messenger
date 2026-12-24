// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import FlimKit
import SwiftUI

/// A message bubble (decision 006): yours on the right with a rainbow outline,
/// others' on the left with the surface fill and a hairline border.
struct BubbleView: View {
    let item: MessageItem
    let jumpToQuote: (Quote) -> Void
    let retry: () -> Void
    @Environment(\.palette) private var palette
    @Environment(\.colorScheme) private var colorScheme

    private var shape: UnevenRoundedRectangle {
        let big = Metrics.bubbleRadius
        let small = Metrics.bubbleTailRadius
        return UnevenRoundedRectangle(
            topLeadingRadius: big, bottomLeadingRadius: item.outgoing ? big : small, bottomTrailingRadius: item.outgoing ? small : big,
            topTrailingRadius: big)
    }

    var body: some View {
        VStack(alignment: item.outgoing ? .trailing : .leading, spacing: 4) {
            if item.showsSender, let name = item.senderName {
                Text(Words.name(name)).font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(Color(palette.senderName(index: item.senderColorIndex))).padding(.leading, 6)
            }
            VStack(alignment: .leading, spacing: 6) {
                if let quote = item.quote { QuoteView(quote: quote) { jumpToQuote(quote) } }
                MessageMedia(item: item)
                if item.message.kind == .unsupported {
                    // A quiet icon and one plain line that points to Signal (decision 013).
                    Label("chat.unsupported", systemImage: "questionmark.square.dashed").font(.system(size: Typography.bubbleText.size))
                        .foregroundStyle(Color(palette.textSecondary))
                } else if item.isDeleted {
                    Text("chat.deletedMessage").italic().foregroundStyle(Color(palette.textSecondary))
                } else if item.message.kind == .poll {
                    PollBubble(messageID: item.message.id, outgoing: item.outgoing)
                } else if item.message.kind == .contact {
                    ContactCardBubble(messageID: item.message.id)
                } else if !item.message.body.isEmpty && !item.message.attachments.contains(where: \.voiceMessage) {
                    Text(attributed).font(.system(size: Typography.bubbleText.size)).foregroundStyle(Color(palette.textPrimary))
                        .tint(Color(palette.link))
                }
                if let preview = item.message.preview { LinkPreviewCard(preview: preview) }
                if let link = GroupJoinModel.containsLink(item.message.body), !item.isDeleted { GroupLinkButton(link: link) }
                footer
            }
            .padding(.horizontal, 12).padding(.vertical, 8)
            .background(background)
            .clipShape(shape)
            .overlay { outline }
            if !item.reactions.isEmpty { reactions }
            if item.failed {
                Button(action: retry) {
                    Label("chat.notSent", systemImage: "exclamationmark.circle").font(.system(size: 13)).foregroundStyle(Color(palette.critical))
                    Text("chat.tryAgain").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color(palette.critical))
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: item.outgoing ? .trailing : .leading)
        .padding(.horizontal, Metrics.screenMargin)
        .accessibilityElement(children: .combine)
    }

    private var attributed: AttributedString {
        var text = AttributedString(item.message.body)
        for range in item.linkRanges {
            guard let attributedRange = Range(range, in: text) else { continue }
            let address = String(item.message.body[range])
            text[attributedRange].link = URL(string: address.lowercased().hasPrefix("www.") ? "https://\(address)" : address)
            text[attributedRange].underlineStyle = .single
        }
        return text
    }

    private var footer: some View {
        HStack(spacing: 4) {
            Spacer(minLength: 0)
            if item.isEdited {
                Text("chat.edited").font(.system(size: Typography.bubbleTime.size, weight: .semibold)).foregroundStyle(Color(palette.textTimestamp))
            }
            Text(item.time).font(.system(size: Typography.bubbleTime.size, weight: .semibold)).foregroundStyle(Color(palette.textTimestamp))
            if item.outgoing { StatusMark(state: item.state) }
        }
    }

    @ViewBuilder private var background: some View {
        if item.outgoing {
            LinearGradient(palette.ownBubble)
        } else {
            LinearGradient(palette.surface)
        }
    }

    @ViewBuilder private var outline: some View {
        if item.outgoing {
            shape.strokeBorder(LinearGradient(palette.ownOutline), lineWidth: palette.ownOutline.width)
        } else {
            shape.strokeBorder(Color(palette.bubbleBorder), lineWidth: 1)
        }
    }

    private var reactions: some View {
        HStack(spacing: 4) {
            ForEach(item.reactions, id: \.emoji) { reaction in
                Text(reaction.count > 1 ? "\(reaction.emoji) \(reaction.count)" : reaction.emoji)
                    .font(.system(size: 13)).padding(.horizontal, 7).padding(.vertical, 3)
                    .background(Color(palette.surface.top), in: Capsule())
                    .overlay { Capsule().strokeBorder(Color(reaction.mine ? palette.controlAccent : palette.bubbleBorder), lineWidth: 1) }
            }
        }
    }
}

/// The delivery state of your own message.
struct StatusMark: View {
    let state: MessageState
    @Environment(\.palette) private var palette

    var body: some View {
        switch state {
        case .sending: Image(systemName: "clock").font(.system(size: 10)).foregroundStyle(Color(palette.textTimestamp)).accessibilityLabel("chat.state.sending")
        case .sent: Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)).foregroundStyle(Color(palette.textTimestamp)).accessibilityLabel("chat.state.sent")
        case .delivered:
            HStack(spacing: -4) { Image(systemName: "checkmark"); Image(systemName: "checkmark") }.font(.system(size: 10, weight: .bold))
                .foregroundStyle(Color(palette.textTimestamp)).accessibilityLabel("chat.state.delivered")
        case .read:
            HStack(spacing: -4) { Image(systemName: "checkmark"); Image(systemName: "checkmark") }.font(.system(size: 10, weight: .bold))
                .foregroundStyle(Color(palette.textPrimary)).accessibilityLabel("chat.state.read")
        case .failed: Image(systemName: "exclamationmark.circle").font(.system(size: 11)).foregroundStyle(Color(palette.critical)).accessibilityLabel("chat.notSent")
        }
    }
}

struct QuoteView: View {
    let quote: Quote
    let tap: () -> Void
    @Environment(\.palette) private var palette

    var body: some View {
        Button(action: tap) {
            HStack(spacing: 8) {
                Capsule().fill(Color(palette.accent)).frame(width: 3)
                Text(quote.body).font(.system(size: 14)).lineLimit(2).foregroundStyle(Color(palette.textBrief))
                Spacer(minLength: 0)
            }
            .padding(8).background(Color(palette.avatarBackground).opacity(0.6), in: RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
    }
}

struct LinkPreviewCard: View {
    let preview: FlimCoreBindings.Preview
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(preview.title).font(.system(size: 14.5, weight: .semibold)).lineLimit(2)
            if !preview.description.isEmpty { Text(preview.description).font(.system(size: 13)).foregroundStyle(Color(palette.textSecondary)).lineLimit(2) }
            Text(URL(string: preview.url)?.host() ?? preview.url).font(.system(size: 12)).foregroundStyle(Color(palette.link))
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(10)
        .background(Color(palette.avatarBackground).opacity(0.6), in: RoundedRectangle(cornerRadius: 12))
    }
}
