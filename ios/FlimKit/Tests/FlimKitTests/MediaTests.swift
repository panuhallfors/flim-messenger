// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Foundation
import Synchronization
import Testing

@testable import FlimKit

final class FakeMedia: MediaSource {
    let sentFiles = Mutex<[[OutgoingFile]]>([])
    let flags = Mutex<[Bool]>([])
    let sharedMessages = Mutex<[StoredMessage]>([])

    func writeMedia(chatId: String, files: [OutgoingFile], caption: String, replyTo: Int64?, viewOnce: Bool) throws -> StoredMessage {
        sentFiles.withLock { $0.append(files) }
        flags.withLock { $0.append(viewOnce) }
        return message(chat: chatId, body: caption)
    }
    func sendWaiting() throws {}
    func fetchAttachment(attachmentId: Int64) throws {}
    func shared(chatId: String, kind: SharedKind, limit: UInt32) throws -> [StoredMessage] { sharedMessages.withLock { $0 } }
}

func photo(_ name: String = "a.jpg") -> OutgoingFile {
    OutgoingFile(path: "/tmp/\(name)", contentType: "image/jpeg", fileName: name, voiceMessage: false, width: 100, height: 100)
}

@Suite("016 media and files") struct MediaTests {
    @Test func aSinglePhotoKeepsItsShapeButNotAllTheHeight() {
        let wide = MediaLayout.single(width: 4000, height: 2000, bubbleWidth: 240)
        #expect(wide.height == 120)
        let tall = MediaLayout.single(width: 1000, height: 4000, bubbleWidth: 240)
        #expect(tall.height == 300)
        #expect(MediaLayout.single(width: nil, height: nil, bubbleWidth: 240).height == 180)
    }

    @Test func severalPhotosFormAGridOfAtMostFour() {
        #expect(MediaLayout.grid(count: 1).rows == [1])
        #expect(MediaLayout.grid(count: 3).rows == [1, 2])
        #expect(MediaLayout.grid(count: 4).rows == [2, 2])
        let many = MediaLayout.grid(count: 9)
        #expect(many.rows == [2, 2] && many.more == 5)
    }

    @Test func lengthsAndSizesAreWritten() {
        #expect(MediaLayout.duration(seconds: 65) == "1:05")
        #expect(MediaLayout.duration(seconds: 3725) == "1:02:05")
        #expect(MediaLayout.size(bytes: 1_200_000, locale: Locale(identifier: "en_GB")).contains("1.2"))
        #expect(MediaLayout.FileKind(contentType: "application/pdf", fileName: nil) == .pdf)
        #expect(MediaLayout.FileKind(contentType: "application/octet-stream", fileName: "notes.docx") == .document)
    }

    @Test func standardQualityShrinksALargePictureAndNeverEnlarges() {
        let large = SendQuality.standard.target(width: 4000, height: 3000)
        #expect(large.width == 1600 && large.height == 1200)
        let small = SendQuality.standard.target(width: 800, height: 600)
        #expect(small.width == 800 && small.height == 600)
        #expect(SendQuality.high.target(width: 4000, height: 3000).width == 4000)
    }

    @Test func theAppRedrawsWhatTheCoreCannotCleanAndExportsVideos() {
        #expect(MediaPreparation.of(contentType: "image/jpeg") == .sendAsIs)
        #expect(MediaPreparation.of(contentType: "image/heic") == .convertToJPEG)
        #expect(MediaPreparation.of(contentType: "video/quicktime") == .exportVideo)
        #expect(MediaPreparation.of(contentType: "application/pdf") == .file)
    }

    @Test func photosAndFilesComeByThemselvesOnWifiButOnlyAcceptedChatsAndSmallPhotosOnMobile() {
        #expect(AutoDownload.shouldFetch(contentType: "application/pdf", size: 50_000_000, onWifi: true, accepted: true))
        #expect(!AutoDownload.shouldFetch(contentType: "image/jpeg", size: 100, onWifi: true, accepted: false))
        #expect(AutoDownload.shouldFetch(contentType: "image/jpeg", size: 1_000_000, onWifi: false, accepted: true))
        #expect(!AutoDownload.shouldFetch(contentType: "image/jpeg", size: 9_000_000, onWifi: false, accepted: true))
        #expect(!AutoDownload.shouldFetch(contentType: "video/mp4", size: 100, onWifi: false, accepted: true))
    }

    @MainActor @Test func viewOnceIsOnlyForASinglePhotoOrVideo() {
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo()], source: FakeMedia())
        #expect(model.viewOnceAllowed)
        model.setViewOnce(true)
        #expect(model.viewOnce)
        model.add(photo("b.jpg"))
        #expect(!model.viewOnceAllowed && !model.viewOnce)
        model.setViewOnce(true)
        #expect(!model.viewOnce)
    }

    @MainActor @Test func sendingWritesAllFilesWithTheCaptionAndTheViewOnceMark() async {
        let source = FakeMedia()
        let model = MediaSendModel(chatID: "c:a", replyTo: 4, files: [photo()], source: source)
        model.caption = "  look  "
        model.setViewOnce(true)
        await model.send()
        #expect(model.sent)
        #expect(source.sentFiles.withLock { $0 }.first?.count == 1)
        #expect(source.flags.withLock { $0 } == [true])
    }

    @MainActor @Test func atMostThirtyTwoPicturesGoInOneMessage() {
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: (0..<40).map { photo("\($0).jpg") }, source: FakeMedia())
        #expect(model.items.count == MediaSendModel.maximumItems)
        model.add(photo())
        #expect(model.items.count == MediaSendModel.maximumItems)
    }

    @MainActor @Test func sharedMediaIsGroupedByMonthNewestFirst() {
        let calendar = utc
        func at(_ iso: String) -> UInt64 { UInt64(ISO8601DateFormatter().date(from: iso)!.timeIntervalSince1970 * 1000) }
        let messages = [
            message(id: 1, at: at("2026-10-03T10:00:00Z")), message(id: 2, at: at("2026-12-01T10:00:00Z")),
            message(id: 3, at: at("2026-12-20T10:00:00Z")),
        ]
        let sections = SharedMediaModel.group(messages, calendar: calendar, locale: Locale(identifier: "en_GB"))
        #expect(sections.map(\.id) == ["2026-12", "2026-10"])
        #expect(sections[0].messages.map(\.id) == [3, 2])
        #expect(sections[0].title == "December 2026")
    }
}
