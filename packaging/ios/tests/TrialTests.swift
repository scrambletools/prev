import XCTest

final class TrialTests: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "run.prev")

    override func setUp() {
        continueAfterFailure = true
        XCUIDevice.shared.orientation = .portrait
        app.launch()
        sleep(3)
    }

    override func tearDown() {
        XCTAssertEqual(app.state, .runningForeground)
        app.terminate()
    }

    func shot(_ name: String) {
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = name
        picture.lifetime = .keepAlways
        add(picture)
    }

    func at(_ x: CGFloat, _ y: CGFloat) -> XCUICoordinate {
        app.coordinate(withNormalizedOffset: CGVector(dx: x, dy: y))
    }

    func bar(fromRight: CGFloat) -> XCUICoordinate {
        let top = safeTop() + 28
        return at(1, 0).withOffset(CGVector(dx: -fromRight, dy: top))
    }

    func bar(fromLeft: CGFloat) -> XCUICoordinate {
        at(0, 0).withOffset(CGVector(dx: fromLeft, dy: safeTop() + 28))
    }

    func menu(_ down: CGFloat) -> XCUICoordinate {
        at(1, 0).withOffset(CGVector(dx: -110, dy: safeTop() + down))
    }

    func safeTop() -> CGFloat {
        let status = XCUIApplication(bundleIdentifier: "com.apple.springboard").statusBars.firstMatch
        return status.exists ? status.frame.maxY : 24
    }

    func openSample() {
        at(0.5, 0.5).withOffset(CGVector(dx: 0, dy: 182)).tap()
        sleep(4)
    }

    func testReading() {
        shot("1-start")
        openSample()
        shot("2-opened")
        app.swipeUp(velocity: .fast)
        sleep(3)
        shot("3-flung")
        app.pinch(withScale: 2, velocity: 2)
        sleep(3)
        shot("4-pinched")
        at(0.5, 0.5).doubleTap()
        sleep(3)
        shot("5-fitted")
        XCUIDevice.shared.orientation = .landscapeLeft
        sleep(4)
        shot("6-landscape")
    }

    func testSearchAndCopy() {
        openSample()
        let title = safeTop() + 56 + 0.306 * (app.frame.width - 30)
        let word = at(0.2, 0).withOffset(CGVector(dx: 0, dy: title))
        word.press(forDuration: 1, thenDragTo: at(0.6, 0).withOffset(CGVector(dx: 0, dy: title)))
        sleep(2)
        shot("7-selected")
        at(0, 1).withOffset(CGVector(dx: 86, dy: -62)).tap()
        sleep(2)
        shot("7-marked")
        bar(fromLeft: 28).tap()
        sleep(2)
        shot("7-closed")
        at(0.4, 0).withOffset(CGVector(dx: 0, dy: title)).tap()
        sleep(2)
        shot("7-tapped")
        bar(fromLeft: 28).tap()
        sleep(2)
        bar(fromRight: 120).tap()
        sleep(3)
        shot("8-keyboard")
        app.typeText("the")
        sleep(3)
        shot("9-found")
    }

    func testMarkup() {
        openSample()
        bar(fromRight: 70).tap()
        sleep(2)
        shot("9-markup")
    }

    func testSendingToPrinter() {
        openSample()
        bar(fromRight: 26).tap()
        sleep(2)
        shot("9-menu")
        open("Evening sail.jpg")
        bar(fromRight: 26).tap()
        sleep(2)
        menu(280).tap()
        let shown = app.navigationBars.firstMatch.waitForExistence(timeout: 30)
        shot("9-printing")
        XCTAssertTrue(shown)
        XCTAssertFalse(app.otherElements["ActivityListView"].exists)
    }

    func testSettings() {
        bar(fromRight: 30).tap()
        sleep(2)
        shot("1-settings")
        bar(fromLeft: 28).tap()
        sleep(2)
        openSample()
        bar(fromRight: 26).tap()
        sleep(2)
        menu(124).tap()
        sleep(2)
        shot("1-settings-over-pdf")
    }

    func testPicking() {
        at(0.5, 0.5).withOffset(CGVector(dx: 0, dy: 54)).tap()
        XCTAssertTrue(app.navigationBars.firstMatch.waitForExistence(timeout: 60))
        sleep(5)
        shot("10-picker")
    }

    func pickImage(from place: String) {
        at(0.5, 0.5).withOffset(CGVector(dx: 0, dy: 118)).tap()
        let choice = app.buttons[place].firstMatch
        XCTAssertTrue(choice.waitForExistence(timeout: 20))
        shot("10-choice")
        choice.tap()
    }

    func testPickingImageFile() {
        pickImage(from: "Files")
        XCTAssertTrue(app.navigationBars.firstMatch.waitForExistence(timeout: 60))
        sleep(5)
        shot("10-image-files")
    }

    func testPickingPhoto() {
        pickImage(from: "Photos")
        let photo = app.images.matching(NSPredicate(format: "label BEGINSWITH 'Photo'")).firstMatch
        XCTAssertTrue(photo.waitForExistence(timeout: 60))
        sleep(3)
        shot("11-photos")
        // By its place, as the picker is another process and says nothing there can be tapped.
        photo.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        sleep(6)
        shot("12-photo")
    }

    func open(_ file: String) {
        app.terminate()
        app.launchArguments = ["/tmp/prev-trial/" + file]
        app.launch()
        sleep(5)
    }

    func testViewingImages() {
        open("Evening sail.jpg")
        shot("13-image")
        app.pinch(withScale: 3, velocity: 3)
        sleep(2)
        shot("14-image-pinched")
        app.swipeLeft()
        sleep(2)
        shot("15-image-moved")
        bar(fromRight: 26).tap()
        sleep(2)
        menu(240).tap()
        XCTAssertTrue(app.otherElements["ActivityListView"].firstMatch.waitForExistence(timeout: 30))
        sleep(3)
        shot("15-sharing")
        open("Evening sail.heic")
        shot("16-heic")
        open("Words.svg")
        shot("16-svg")
    }

    func testViewingText() {
        open("Planting plan.md")
        shot("17-markdown")
        app.swipeUp()
        sleep(3)
        shot("18-markdown-scrolled")
        app.pinch(withScale: 2, velocity: 2)
        sleep(2)
        shot("19-markdown-larger")
        bar(fromRight: 120).tap()
        sleep(3)
        app.typeText("the")
        sleep(3)
        shot("20-markdown-found")
        open("Notes.txt")
        shot("21-text")
        open("Code.md")
        shot("22-code")
    }

    func testWriting() throws {
        open("Edited.md")
        bar(fromRight: 70).tap()
        sleep(3)
        shot("23-editing")
        app.typeText("Typed\nhere ")
        sleep(4)
        shot("24-typed")
        let saved = try String(contentsOfFile: "/tmp/prev-trial/Edited.md", encoding: .utf8)
        XCTAssertTrue(saved.hasPrefix("# Typed\n\nhere Edited"), saved)
        bar(fromLeft: 30).tap()
        sleep(3)
        shot("25-read-again")
        app.terminate()
        app.launchArguments = []
        app.launch()
        sleep(3)
        shot("26-recent")
    }
}
