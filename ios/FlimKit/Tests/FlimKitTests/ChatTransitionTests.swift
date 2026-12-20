// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import Testing

@testable import FlimKit

@Suite("011 thumb-reach exit") struct ChatTransitionTests {
    let screen = Frame(x: 0, y: 0, width: 390, height: 844)
    let row = Frame(x: 20, y: 200, width: 350, height: 74)

    @Test func theChatGrowsFromItsRowToTheScreen() {
        let start = ChatTransition.frame(progress: 0, origin: .row(row), screen: screen)
        #expect(start.frame == row)
        #expect(start.rowContentOpacity == 1 && start.chatContentOpacity == 0)

        let end = ChatTransition.frame(progress: 1, origin: .row(row), screen: screen)
        #expect(end.frame == screen)
        #expect(end.cornerRadius == 0)
        #expect(end.rowContentOpacity == 0 && end.chatContentOpacity == 1)
    }

    @Test func rowContentIsGoneBeforeAThirdAndChatContentAppearsAfterHalf() {
        let third = ChatTransition.frame(progress: 1.0 / 3, origin: .row(row), screen: screen)
        #expect(third.rowContentOpacity == 0)
        let half = ChatTransition.frame(progress: 0.5, origin: .row(row), screen: screen)
        #expect(half.chatContentOpacity == 0)
        let threeQuarters = ChatTransition.frame(progress: 0.75, origin: .row(row), screen: screen)
        #expect(threeQuarters.chatContentOpacity == 0.5)
    }

    @Test func progressOutsideZeroToOneIsClamped() {
        #expect(ChatTransition.frame(progress: 1.4, origin: .row(row), screen: screen).frame == screen)
        #expect(ChatTransition.frame(progress: -1, origin: .row(row), screen: screen).frame == row)
    }

    @Test func aChatWithoutARowRisesFromTheStripAndFades() {
        let start = ChatTransition.frame(progress: 0, origin: .strip, screen: screen)
        #expect(start.frame.y == 844 && start.frame.height == 0 && start.opacity == 0)
        let end = ChatTransition.frame(progress: 1, origin: .strip, screen: screen)
        #expect(end.frame == screen && end.opacity == 1)
    }

    @Test func aRowScrolledAwayShrinksTowardsThatEdge() {
        let above = ChatTransition.frame(progress: 0, origin: .offscreen(above: true), screen: screen)
        #expect(above.frame.y == 0 && above.frame.height == 0)
        let below = ChatTransition.frame(progress: 0, origin: .offscreen(above: false), screen: screen)
        #expect(below.frame.y == 844)
    }

    @Test func aDragUpClosesPastHalfOrWithAFlick() {
        #expect(!ChatTransition.shouldClose(translation: 100, velocity: 0))
        #expect(ChatTransition.shouldClose(translation: 200, velocity: 0))
        #expect(ChatTransition.shouldClose(translation: 40, velocity: 900))
        #expect(!ChatTransition.shouldClose(translation: 300, velocity: -900))
    }

    @Test func draggingDownDoesNothing() {
        #expect(ChatTransition.closingProgress(translation: -80) == 0)
        #expect(!ChatTransition.shouldClose(translation: -80, velocity: -10))
    }

    @Test func reducedMotionOrARoughPhoneUsesACrossfade() {
        #expect(ChatTransition.usesCrossfade(reduceMotion: true, smooth: true))
        #expect(ChatTransition.usesCrossfade(reduceMotion: false, smooth: false))
        #expect(!ChatTransition.usesCrossfade(reduceMotion: false, smooth: true))
    }

    @Test func theStripNeverShowsTheNameAlone() {
        #expect(StripContent.make(otherChatsUnread: true, largestTextSize: false).showsName)
        #expect(!StripContent.make(otherChatsUnread: false, largestTextSize: true).showsName)
        #expect(StripContent.make(otherChatsUnread: true, largestTextSize: true).showsDot)
    }

    @Test func theStripStaysComfortableToTouch() {
        #expect(StripContent.height(keyboardUp: true, textScale: 1) >= 44)
        #expect(StripContent.height(keyboardUp: false, textScale: 1) == 78)
        #expect(StripContent.height(keyboardUp: true, textScale: 2) >= 88)
    }

    @Test func theHintShowsOnlyTheFirstTime() {
        var hint = StripHint()
        let first = hint.take()
        let second = hint.take()
        #expect(first)
        #expect(!second)
    }

    @Test func theEdgeSwipeStartsOnlyAtAnEdge() {
        #expect(EdgeSwipe.starts(atX: 5, screenWidth: 390))
        #expect(EdgeSwipe.starts(atX: 385, screenWidth: 390))
        #expect(!EdgeSwipe.starts(atX: 195, screenWidth: 390))
    }
}
