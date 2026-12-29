import AppKit

// Explicit native integration fixture; never run by the headless test plan.
guard CommandLine.arguments.count >= 2 else { exit(2) }
let receipt = URL(fileURLWithPath: CommandLine.arguments[1])
let formOnly = CommandLine.arguments.dropFirst(2).contains("--form")
let previousApplication = NSWorkspace.shared.frontmostApplication
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 300, y: 250, width: 700, height: 500),
    styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
window.title = "Sdable Preview Directory Fixture"
let result = NSTextField(labelWithString: "Awaiting directory selection")
result.frame = NSRect(x: 20, y: 220, width: 650, height: 60)
window.contentView?.addSubview(result)
final class FormController: NSObject {
    let field = NSTextField(frame: NSRect(x: 20, y: 360, width: 580, height: 32))
    let receipt: URL
    let result: NSTextField
    init(receipt: URL, result: NSTextField) { self.receipt = receipt; self.result = result }
    @objc func submit(_ sender: Any?) {
        let data = try! JSONSerialization.data(withJSONObject: ["submitted": field.stringValue])
        try! data.write(to: receipt, options: .atomic)
        result.stringValue = "Submitted: \(field.stringValue)"
    }
}
let form = FormController(receipt: receipt, result: result)
if formOnly {
    form.field.setAccessibilityLabel("Validation text")
    window.contentView?.addSubview(form.field)
    let submit = NSButton(title: "Submit validation", target: form, action: #selector(FormController.submit(_:)))
    submit.frame = NSRect(x: 20, y: 310, width: 180, height: 32)
    window.contentView?.addSubview(submit)
    window.initialFirstResponder = form.field
}
var inputEvents: [[String: Any]] = []
let inputMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp, .leftMouseDown, .rightMouseDown]) { event in
    var record: [String: Any] = ["type": event.type.rawValue, "flags": event.modifierFlags.intersection([.control, .command, .shift, .option]).rawValue]
    if event.type == .keyDown || event.type == .keyUp {
        record["keyCode"] = event.keyCode
        record["characters"] = event.charactersIgnoringModifiers ?? ""
        record["windowId"] = event.windowNumber
    }
    inputEvents.append(record)
    if let data = try? JSONSerialization.data(withJSONObject: inputEvents) {
        try? data.write(to: URL(fileURLWithPath: receipt.path + ".input.json"), options: .atomic)
    }
    return event
}
let notifications = NotificationCenter.default
var launchObserver: NSObjectProtocol?
var readyObserver: NSObjectProtocol?
launchObserver = notifications.addObserver(forName: NSApplication.didFinishLaunchingNotification, object: app, queue: .main) { _ in
    if let observer = launchObserver { notifications.removeObserver(observer); launchObserver = nil }
    if formOnly {
        readyObserver = notifications.addObserver(forName: NSWindow.didBecomeKeyNotification, object: window, queue: .main) { _ in
            if let observer = readyObserver { notifications.removeObserver(observer); readyObserver = nil }
            DispatchQueue.main.async { previousApplication?.activate(options: []) }
        }
    }
    window.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
    if formOnly { return }
    let panel = NSOpenPanel()
    panel.directoryURL = receipt.deletingLastPathComponent()
    panel.canChooseDirectories = true
    panel.canChooseFiles = false
    readyObserver = notifications.addObserver(forName: NSWindow.didBecomeKeyNotification, object: panel, queue: .main) { _ in
        let data = try! JSONSerialization.data(withJSONObject: ["windowId": panel.windowNumber])
        try! data.write(to: URL(fileURLWithPath: receipt.path + ".ready.json"), options: .atomic)
        if let observer = readyObserver { notifications.removeObserver(observer); readyObserver = nil }
        DispatchQueue.main.async { previousApplication?.activate(options: []) }
    }
    panel.beginSheetModal(for: window) { response in
        if let observer = readyObserver { notifications.removeObserver(observer); readyObserver = nil }
        let path = response == .OK ? panel.url?.path : nil
        result.stringValue = path.map { "Selected: \($0)" } ?? "Cancelled"
        let data = try! JSONSerialization.data(withJSONObject: ["selected": path ?? "", "confirmed": response == .OK])
        try! data.write(to: receipt, options: .atomic)
    }
}
signal(SIGUSR1, SIG_IGN)
signal(SIGUSR2, SIG_IGN)
let hideSignal = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
hideSignal.setEventHandler { window.orderOut(nil) }
hideSignal.resume()
let showSignal = DispatchSource.makeSignalSource(signal: SIGUSR2, queue: .main)
showSignal.setEventHandler { window.orderFront(nil) }
showSignal.resume()
signal(SIGALRM, SIG_IGN)
let interruptSignal = DispatchSource.makeSignalSource(signal: SIGALRM, queue: .main)
interruptSignal.setEventHandler { previousApplication?.activate(options: []) }
interruptSignal.resume()
app.run()
