import XCTest

final class Pictures: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "run.prev")
    let given = ProcessInfo.processInfo.environment

    var folder: String { given["PICTURES_FILES"]! }
    var pad: Bool { UIDevice.current.userInterfaceIdiom == .pad }

    override func setUp() {
        continueAfterFailure = true
        XCUIDevice.shared.orientation = .portrait
    }

    func settle(_ appearance: String) throws {
        let lines = """
            appearance = "\(appearance)"
            language = "\(given["PICTURES_LANGUAGE"]!)"
            system-accent = false
            accent-color = "#757575"
            auto-hide-toolbar = true

            """
        try lines.write(toFile: given["PICTURES_SETTINGS"]!, atomically: true, encoding: .utf8)
        XCUIDevice.shared.appearance = appearance == "dark" ? .dark : .light
    }

    func open(_ file: String?, _ appearance: String = "light") throws {
        app.terminate()
        try settle(appearance)
        app.launchArguments = file.map { [folder + "/" + $0] } ?? []
        app.launch()
        sleep(7)
        XCTAssertEqual(app.state, .runningForeground)
    }

    func take(_ name: String) throws {
        sleep(3)
        let file = URL(fileURLWithPath: given["PICTURES_OUT"]!).appendingPathComponent(name + ".png")
        try XCUIScreen.main.screenshot().pngRepresentation.write(to: file)
    }

    func tap(_ x: CGFloat, _ y: CGFloat) {
        let size = app.frame.size
        let across = given["PICTURES_MIRRORED"] == "1" ? size.width - x : x
        app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: across, dy: y)).tap()
        sleep(3)
    }

    func bar(fromRight: CGFloat) {
        let status = XCUIApplication(bundleIdentifier: "com.apple.springboard").statusBars.firstMatch
        tap(app.frame.width - fromRight, (status.exists ? status.frame.maxY : 24) + 28)
    }

    func testForm() throws {
        try open("Plot application.pdf")
        try take("1-form")
    }

    func testReport() throws {
        try open("Annual report.pdf")
        try take("2-report")
        bar(fromRight: 70)
        try take("5-markup")
    }

    func testPhoto() throws {
        try open("Evening sail.jpg", "dark")
        tap(pad ? 341 : 347, app.frame.height - (pad ? 48 : 70))
        try take("3-photo")
    }

    func testMarkdown() throws {
        try open("Planting plan.md")
        try take("4-markdown")
    }

    func testStart() throws {
        try open(nil)
        try take("6-start")
    }
}
