import Foundation
import CoreGraphics

struct IndicatorError: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

struct IndicatorTarget: Decodable, Equatable {
    let windowId: UInt32
    let pid: Int32
}

// This is a complete Host projection, never an Agent-authored operation.
struct IndicatorSnapshot: Decodable {
    let version: Int
    let target: IndicatorTarget
    let changeName: String
    let watchPids: [Int32]

    func validate(previous: IndicatorSnapshot?) throws {
        guard version == 1, target.windowId > 0, target.pid > 1,
              !changeName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              changeName.utf8.count <= 8192,
              watchPids.count == 2, Set(watchPids).count == 2,
              watchPids.allSatisfy({ $0 > 1 }) else {
            throw IndicatorError("Invalid Preview indicator snapshot")
        }
        if let previous {
            guard target.pid == previous.target.pid,
                  Set(watchPids) == Set(previous.watchPids) else {
                throw IndicatorError("Preview indicator process binding changed")
            }
        }
    }
}

struct IndicatorWindow {
    let id: UInt32
    let pid: Int32
    let bounds: CGRect
    let layer: Int
    let alpha: Double
    let onScreen: Bool
}

struct IndicatorGeometry: Equatable {
    let badge: CGRect
    let detail: CGRect

    // Quartz uses the main display's top-left; AppKit uses its bottom-left.
    static func appKitRect(_ rect: CGRect, mainDisplayHeight: CGFloat) -> CGRect {
        CGRect(x: rect.minX, y: mainDisplayHeight - rect.maxY,
               width: rect.width, height: rect.height)
    }

    static func make(target: CGRect, screens: [CGRect]) -> IndicatorGeometry? {
        guard target.isFiniteRectangle, target.width >= 52, target.height >= 52 else { return nil }
        let badge = CGRect(x: target.maxX - 38, y: target.minY + 8, width: 30, height: 30)
        let detailWidth = min(280, target.width - 16)
        let detail = CGRect(x: target.maxX - 8 - detailWidth, y: badge.maxY + 6,
                            width: detailWidth, height: 68)
        guard screens.contains(where: { $0.contains(badge) }) else { return nil }
        return IndicatorGeometry(badge: badge, detail: detail)
    }

    func permitsDetail(target: CGRect, screens: [CGRect]) -> Bool {
        detail.width >= 160 && target.contains(detail)
            && screens.contains(where: { $0.contains(detail) })
    }
}

extension CGRect {
    var isFiniteRectangle: Bool {
        !isNull && !isInfinite && [minX, minY, width, height].allSatisfy(\.isFinite)
    }
}

// The list must be the WindowServer's front-to-back on-screen snapshot.
// Only this helper's own panel IDs are exempt: another connection is an occluder.
// A normal-level panel cannot overtake higher levels; WindowServer composites
// those above it. Treating their bounds as opaque would hide behind permanent
// full-screen transparent system overlays. Unknown geometry remains fail-closed.
func indicatorIsUnobscured(target: IndicatorTarget, region: CGRect,
                            windows: [IndicatorWindow], ownPanels: Set<UInt32>) -> Bool {
    guard region.isFiniteRectangle, !region.isEmpty,
          let index = windows.firstIndex(where: { $0.id == target.windowId }),
          windows[index].pid == target.pid, windows[index].layer == 0,
          windows[index].onScreen, windows[index].alpha > 0,
          windows[index].bounds.contains(region) else { return false }
    return !windows[..<index].contains { window in
        !ownPanels.contains(window.id) && window.onScreen && window.alpha > 0
            && (!window.bounds.isFiniteRectangle || (window.layer <= 0 && window.bounds.intersects(region)))
    }
}

func validateIndicatorTarget(_ target: IndicatorTarget,
                             in windows: [IndicatorWindow]) throws -> IndicatorWindow? {
    guard let window = windows.first(where: { $0.id == target.windowId }) else { return nil }
    guard window.pid == target.pid, window.layer == 0 else {
        throw IndicatorError("Confirmed Preview window changed owner or window layer")
    }
    return window
}

func readIndicatorWindows(onScreenOnly: Bool) throws -> [IndicatorWindow] {
    let option: CGWindowListOption = onScreenOnly ? .optionOnScreenOnly : .optionAll
    guard let rows = CGWindowListCopyWindowInfo(option, kCGNullWindowID) as? [[String: Any]] else {
        throw IndicatorError("Could not inspect Preview window identity")
    }
    return rows.compactMap { row in
        guard let id = row[kCGWindowNumber as String] as? UInt32,
              let pid = row[kCGWindowOwnerPID as String] as? Int32 else { return nil }
        let bounds = (row[kCGWindowBounds as String] as? [String: Any])
            .flatMap { CGRect(dictionaryRepresentation: $0 as CFDictionary) } ?? .null
        return IndicatorWindow(id: id, pid: pid, bounds: bounds,
                               layer: row[kCGWindowLayer as String] as? Int ?? -1,
                               alpha: row[kCGWindowAlpha as String] as? Double ?? 1,
                               onScreen: row[kCGWindowIsOnscreen as String] as? Bool ?? false)
    }
}
