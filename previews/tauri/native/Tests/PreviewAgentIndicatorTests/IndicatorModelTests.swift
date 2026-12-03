import XCTest
import CoreGraphics
@testable import PreviewAgentIndicator

final class IndicatorModelTests: XCTestCase {
    private func snapshot(_ json: String) throws -> IndicatorSnapshot {
        try JSONDecoder().decode(IndicatorSnapshot.self, from: Data(json.utf8))
    }
    private func validSnapshot() throws -> IndicatorSnapshot {
        return try snapshot(#"{"version":1,"target":{"windowId":42,"pid":120},"changeName":"真实 Change 名称","watchPids":[121,122]}"#)
    }
    private let screen = CGRect(x: 0, y: 0, width: 1440, height: 900)
    private let frame = CGRect(x: 100, y: 100, width: 640, height: 420)
    private var geometry: IndicatorGeometry { IndicatorGeometry.make(target: frame, screens: [screen])! }
    private func window(_ id: UInt32, pid: Int32 = 120,
                        bounds: CGRect = CGRect(x: 100, y: 100, width: 640, height: 420),
                        onScreen: Bool = true, alpha: Double = 1) -> IndicatorWindow {
        IndicatorWindow(id: id, pid: pid, bounds: bounds, layer: 0, alpha: alpha, onScreen: onScreen)
    }

    func testValidSnapshotPreservesHostName() throws {
        let valid = try snapshot(#"{"version":1,"target":{"windowId":42,"pid":120},"changeName":"真实 Change 名称","watchPids":[121,122]}"#)
        try valid.validate(previous: nil)
        XCTAssertTrue(valid.changeName == "真实 Change 名称", "Host name must remain intact")
    }

    func testInvalidSnapshotsAreRejected() throws {
        for json in [
            #"{"version":2,"target":{"windowId":42,"pid":120},"changeName":"a","watchPids":[121,122]}"#,
            #"{"version":1,"target":{"windowId":0,"pid":120},"changeName":"a","watchPids":[121,122]}"#,
            #"{"version":1,"target":{"windowId":42,"pid":1},"changeName":"a","watchPids":[121,122]}"#,
            #"{"version":1,"target":{"windowId":42,"pid":120},"changeName":" ","watchPids":[121,122]}"#,
            #"{"version":1,"target":{"windowId":42,"pid":120},"changeName":"a","watchPids":[121,121]}"#,
            #"{"version":1,"target":{"windowId":42,"pid":120},"changeName":"a","watchPids":[121]}"#
        ] { XCTAssertThrowsError(try snapshot(json).validate(previous: nil), "Invalid protocol accepted") }
    }

    func testSnapshotUpdatePreservesProcessAndWatchOwnership() throws {
        let valid = try validSnapshot()
        let next = try snapshot(#"{"version":1,"target":{"windowId":43,"pid":120},"changeName":"renamed","watchPids":[122,121]}"#)
        try next.validate(previous: valid)
        XCTAssertThrowsError(try snapshot(#"{"version":1,"target":{"windowId":42,"pid":999},"changeName":"a","watchPids":[121,122]}"#).validate(previous: valid), "A new process must require a new helper")
        XCTAssertThrowsError(try snapshot(#"{"version":1,"target":{"windowId":42,"pid":120},"changeName":"a","watchPids":[121,999]}"#).validate(previous: valid), "Watch ownership must not be replaced")
    }

    func testBadgeAndDetailGeometry() throws {
        XCTAssertTrue(geometry.badge == CGRect(x: 702, y: 108, width: 30, height: 30), "Badge must stay in top-right target corner")
        XCTAssertTrue(geometry.permitsDetail(target: frame, screens: [screen]), "Detail must fit within target")
        XCTAssertTrue(IndicatorGeometry.appKitRect(geometry.badge, mainDisplayHeight: 900).minY == 762, "Quartz-to-AppKit conversion is wrong")
    }

    func testNegativeDisplayCoordinates() throws {
        let secondScreen = CGRect(x: -1200, y: -200, width: 1200, height: 900)
        let secondFrame = CGRect(x: -900, y: -150, width: 640, height: 420)
        XCTAssertTrue(IndicatorGeometry.make(target: secondFrame, screens: [screen, secondScreen]) != nil, "Negative display coordinates must work")
    }

    func testOffscreenAnchorIsHidden() throws {
        XCTAssertTrue(IndicatorGeometry.make(target: CGRect(x: 1420, y: 100, width: 300, height: 400), screens: [screen]) == nil, "Offscreen anchor must remain hidden")
    }

    func testSmallTargetHidesDetail() throws {
        let small = CGRect(x: 100, y: 100, width: 100, height: 70)
        XCTAssertTrue(!IndicatorGeometry.make(target: small, screens: [screen])!.permitsDetail(target: small, screens: [screen]), "Detail cannot escape small target")
    }

    func testUnknownGeometryIsHidden() throws {
        XCTAssertTrue(IndicatorGeometry.make(target: .null, screens: [screen]) == nil, "Unknown geometry must remain hidden")
    }

    func testVisibleTargetProjects() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [target], ownPanels: []), "Visible target must project")
    }

    func testUnrelatedFrontWindowOccludes() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(3, pid: 999), target], ownPanels: []), "Unrelated front window must hide projection")
    }

