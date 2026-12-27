import XCTest

final class RetoldUITests: XCTestCase {
    let app = XCUIApplication()
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }
    override func tearDown() {
        if (testRun?.failureCount ?? 0) > 0 { photo("failure") }
        super.tearDown()
    }
    func photo(_ name: String) {
        Thread.sleep(forTimeInterval: 0.45)
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "retold-" + name
        shot.lifetime = .keepAlways
        add(shot)
    }
    func button(_ name: String) {
        let b = app.buttons[name].firstMatch
        XCTAssertTrue(b.exists || b.waitForExistence(timeout: 8), "Missing \(name): \(app.debugDescription)")
        if !b.isHittable {
            app.swipeUp()
            Thread.sleep(forTimeInterval: 0.45)
        }
        b.tap()
    }
    func heading(_ name: String) {
        let title = app.staticTexts["panel-heading"].firstMatch
        if title.exists && title.label == name { return }
        XCTAssertTrue(title.exists || title.waitForExistence(timeout: 8))
        let match = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", name), object: title)
        XCTAssertEqual(XCTWaiter().wait(for: [match], timeout: 6), .completed, app.debugDescription)
    }
    func tapPad(_ name: String, fallback: CGVector) {
        let key = app.buttons["pad-" + name].firstMatch
        if key.exists {
            key.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        } else {
            app.coordinate(withNormalizedOffset: fallback).tap()
        }
    }
    func pressStart() {
        XCTAssertTrue(app.buttons["Pause"].exists || app.buttons["Pause"].waitForExistence(timeout: 8))
        // Tap the actual pad. VoiceOver can group disabled UIKit subviews
        // under the responder, so use its portrait geometry when grouped.
        tapPad("START", fallback: CGVector(dx: 0.607, dy: 0.94))
        if !app.staticTexts["panel-heading"].waitForExistence(timeout: 3) { photo("startfailure") }
        heading("Menu")
    }
    func testLibraryAndSettings() {
        app.launch()
        XCTAssertTrue(app.navigationBars["Retold"].waitForExistence(timeout: 8))
        button("Settings")
        XCTAssertTrue(app.navigationBars["Settings"].waitForExistence(timeout: 8))
        photo("settings")
        let voxel = app.switches["Voxel terrain"].firstMatch
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.52, dy: 0.79)).press(forDuration: 0.14, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.52, dy: 0.32)), withVelocity: .slow, thenHoldForDuration: 0.3)
        Thread.sleep(forTimeInterval: 0.4)
        XCTAssertTrue(voxel.waitForExistence(timeout: 5))
        if voxel.value as? String != "1" { voxel.coordinate(withNormalizedOffset: CGVector(dx: 0.90, dy: 0.5)).tap() }
        photo("camera")
        XCTAssertTrue(app.sliders["camera-tilt"].waitForExistence(timeout: 5), app.debugDescription)
        button("Done")
        XCTAssertTrue(app.navigationBars["Retold"].waitForExistence(timeout: 5))
    }
    func testFieldMenuAndResume() {
        app.launchArguments = ["-retoldField", "-retoldTestSuite", "field", "-terrain", "NO"]
        app.launch()
        heading("Retold")
        photo("title")
        button("New game")
        heading("Introduction")
        button("Choose names")
        heading("Choose names")
        photo("names")
        button("Back"); button("Back"); button("Continue")
        photo("field")
        pressStart()
        photo("menu")
        for (name, screen) in [("Party","party"),("Bag","bag"),("Pokédex","index"),("Trainer card","card")] {
            button(name); heading(name); photo(screen); button("Back"); heading("Menu")
        }
        button("Save"); heading("Save game"); button("Confirm")
        XCTAssertTrue(app.staticTexts["Progress saved."].waitForExistence(timeout: 5))
        button("Continue")
        button("Load save"); heading("Load save"); button("Confirm")
        pressStart(); button("PC"); heading("PC storage"); photo("storage")
        button("Withdraw item"); button("Tonic"); heading("PC storage"); button("Back")
        pressStart(); button("Bag")
        XCTAssertTrue(app.buttons["Tonic"].waitForExistence(timeout: 4))
        button("Back"); button("Load save"); button("Confirm")
        pressStart(); button("Bag"); heading("Bag")
        XCTAssertFalse(app.buttons["Tonic"].exists)
        button("Back"); button("Back")
        // Collect a real field item using the on-screen A button, then walk
        // to the clerk and buy one. This also tests the short-tap latch.
        let a = CGVector(dx: 0.86, dy: 0.72)
        tapPad("A", fallback: a)
        XCTAssertTrue(app.staticTexts["Picked up Tonic."].waitForExistence(timeout: 6),app.debugDescription)
        button("Continue")
        let right = app.coordinate(withNormalizedOffset: CGVector(dx: 0.37, dy: 0.75))
        right.tap()
        Thread.sleep(forTimeInterval: 0.6)
        tapPad("A", fallback: a)
        heading("Mart"); photo("mart")
        button("Buy"); heading("Buy one"); photo("buy"); button("Capsule")
        XCTAssertTrue(app.staticTexts["Bought Capsule."].waitForExistence(timeout: 6))
        button("Continue"); button("Back"); button("Back")
        tapPad("SELECT", fallback: CGVector(dx: 0.39, dy: 0.94))
        XCTAssertTrue(app.staticTexts["Quick save made."].waitForExistence(timeout: 6))
        button("Continue")
        button("Pause"); button("Save transfer")
        XCTAssertTrue(app.buttons["Import save"].waitForExistence(timeout: 6))
        photo("transfer"); button("Done")
        button("Pause"); button("Keep playing")
        app.terminate(); app.launch(); heading("Retold"); button("Continue"); pressStart()
        button("Trainer card"); heading("Trainer card")
        XCTAssertTrue(app.staticTexts["Ari"].exists)
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS '2800'")).firstMatch.waitForExistence(timeout: 4), app.debugDescription)
        button("Back"); button("Bag"); heading("Bag")
        XCTAssertTrue(app.buttons["Tonic"].exists)
        button("Back"); button("Load save"); button("Confirm")
        pressStart(); button("Bag"); heading("Bag")
        XCTAssertFalse(app.buttons["Tonic"].exists)
        button("Back"); button("Load quick save"); button("Confirm")
        pressStart(); button("Bag"); heading("Bag"); XCTAssertTrue(app.buttons["Tonic"].exists)
    }

    func launchField(_ test: String) {
        app.launchArguments = ["-retoldField", "-retoldTestSuite", test, "-terrain", "NO", "-walkSpeed", "1", "-encounters", "200"]
        app.launch(); heading("Retold"); button("Continue")
        XCTAssertTrue(app.buttons["Pause"].waitForExistence(timeout: 8))
    }
    func testCompanionAndPaletteAfterRelaunch() {
        app.launchArguments = ["-retoldField", "-retoldTestSuite", "trail", "-colors", "3", "-terrain", "NO", "-follower", "YES"]
        app.launch(); heading("Retold"); button("Continue")
        XCTAssertTrue(app.buttons["Pause"].waitForExistence(timeout: 8))
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.75)).tap()
        Thread.sleep(forTimeInterval: 1)
        photo("lantern")
        button("Pause"); button("Keep playing")
        app.terminate(); app.launch(); heading("Retold"); button("Continue")
        XCTAssertTrue(app.buttons["Pause"].waitForExistence(timeout: 8))
        photo("resumedlantern"); pressStart(); button("Trainer card")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Steps      1'")).firstMatch.waitForExistence(timeout: 5), app.debugDescription)
    }
    func testWildBattleAndCapture() {
        launchField("battle")
        for direction in [CGVector(dx: 0.25, dy: 0.81)] + Array(repeating: CGVector(dx: 0.37, dy: 0.75), count: 3) {
            app.coordinate(withNormalizedOffset: direction).tap()
            Thread.sleep(forTimeInterval: 0.6)
        }
        heading("Wild encounter"); photo("battle")
        button("Fight"); heading("Fight"); photo("moves"); button("Glide"); button("Continue")
        XCTAssertTrue(app.buttons["Release Glide"].waitForExistence(timeout: 8), app.debugDescription)
        XCTAssertFalse(app.buttons["Bag"].exists)
        photo("glide")
        button("Battle saves"); heading("Battle saves"); photo("saves")
        button("Quick save")
        XCTAssertTrue(app.staticTexts["Quick save made."].waitForExistence(timeout: 8))
        button("Continue"); button("Release Glide"); button("Continue")
        button("Battle saves"); button("Rewind turn"); heading("Rewind turn"); photo("undoturn"); button("Confirm")
        heading("Wild encounter"); button("Release Glide"); button("Continue")
        // Reload the earlier quick slot from a fresh process, not the undo list.
        app.terminate(); app.launch(); heading("Retold"); button("Continue")
        heading("Wild encounter")
        XCTAssertTrue(app.buttons["Fight"].waitForExistence(timeout: 7))
        button("Battle saves"); button("Load quick save"); heading("Load quick save"); button("Confirm")
        heading("Wild encounter"); button("Release Glide"); button("Continue")
        button("Fight"); heading("Fight")
        XCTAssertTrue((app.buttons["Glide"].value as? String)?.hasPrefix("9 PP") == true,app.debugDescription)
        button("Boost"); button("Continue")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Attack +1'")).firstMatch.waitForExistence(timeout: 8))
        photo("active")
        button("Bag"); button("Supply")
        XCTAssertTrue(app.staticTexts["Caught MOSS!"].waitForExistence(timeout: 6),app.debugDescription)
        button("Continue"); pressStart(); button("Party"); heading("Party")
        XCTAssertTrue(app.buttons["MOSS"].exists); photo("team")
        button("MOSS"); heading("Summary"); photo("summary")
        button("Back"); button("Back"); button("PC"); button("Deposit member"); button("MOSS")
        button("Withdraw member"); button("MOSS"); heading("PC storage"); button("Back")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.25, dy: 0.81)).tap()
        Thread.sleep(forTimeInterval: 2.8)
        tapPad("A", fallback: CGVector(dx: 0.86, dy: 0.72))
        heading("Care center"); photo("care"); button("Restore party")
        XCTAssertTrue(app.staticTexts["Party fully restored."].waitForExistence(timeout: 8))
        button("Continue"); pressStart(); button("Party"); heading("Party")
        XCTAssertTrue((app.buttons["MOSS"].value as? String)?.contains("17 / 17 HP") == true, app.debugDescription)
        button("EMBER"); heading("Summary")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Glide    10 PP' AND label CONTAINS 'Boost    12 PP'")).firstMatch.exists)
    }
    func testTrainerVictoryAndLearningAfterRelaunch() {
        launchField("trainer")
        let down = CGVector(dx: 0.25, dy: 0.81)
        let right = CGVector(dx: 0.37, dy: 0.75)
        for direction in [down, right, right, down, down] {
            app.coordinate(withNormalizedOffset: direction).tap()
            Thread.sleep(forTimeInterval: 0.65)
        }
        tapPad("A", fallback: CGVector(dx: 0.86, dy: 0.72))
        heading("Trainer battle"); photo("trainer")
        XCTAssertFalse(app.buttons["Run"].exists)
        for _ in 0..<10 {
            button("Fight"); heading("Fight"); button("Pulse")
            XCTAssertTrue(app.buttons["Continue"].waitForExistence(timeout: 6))
            let victory = app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Victory!' AND label CONTAINS 'Evolved into RILL'" )).firstMatch.exists
            if victory { photo("victory") }
            button("Continue")
            if victory { break }
        }
        heading("Learn a move")
        app.terminate(); app.launch(); heading("Retold"); button("Continue")
        heading("Learn a move"); photo("learn")
        button("Keep current moves"); heading("Skip this move?"); button("Go back")
        button("Glide"); heading("Replace move?"); photo("replace")
        button("Replace Glide")
        XCTAssertTrue(app.staticTexts["RILL learned Ripple."].waitForExistence(timeout: 5))
        button("Continue")
        app.terminate(); app.launch(); heading("Retold"); button("Continue")
        pressStart(); button("Party"); button("RILL"); heading("Summary")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'Ripple' AND label CONTAINS 'Level 7' AND NOT (label CONTAINS 'Glide')")).firstMatch.exists, app.debugDescription)
        photo("trained")
    }
    // Files initially draws the previous directory contents before it has
    // indexed new documents. Wait for both copies, then tap the icon, not
    // the static filename label that can change as the grid refreshes.
    func importFile(_ name: String, afterExport: Bool = false) {
        button("Import save")
        func file(_ filename: String) -> XCUIElement {
            app.descendants(matching: .any).matching(NSPredicate(
                format: "label BEGINSWITH[c] %@ OR identifier BEGINSWITH[c] %@", filename, filename
            )).firstMatch
        }
        let filename = name + ".sav"
        let entry = file(filename)
        XCTAssertTrue(entry.waitForExistence(timeout: 75), app.debugDescription)
        if afterExport {
            for expected in ["June.sav", "Red-copy.sav", "Red-copy-2.sav"] {
                XCTAssertTrue(file(expected).waitForExistence(timeout: 45), app.debugDescription)
            }
        }
        photo(afterExport ? "copies" : "picker")
        let confirm = app.buttons["Replace auto-resume"].firstMatch
        for _ in 0..<2 {
            if confirm.exists { break }
            let named = app.cells.matching(NSPredicate(format: "label BEGINSWITH[c] %@ OR identifier BEGINSWITH[c] %@", filename, filename)).firstMatch
            let cell = named.exists ? named : app.cells.containing(.staticText, identifier: filename).firstMatch
            XCTAssertTrue(cell.waitForExistence(timeout: 12), app.debugDescription)
            let isGrid = cell.frame.height > 110
            cell.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: isGrid ? 0.24 : 0.5)).tap()
            if confirm.waitForExistence(timeout: 12) { break }
            let open = app.buttons["Open"].firstMatch
            if open.exists && open.isHittable && open.isEnabled { open.tap(); break }
            if !entry.exists { break }
        }
        XCTAssertTrue(confirm.waitForExistence(timeout: 25), app.debugDescription)
        confirm.tap()
        XCTAssertTrue(app.buttons["Pause"].waitForExistence(timeout: 12),app.debugDescription)
    }
    func testZSaveTransferThroughFiles() {
        launchField("transfer")
        button("Pause"); button("Save transfer"); importFile("June")
        pressStart(); button("PC"); button("Withdraw member"); heading("Withdraw")
        for name in ["DAWN", "DUSK", "SKY"] { XCTAssertTrue(app.buttons[name].exists) }
        XCTAssertFalse(app.buttons["STALE"].exists)
        button("DAWN"); heading("PC storage"); button("Back")
        pressStart(); button("Party"); heading("Party"); XCTAssertTrue(app.buttons["DAWN"].exists)
        button("PINE"); button("Make lead"); button("Back"); button("Back")
        button("Pause"); button("Keep playing")
        app.terminate(); app.launch(); heading("Retold"); button("Continue")
        button("Pause"); button("Save transfer")
        XCTAssertTrue(app.buttons["Export updated copy"].waitForExistence(timeout: 5))
        photo("cartridge")
        button("Export updated copy")
        XCTAssertTrue(app.descendants(matching: .any)["exported-Red-copy.sav"].waitForExistence(timeout: 12), app.debugDescription)
        photo("export")
        button("Export updated copy")
        XCTAssertTrue(app.descendants(matching: .any)["exported-Red-copy-2.sav"].waitForExistence(timeout: 12), app.debugDescription)
        // Prove the copy itself contains the changes by first returning to
        // the untouched source and verifying the original party order.
        importFile("June", afterExport: true)
        pressStart(); button("Party"); heading("Party")
        XCTAssertTrue(app.buttons["BIRCH"].frame.minY < app.buttons["PINE"].frame.minY)
        XCTAssertFalse(app.buttons["DAWN"].exists)
        button("Back"); button("Back"); button("Pause"); button("Save transfer")
        importFile("Red-copy", afterExport: true)
        pressStart(); button("Party"); heading("Party")
        XCTAssertEqual(app.buttons["PINE"].frame.minY < app.buttons["BIRCH"].frame.minY,true)
        XCTAssertTrue(app.buttons["DAWN"].exists); photo("restored")
    }

    func replaceField(_ id: String, _ value: String) {
        let field = app.textFields[id]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        let old = (field.value as? String) ?? ""
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count) + value)
    }
    func testNewProfileAndManualCheckpoint() {
        app.launchArguments = ["-retoldField", "-retoldTestSuite", "names", "-terrain", "NO"]
        app.launch(); heading("Retold"); button("New game"); heading("Introduction")
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'expedition'")).firstMatch.exists)
        button("Choose names"); heading("Choose names")
        replaceField("field-1", "JUNE"); replaceField("field-2", "VEGA")
        app.textFields["field-2"].typeText("\n")
        button("Begin"); button("Replace auto-resume")
        pressStart(); button("PC"); button("Withdraw item"); button("Tonic"); button("Back")
        tapPad("A", fallback: CGVector(dx: 0.86, dy: 0.72)); button("Continue")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.37, dy: 0.75)).tap()
        Thread.sleep(forTimeInterval: 0.6)
        tapPad("A", fallback: CGVector(dx: 0.86, dy: 0.72)); heading("Mart")
        button("Buy"); button("Capsule"); button("Continue"); button("Back"); button("Back")
        pressStart(); button("Save"); button("Confirm"); button("Continue")
        button("Back"); app.coordinate(withNormalizedOffset: CGVector(dx: 0.12, dy: 0.75)).tap()
        Thread.sleep(forTimeInterval: 0.6)
        pressStart(); button("Load save"); button("Confirm")
        tapPad("A", fallback: CGVector(dx: 0.86, dy: 0.72)); heading("Mart"); button("Back")
        pressStart(); button("Trainer card"); heading("Trainer card")
        XCTAssertTrue(app.staticTexts["JUNE"].exists,app.debugDescription)
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS 'VEGA' AND label CONTAINS '2800'")).firstMatch.exists)
        photo("profile"); button("Back"); button("Bag"); heading("Bag")
        XCTAssertTrue(app.buttons["Capsule"].exists)
        XCTAssertTrue((app.buttons["Tonic"].value as? String)?.contains("2") == true)
    }
}
