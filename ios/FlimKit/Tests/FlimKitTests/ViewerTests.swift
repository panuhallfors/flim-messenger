// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Testing

@testable import FlimKit

@Suite("016 viewer") struct ViewerTests {
    private func set() -> [ViewerItem] {
        let first = message(id: 1, body: "Pics", attachments: [attachment("image/jpeg", id: 10), attachment("video/mp4", id: 11)])
        let second = message(id: 2, outgoing: true, attachments: [attachment("image/png", id: 20)])
        return ViewerModel.items(from: [(first, .text("Anni")), (second, nil)])
    }

    @Test func theSetHoldsPicturesAndVideosOnThePhoneAndNothingElse() {
        let messages: [(message: StoredMessage, sender: DisplayName?)] = [
            (message(id: 1, attachments: [attachment("image/jpeg", id: 10), attachment("application/pdf", id: 11), attachment("audio/aac", voice: true, id: 12), attachment("image/jpeg", id: 13, state: .waiting)]), .text("A")),
            (message(id: 2, attachments: [attachment("image/jpeg", id: 20)], viewOnce: true), .text("A")),
            (message(id: 3, attachments: [attachment("image/jpeg", id: 30)], deleted: true), .text("A")),
            (message(id: 4, attachments: [attachment("video/mp4", id: 40)]), nil),
        ]
        #expect(ViewerModel.items(from: messages).map(\.id) == [10, 40])
    }

    @MainActor @Test func theViewerOpensAtTheOneTappedAndCountsFromOne() {
        let model = ViewerModel(items: set(), around: 11, replyAllowed: true)
        #expect(model?.index == 1 && model?.position.number == 2 && model?.position.of == 3)
        #expect(model?.isVideo == true && model?.current?.caption == "Pics")
        #expect(ViewerModel(items: set(), around: 99, replyAllowed: true) == nil)
    }

    @MainActor @Test func whatCanBeDoneDependsOnTheMessageAndWhereTheViewerWasOpened() {
        let model = ViewerModel(items: set(), around: 10, replyAllowed: true)!
        #expect(model.canForward && model.canReply)
        model.index = 2
        #expect(model.current?.senderName == nil)
        let elsewhere = ViewerModel(items: set(), around: 10, replyAllowed: false)!
        #expect(elsewhere.canForward && !elsewhere.canReply)
    }

    @MainActor @Test func aMessageThatFailedOrIsStillGoingCannotBeRepliedToOrForwarded() {
        var failed = message(id: 1, outgoing: true, attachments: [attachment("image/jpeg", id: 10)])
        failed.state = .failed
        var going = message(id: 2, outgoing: true, attachments: [attachment("image/jpeg", id: 20)])
        going.state = .sending
        let items = ViewerModel.items(from: [(failed, nil), (going, nil)])
        let model = ViewerModel(items: items, around: 10, replyAllowed: true)!
        #expect(!model.canReply && !model.canForward)
        model.index = 1
        #expect(!model.canReply && !model.canForward)
    }
}