    func testSameProcessDialogOccludes() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(3), target], ownPanels: []), "Same-process dialog is still an occluder")
    }

    func testOwnPanelDoesNotOcclude() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(3), target], ownPanels: [3]), "Own panel must not hide itself")
    }

    func testOtherHelperOccludes() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(4, pid: 999), target], ownPanels: [3]), "Another helper must remain an occluder")
    }

    func testUnknownForegroundLayerOccludes() throws {
        let valid = try validSnapshot()
        let target = window(42)
        let unknownLayer = IndicatorWindow(id: 8, pid: 999, bounds: screen, layer: -1, alpha: 1, onScreen: true)
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [unknownLayer, target], ownPanels: []), "Unknown foreground layer must hide projection")
    }

    func testHigherWindowServerLevelCompositesAboveHelper() throws {
        let valid = try validSnapshot()
        let target = window(42)
        let higher = IndicatorWindow(id: 9, pid: 999, bounds: screen, layer: 20, alpha: 1, onScreen: true)
        XCTAssertTrue(indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [higher, target], ownPanels: []), "Higher WindowServer levels already composite above the normal-level helper")
    }

    func testUnknownForegroundBoundsOcclude() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(3, bounds: .null), target], ownPanels: []), "Unknown foreground bounds must hide projection")
    }

    func testWindowBehindTargetDoesNotOcclude() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [target, window(3, pid: 999)], ownPanels: []), "Windows behind target must not hide it")
    }

    func testNonoverlappingWindowDoesNotOcclude() throws {
        let valid = try validSnapshot()
        let target = window(42)
        XCTAssertTrue(indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(3, bounds: CGRect(x: 0, y: 0, width: 50, height: 50)), target], ownPanels: []), "Nonoverlapping windows must not hide projection")
    }

    func testHiddenTargetDoesNotProject() throws {
        let valid = try validSnapshot()
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(42, onScreen: false)], ownPanels: []), "Hidden target must not project")
    }

    func testTransparentTargetDoesNotProject() throws {
        let valid = try validSnapshot()
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(42, alpha: 0)], ownPanels: []), "Transparent target must not project")
    }

    func testReusedWindowIdDoesNotProject() throws {
        let valid = try validSnapshot()
        XCTAssertTrue(!indicatorIsUnobscured(target: valid.target, region: geometry.badge, windows: [window(42, pid: 999)], ownPanels: []), "Reused window ID from another process must not project")
    }

    func testDestroyedTargetRevokesGeometryAndReusedIdentityFails() throws {
        let valid = try validSnapshot()
        _ = try validateIndicatorTarget(valid.target, in: [window(42, onScreen: false)])
        let destroyed = try validateIndicatorTarget(valid.target, in: [])
        XCTAssertTrue(destroyed == nil, "Destroyed dialog must revoke its geometry without breaking the process connection")
        XCTAssertThrowsError(try validateIndicatorTarget(valid.target, in: [window(42, pid: 999)]), "Reused window ID must fail identity validation")
    }
}
