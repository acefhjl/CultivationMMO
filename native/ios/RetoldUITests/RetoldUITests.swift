import XCTest

final class RetoldUITests: XCTestCase {
    let app = XCUIApplication()
    override func setUp() {
        super.setUp()
        continueAfterFailure = false
    }
    override func tearDown() {
        if testRun?.hasSucceeded == false { photo("failure") }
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
        if !b.isHittable { app.swipeUp(); Thread.sleep(forTimeInterval: 0.35) }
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
        app.launchArguments = ["-retoldField"]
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
        heading("Mart")
        button("Buy"); heading("Buy one"); button("Capsule")
        XCTAssertTrue(app.staticTexts["Bought Capsule."].waitForExistence(timeout: 6))
        button("Continue"); button("Back"); button("Back")
        button("Pause"); button("Save transfer")
        XCTAssertTrue(app.buttons["Import save"].waitForExistence(timeout: 6))
        photo("transfer"); button("Done")
        button("Pause"); button("Keep playing")
        app.terminate(); app.launch(); heading("Retold"); button("Continue"); pressStart()
        button("Trainer card"); heading("Trainer card")
        XCTAssertTrue(app.staticTexts["Ari"].exists)
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS '2800'")).firstMatch.waitForExistence(timeout: 4), app.debugDescription)
        button("Back"); button("Bag"); heading("Bag")
        XCTAssertTrue(app.buttons["Tonic"].exists)
        button("Back"); button("Load save"); button("Confirm")
        pressStart(); button("Bag"); heading("Bag")
        XCTAssertFalse(app.buttons["Tonic"].exists)
    }
}
