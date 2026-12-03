import AppKit
import Foundation
import Darwin

private final class IndicatorPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

private final class IndicatorButton: NSButton {
    override var acceptsFirstResponder: Bool { false }
    override var needsPanelToBecomeKey: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

private final class IndicatorApplication: NSObject {
    private let badge: IndicatorPanel
    private let detail: IndicatorPanel
    private let changeLabel = NSTextField(labelWithString: "")
    private var snapshot: IndicatorSnapshot?
    private var detailsOpen = false
    private var observedTargetValid = false
    private var input = Data()
    private var timer: Timer?
    private var processSources: [DispatchSourceProcess] = []
    private var observers: [NSObjectProtocol] = []
    private var finishing = false
    private let lineLimit = 65536

    init(icon: NSImage) {
        badge = Self.panel(size: NSSize(width: 30, height: 30), title: "Sdable Preview Agent Indicator")
        detail = Self.panel(size: NSSize(width: 280, height: 68), title: "Sdable Preview Agent Details")
        super.init()

        let button = IndicatorButton(frame: NSRect(x: 0, y: 0, width: 30, height: 30))
        button.isBordered = false
        button.image = NSImage(systemSymbolName: "sparkles", accessibilityDescription: "Agent 正在操作")
        button.imageScaling = .scaleProportionallyDown
        button.contentTintColor = .systemPurple
        button.toolTip = "Agent 正在操作"
        button.setAccessibilityLabel("Agent 正在操作")
        button.target = self
        button.action = #selector(toggleDetails)
        badge.contentView?.addSubview(button)

        let appIcon = NSImageView(frame: NSRect(x: 12, y: 38, width: 20, height: 20))
        appIcon.image = icon
        appIcon.imageScaling = .scaleProportionallyDown
        appIcon.setAccessibilityLabel("Sdable")
        detail.contentView?.addSubview(appIcon)
        let heading = NSTextField(labelWithString: "Agent 正在操作")
        heading.frame = NSRect(x: 40, y: 39, width: 204, height: 18)
        heading.font = .systemFont(ofSize: 13, weight: .medium)
        heading.autoresizingMask = [.width]
        detail.contentView?.addSubview(heading)
        let close = IndicatorButton(frame: NSRect(x: 250, y: 38, width: 20, height: 20))
        close.isBordered = false
        close.image = NSImage(systemSymbolName: "xmark", accessibilityDescription: "关闭详情")
        close.setAccessibilityLabel("关闭详情")
        close.toolTip = "关闭详情"
        close.autoresizingMask = [.minXMargin]
        close.target = self
        close.action = #selector(closeDetails)
        detail.contentView?.addSubview(close)
        changeLabel.frame = NSRect(x: 12, y: 12, width: 256, height: 18)
        changeLabel.font = .systemFont(ofSize: 12)
        changeLabel.textColor = .secondaryLabelColor
        changeLabel.lineBreakMode = .byTruncatingTail
        changeLabel.usesSingleLineMode = true
        changeLabel.maximumNumberOfLines = 1
        changeLabel.autoresizingMask = [.width]
        detail.contentView?.addSubview(changeLabel)
    }

    private static func panel(size: NSSize, title: String) -> IndicatorPanel {
        let panel = IndicatorPanel(contentRect: NSRect(origin: .zero, size: size),
                                   styleMask: [.borderless, .nonactivatingPanel],
                                   backing: .buffered, defer: false)
        panel.title = title
        panel.level = .normal
        panel.isFloatingPanel = false
        panel.hidesOnDeactivate = false
        panel.becomesKeyOnlyIfNeeded = true
        panel.isReleasedWhenClosed = false
        panel.isMovable = false
        panel.hasShadow = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.animationBehavior = .none
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle, .stationary]
        let view = NSView(frame: NSRect(origin: .zero, size: size))
        view.wantsLayer = true
        view.layer?.cornerRadius = 8
        view.layer?.borderWidth = 1
        view.layer?.borderColor = NSColor.separatorColor.cgColor
        view.layer?.backgroundColor = NSColor.windowBackgroundColor.cgColor
        panel.contentView = view
        return panel
    }

