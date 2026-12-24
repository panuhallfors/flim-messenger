// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

import FlimCoreBindings
import Testing

@testable import FlimKit

private struct FakeFinder: FindPeopleSource {
    func findByUsername(username: String) throws -> String? {
        if username == "bad" { throw FlimCoreBindings.Error.Invalid(message: "username") }
        return username == "anni.01" ? "c:a" : nil
    }
    func findByPhoneNumber(number: String) throws -> String? { throw FlimCoreBindings.Error.NoAnswer(message: "") }
}

@Suite("010 finding people") struct FindPersonTests {
    @MainActor @Test func aLookupOpensTheChatOrSaysWhyNot() async {
        let model = FindPersonModel(kind: .username, source: FakeFinder())
        #expect(!model.canFind)
        model.text = "anni.01"
        #expect(await model.find() == "c:a")
        model.text = "nobody.02"
        #expect(await model.find() == nil)
        #expect(model.state == .nobody)
        model.text = "bad"
        #expect(model.state == .typing)
        _ = await model.find()
        #expect(model.state == .invalid)
        let number = FindPersonModel(kind: .phoneNumber, source: FakeFinder())
        number.text = "+358401234567"
        _ = await number.find()
        #expect(number.state == .failed)
    }
}
