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

    func safeTop() -> CGFloat {
        let status = XCUIApplication(bundleIdentifier: "com.apple.springboard").statusBars.firstMatch
        return status.exists ? status.frame.maxY : 24
    }

    func openSample() {
        at(0.5, 0.5).withOffset(CGVector(dx: 0, dy: 148)).tap()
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
        at(0.4, 0.45).press(forDuration: 1, thenDragTo: at(0.7, 0.5))
        sleep(2)
        shot("7-selected")
        bar(fromRight: 78).tap()
        sleep(3)
        shot("8-keyboard")
        app.typeText("the")
        sleep(3)
        shot("9-found")
    }

    func testPicking() {
        at(0.5, 0.5).withOffset(CGVector(dx: 0, dy: 84)).tap()
        sleep(5)
        shot("10-picker")
    }
}