    func start() {
        signal(SIGPIPE, SIG_IGN)
        FileHandle.standardInput.readabilityHandler = { [weak self] handle in
            let data = handle.availableData
            DispatchQueue.main.async { self?.consume(data) }
        }
        timer = Timer(timeInterval: 0.1, repeats: true) { [weak self] _ in self?.refresh() }
        RunLoop.main.add(timer!, forMode: .common)
        let workspace = NSWorkspace.shared.notificationCenter
        for name in [NSWorkspace.didActivateApplicationNotification,
                     NSWorkspace.didHideApplicationNotification,
                     NSWorkspace.didUnhideApplicationNotification,
                     NSWorkspace.activeSpaceDidChangeNotification] {
            observers.append(workspace.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                self?.hide()
                self?.refresh()
            })
        }
        observers.append(NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
        ) { [weak self] _ in
            self?.hide()
            self?.refresh()
        })
    }

    private func consume(_ data: Data) {
        guard !finishing else { return }
        guard !data.isEmpty else { finish(code: 0); return }
        input.append(data)
        while let newline = input.firstIndex(of: 10) {
            let line = input.prefix(upTo: newline)
            guard line.count <= lineLimit else { fail("Preview indicator snapshot exceeds channel limit"); return }
            input.removeSubrange(...newline)
            do {
                let next = try JSONDecoder().decode(IndicatorSnapshot.self, from: line)
                try next.validate(previous: snapshot)
                let observed = try validateIndicatorTarget(next.target, in: readIndicatorWindows(onScreenOnly: false))
                if snapshot == nil { try watchProcesses(next) }
                if snapshot?.target != next.target { hide() }
                snapshot = next
                observedTargetValid = observed != nil
                changeLabel.stringValue = "change: " + next.changeName
                changeLabel.toolTip = changeLabel.stringValue
                refresh()
                guard !finishing else { return }
                emit(["version": 1, "ready": true, "windowId": next.target.windowId])
            } catch { fail(String(describing: error)); return }
        }
        if input.count > lineLimit { fail("Preview indicator snapshot exceeds channel limit") }
    }

    private func watchProcesses(_ next: IndicatorSnapshot) throws {
        for pid in Set(next.watchPids + [next.target.pid]) {
            guard pid != getpid(), kill(pid, 0) == 0 else {
                throw IndicatorError("Preview indicator watched process is unavailable")
            }
            let source = DispatchSource.makeProcessSource(identifier: pid, eventMask: [.exit, .exec], queue: .main)
            source.setEventHandler { [weak self] in self?.fail("Preview indicator bound process exited or changed generation") }
            source.activate()
            processSources.append(source)
            guard kill(pid, 0) == 0 else {
                throw IndicatorError("Preview indicator watched process exited during initialization")
            }
        }
    }

    @objc private func toggleDetails() {
        detailsOpen.toggle()
        refresh()
    }

    @objc private func closeDetails() {
        detailsOpen = false
        detail.orderOut(nil)
    }

    private var ownPanels: Set<UInt32> {
        Set([badge, detail].compactMap { $0.windowNumber > 0 ? UInt32($0.windowNumber) : nil })
    }

    private func refresh() {
        guard !finishing, let snapshot else { return }
        do {
            // Existence and visibility are deliberately separate. A minimized or
            // hidden WindowServer object remains bound and can become visible again.
            guard observedTargetValid else { hide(); return }
            guard let target = try validateIndicatorTarget(snapshot.target, in: readIndicatorWindows(onScreenOnly: false)) else {
                // A closed dialog must permit a fresh observation of its parent.
                // Even a reused ID stays hidden until Host supplies a new snapshot.
                observedTargetValid = false
                hide()
                return
            }
            let windows = try readIndicatorWindows(onScreenOnly: true)
            let height = CGDisplayBounds(CGMainDisplayID()).height
            let screens = NSScreen.screens.map { IndicatorGeometry.appKitRect($0.frame, mainDisplayHeight: height) }
            guard target.onScreen, target.alpha > 0,
                  let geometry = IndicatorGeometry.make(target: target.bounds, screens: screens),
                  indicatorIsUnobscured(target: snapshot.target, region: geometry.badge,
                                        windows: windows, ownPanels: ownPanels) else { hide(); return }
            position(badge, at: geometry.badge, height: height)
            showIfNeeded(badge, target: snapshot.target, windows: windows)
            if detailsOpen && geometry.permitsDetail(target: target.bounds, screens: screens)
                && indicatorIsUnobscured(target: snapshot.target, region: geometry.detail,
                                        windows: windows, ownPanels: ownPanels) {
                position(detail, at: geometry.detail, height: height)
                showIfNeeded(detail, target: snapshot.target, windows: windows)
            } else {
                detail.orderOut(nil)
                detailsOpen = false
            }
        } catch { fail(String(describing: error)) }
    }

    private func position(_ panel: NSPanel, at rect: CGRect, height: CGFloat) {
        let frame = IndicatorGeometry.appKitRect(rect, mainDisplayHeight: height)
        if panel.frame != frame { panel.setFrame(frame, display: true) }
    }

    private func showIfNeeded(_ panel: NSPanel, target: IndicatorTarget, windows: [IndicatorWindow]) {
        let ownIndex = windows.firstIndex { $0.id == UInt32(panel.windowNumber) }
        let targetIndex = windows.firstIndex { $0.id == target.windowId }!
        if !panel.isVisible || ownIndex == nil || ownIndex! > targetIndex {
            // Apple's cooperating-app ordering API preserves key/main focus.
            // The ordinary level permits other apps to occlude this projection.
            // Never invoke it without the just-observed region visibility guard.
            panel.orderFrontRegardless()
        }
    }

    private func hide() {
        badge.orderOut(nil)
        detail.orderOut(nil)
        detailsOpen = false
    }

    private func emit(_ value: [String: Any]) {
        do {
            var data = try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
            data.append(10)
            try FileHandle.standardOutput.write(contentsOf: data)
        } catch { finish(code: 1) }
    }

    private func fail(_ message: String) {
        guard !finishing else { return }
        hide()
        emit(["version": 1, "ready": false, "error": message])
        finish(code: 1)
    }

    private func finish(code: Int32) {
        guard !finishing else { return }
        finishing = true
        hide()
        timer?.invalidate()
        FileHandle.standardInput.readabilityHandler = nil
        for source in processSources { source.cancel() }
        exit(code)
    }
}

