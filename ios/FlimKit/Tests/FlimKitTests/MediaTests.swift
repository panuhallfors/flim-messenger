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
    /// A voice message is refused while this is set.
    let refuseVoice = Mutex(false)

    func writeMedia(chatId: String, files: [OutgoingFile], caption: String, replyTo: Int64?, viewOnce: Bool) throws -> StoredMessage {
        if refuseVoice.withLock({ $0 }) && files.contains(where: \.voiceMessage) { throw FlimCoreBindings.Error.Declined(message: "x") }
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

    @Test func aSharedLinkIsNamedByItsPreviewOrItsAddress() {
        var withPreview = message(id: 1, body: "see https://example.org/a")
        withPreview.preview = Preview(url: "https://example.org/a", title: " Example ", description: "")
        #expect(SharedMediaModel.link(of: withPreview)?.title == "Example")
        let plain = message(id: 2, body: "look at https://example.org/b now")
        #expect(SharedMediaModel.link(of: plain)?.url == "https://example.org/b" && SharedMediaModel.link(of: plain)?.title == "https://example.org/b")
        #expect(SharedMediaModel.link(of: message(id: 3, body: "no link")) == nil)
    }

    @MainActor @Test func standardQualitySendsTheLoweredCopyAndHighSendsThePictureAsItIs() async {
        let lower: @Sendable (OutgoingFile) throws -> OutgoingFile = { file in
            OutgoingFile(path: "/tmp/low-" + (file.path as NSString).lastPathComponent, contentType: file.contentType, fileName: nil, voiceMessage: false, width: 10, height: 10)
        }
        let standard = FakeMedia()
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo("a.jpg")], source: standard, lowering: lower)
        await model.send()
        #expect(standard.sentFiles.withLock { $0 }.first?.first?.path == "/tmp/low-a.jpg")

        let high = FakeMedia()
        let sharp = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo("a.jpg")], source: high, lowering: lower)
        sharp.quality = .high
        await sharp.send()
        #expect(high.sentFiles.withLock { $0 }.first?.first?.path == "/tmp/a.jpg")
    }

    @MainActor @Test func aDrawingStandsInForThePictureAndCanBeTakenOff() {
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo("a.jpg"), photo("b.jpg")], source: FakeMedia())
        model.select(1)
        #expect(model.replaceSelected(with: photo("drawn.jpg")) == nil)
        #expect(model.items[1].file.path == "/tmp/drawn.jpg" && model.items[0].file.path == "/tmp/a.jpg")
        // Drawing again keeps the first picture, not the earlier drawing.
        #expect(model.replaceSelected(with: photo("drawn2.jpg"))?.path == "/tmp/drawn.jpg")
        #expect(model.items[1].original?.path == "/tmp/b.jpg")
        #expect(Set(model.files.map(\.path)) == ["/tmp/a.jpg", "/tmp/b.jpg", "/tmp/drawn2.jpg"])
        #expect(model.undoDrawing()?.path == "/tmp/drawn2.jpg")
        #expect(model.items[1].file.path == "/tmp/b.jpg" && model.items[1].original == nil)
        #expect(model.undoDrawing() == nil)
    }

    @MainActor @Test func aVideoOrAGifCannotBeDrawnOn() {
        let video = OutgoingFile(path: "/tmp/v.mp4", contentType: "video/mp4", fileName: nil, voiceMessage: false, width: nil, height: nil)
        let gif = OutgoingFile(path: "/tmp/g.gif", contentType: "image/gif", fileName: nil, voiceMessage: false, width: nil, height: nil)
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [video, gif], source: FakeMedia())
        for index in 0..<2 {
            model.select(index)
            model.replaceSelected(with: photo("x.jpg"))
            #expect(model.items[index].original == nil && !(model.current?.canDraw ?? true))
        }
    }

    @MainActor @Test func aVoiceCaptionIsRecordedAndSentRightAfterThePictures() async {
        let source = FakeMedia()
        let recorder = FakeRecorder()
        recorder.granted.withLock { $0 = true }
        let model = MediaSendModel(chatID: "c:a", replyTo: 4, files: [photo()], source: source, recorder: recorder)
        await model.toggleVoiceCaption()
        #expect(model.recordingCaption && !model.canSend)
        await model.toggleVoiceCaption()
        #expect(!model.recordingCaption && model.voiceCaption != nil && model.canSend)
        await model.send()
        let written = source.sentFiles.withLock { $0 }
        #expect(model.sent && written.count == 2)
        #expect(!written[0][0].voiceMessage && written[1].count == 1 && written[1][0].voiceMessage)
        #expect(model.voiceCaption == nil)
    }

    @MainActor @Test func aRecordingThatCapturedNothingIsNoCaptionAndARefusedMicrophoneIsSaid() async {
        let recorder = FakeRecorder()
        recorder.duration.withLock { $0 = 0.1 }
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo()], source: FakeMedia(), recorder: recorder)
        await model.toggleVoiceCaption()
        await model.toggleVoiceCaption()
        #expect(model.voiceCaption == nil)

        let refusing = FakeRecorder()
        refusing.askAnswer.withLock { $0 = false }
        let other = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo()], source: FakeMedia(), recorder: refusing)
        await other.toggleVoiceCaption()
        #expect(other.microphoneDenied && !other.recordingCaption && refusing.started.withLock { $0 } == 0)
    }

    @MainActor @Test func aPressWhenThereIsACaptionTakesItAwayAndLeavingDropsWhatIsBeingRecorded() async {
        let recorder = FakeRecorder()
        recorder.granted.withLock { $0 = true }
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo()], source: FakeMedia(), recorder: recorder)
        await model.toggleVoiceCaption()
        await model.toggleVoiceCaption()
        #expect(model.voiceCaption != nil)
        await model.toggleVoiceCaption()
        #expect(model.voiceCaption == nil && !model.recordingCaption)
        await model.toggleVoiceCaption()
        model.discardVoiceCaption()
        #expect(!model.recordingCaption && recorder.discarded.withLock { $0 } == 1)
    }

    @MainActor @Test func whenTheVoiceCaptionFailsTryingAgainDoesNotSendThePicturesTwice() async {
        let source = FakeMedia()
        let recorder = FakeRecorder()
        recorder.granted.withLock { $0 = true }
        let model = MediaSendModel(chatID: "c:a", replyTo: nil, files: [photo()], source: source, recorder: recorder)
        await model.toggleVoiceCaption()
        await model.toggleVoiceCaption()
        source.refuseVoice.withLock { $0 = true }
        await model.send()
        #expect(!model.sent && model.failure != nil && model.voiceCaption != nil)
        source.refuseVoice.withLock { $0 = false }
        await model.send()
        let written = source.sentFiles.withLock { $0 }
        #expect(model.sent && written.count == 2 && written.filter { $0.contains { !$0.voiceMessage } }.count == 1)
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
