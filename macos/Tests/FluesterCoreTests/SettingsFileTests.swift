import XCTest
@testable import FluesterCore

/// settings.json: Übernahme aus den UserDefaults, kaputte Datei, Erhalt fremder Felder (fluester-ui).
final class SettingsFileTests: XCTestCase {
    private func encoded(_ s: Settings) throws -> Data { try JSONEncoder().encode(s) }

    func testFileWinsOverLegacy() throws {
        var fromFile = Settings()
        fromFile.hotkey = .rightOption
        var legacy = Settings()
        legacy.hotkey = .rightCommand
        XCTAssertEqual(SettingsFile.load(file: try encoded(fromFile), legacy: try encoded(legacy)), .file(fromFile))
    }

    func testMigratesFromUserDefaultsOnce() throws {
        var legacy = Settings()
        legacy.dictionary = [DictionaryEntry(term: "Beeni", soundsLike: ["bini"])]
        legacy.keepMicOpenSeconds = -1
        XCTAssertEqual(SettingsFile.load(file: nil, legacy: try encoded(legacy)), .migrated(legacy))
    }

    func testFreshAndBroken() {
        XCTAssertEqual(SettingsFile.load(file: nil, legacy: nil), .fresh)
        XCTAssertEqual(SettingsFile.load(file: nil, legacy: Data("kaputt".utf8)), .fresh)
        XCTAssertEqual(SettingsFile.load(file: Data("{ halb".utf8), legacy: nil), .broken)
        XCTAssertEqual(SettingsFile.load(file: Data("[1,2]".utf8), legacy: nil), .broken)
    }

    func testUnknownFieldsSurviveSave() throws {
        let existing = Data(#"{"hotkey":"fn","uiOnlyField":{"a":1},"futureFlag":true,"sounds":false}"#.utf8)
        var s = Settings()
        s.hotkey = .rightControl
        s.sounds = true
        let out = try SettingsFile.merged(existing: existing, settings: s)
        let obj = try XCTUnwrap(try JSONSerialization.jsonObject(with: out) as? [String: Any])
        XCTAssertEqual(obj["hotkey"] as? String, "rightControl")
        XCTAssertEqual(obj["sounds"] as? Bool, true)
        XCTAssertEqual(obj["futureFlag"] as? Bool, true)
        XCTAssertEqual((obj["uiOnlyField"] as? [String: Any])?["a"] as? Int, 1)
        // Und die App liest ihre eigene Datei wieder genauso
        XCTAssertEqual(SettingsFile.decode(out), s)
    }

    func testMergeWithoutOrWithBrokenExisting() throws {
        let s = Settings()
        XCTAssertEqual(SettingsFile.decode(try SettingsFile.merged(existing: nil, settings: s)), s)
        XCTAssertEqual(SettingsFile.decode(try SettingsFile.merged(existing: Data("nicht json".utf8), settings: s)), s)
    }

    func testFieldsWrittenByTheUIAreRead() throws {
        // So schreibt fluester-ui (camelCase wie Swift, unbekannte Felder egal)
        let json = #"""
        {"hotkey":"custom","customHotkeyCode":105,"customHotkeyName":"F13","microphoneUID":"AppleUSBAudioEngine:X:Y:1:1",
         "microphoneName":"Shure MV7","cloudChat":{"providerID":"anthropic","baseURL":"https://api.anthropic.com/v1","model":"claude-haiku-5-5"},
         "styles":{"messages":"veryCasual","email":"formal","work":"casual","code":"raw","other":"formal","overrides":{}},"neu":1}
        """#
        let s = try XCTUnwrap(SettingsFile.decode(Data(json.utf8)))
        XCTAssertEqual(s.hotkey, .custom)
        XCTAssertEqual(s.customHotkeyCode, 105)
        XCTAssertEqual(s.hotkeyLabel, "F13")
        XCTAssertEqual(s.microphoneName, "Shure MV7")
        XCTAssertEqual(s.cloudChat.providerID, "anthropic")
        XCTAssertEqual(s.styles.messages, .veryCasual)
    }
}