private final class IndicatorBootstrap: NSObject, NSApplicationDelegate {
    let icon: NSImage
    var controller: IndicatorApplication?
    init(icon: NSImage) { self.icon = icon }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // finishLaunching activates eligible apps. Keep activation prohibited for
        // that entire call, then permit only nonactivating panels in the event loop.
        DispatchQueue.main.async {
            NSApp.setActivationPolicy(.accessory)
            let controller = IndicatorApplication(icon: self.icon)
            self.controller = controller
            controller.start()
        }
    }
}

@main
private struct PreviewAgentIndicator {
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.prohibited)
        let iconPath = URL(fileURLWithPath: CommandLine.arguments[0]).standardizedFileURL
            .deletingLastPathComponent().appendingPathComponent("sdable-icon.png")
        guard let icon = NSImage(contentsOf: iconPath) else {
            let result = ["version": 1, "ready": false, "error": "Preview indicator Sdable icon is unavailable"] as [String: Any]
            if var data = try? JSONSerialization.data(withJSONObject: result) {
                data.append(10)
                FileHandle.standardOutput.write(data)
            }
            exit(1)
        }
        let delegate = IndicatorBootstrap(icon: icon)
        app.delegate = delegate
        withExtendedLifetime(delegate) { app.run() }
    }
}
