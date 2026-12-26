// Blood Browser.app — native window for the Blood Browser engine.
// Pure AppKit, no WebView: the page you see is the engine's own rendered
// pixels in an NSImageView; every control is a native control talking to
// the bundled blood-gui service on 127.0.0.1:18731.
// Cyberpunk 2077 styling: Night City yellow on black, clipped corners,
// hazard stripes, cyan readouts, red accents.

import AppKit
import Foundation

// MARK: - Palette
let CP_YELLOW = NSColor(calibratedRed: 0.988, green: 0.925, blue: 0.039, alpha: 1) // #FCEE0A
let CP_CYAN   = NSColor(calibratedRed: 0.0,   green: 0.941, blue: 1.0,   alpha: 1) // #00F0FF
let CP_RED    = NSColor(calibratedRed: 1.0,   green: 0.0,   blue: 0.235, alpha: 1) // #FF003C
let CP_BG     = NSColor(calibratedRed: 0.039, green: 0.039, blue: 0.047, alpha: 1) // #0A0A0C
let CP_PANEL  = NSColor(calibratedRed: 0.07,  green: 0.07,  blue: 0.08,  alpha: 1)
let CP_LINE   = NSColor(calibratedRed: 0.16,  green: 0.16,  blue: 0.18,  alpha: 1)

let API = "http://127.0.0.1:18731"

// MARK: - Clipped cyberpunk button
final class CPButton: NSButton {
    var fill: NSColor = CP_YELLOW
    var titleColor: NSColor = .black
    override func draw(_ dirtyRect: NSRect) {
        if bounds.width < 4 || bounds.height < 4 { return }
        let r = bounds.insetBy(dx: 1, dy: 1)
        let cut: CGFloat = 12
        let path = NSBezierPath()
        path.move(to: NSPoint(x: r.minX, y: r.minY))
        path.line(to: NSPoint(x: r.maxX - cut, y: r.minY))
        path.line(to: NSPoint(x: r.maxX, y: r.minY + cut))
        path.line(to: NSPoint(x: r.maxX, y: r.maxY))
        path.line(to: NSPoint(x: r.minX, y: r.maxY))
        path.close()
        (isEnabled ? fill : CP_LINE).setFill()
        path.fill()
        CP_BG.setStroke()
        path.lineWidth = 1
        path.stroke()
        NSGraphicsContext.saveGraphicsState()
        path.addClip()
        var title = self.title.uppercased()
        let font = NSFont.systemFont(ofSize: 13, weight: .heavy)
        let attrs: [NSAttributedString.Key: Any] = [
            .font: font, .foregroundColor: isEnabled ? titleColor : NSColor.gray,
            .kern: 1.2,
        ]
        // Truncate with an ellipsis when the title outgrows the button,
        // instead of center-clipping into unreadable middles.
        if title.size(withAttributes: attrs).width > bounds.width - 14 {
            while title.count > 4 && (title + "…").size(withAttributes: attrs).width > bounds.width - 14 {
                title = String(title.dropLast())
            }
            title += "…"
        }
        let size = title.size(withAttributes: attrs)
        let p = NSPoint(x: (bounds.width - size.width) / 2, y: (bounds.height - size.height) / 2)
        title.draw(at: p, withAttributes: attrs)
        NSGraphicsContext.restoreGraphicsState()
    }
}

// MARK: - Hazard stripe bar
final class HazardView: NSView {
    override func draw(_ dirtyRect: NSRect) {
        CP_YELLOW.setFill()
        bounds.fill()
        NSColor.black.setFill()
        let w: CGFloat = 14
        var x: CGFloat = -bounds.height
        while x < bounds.width + bounds.height {
            let path = NSBezierPath()
            path.move(to: NSPoint(x: x, y: 0))
            path.line(to: NSPoint(x: x + w / 2, y: 0))
            path.line(to: NSPoint(x: x + w / 2 + bounds.height, y: bounds.height))
            path.line(to: NSPoint(x: x + bounds.height, y: bounds.height))
            path.close()
            path.fill()
            x += w
        }
    }
}

// MARK: - Corner-bracket frame around the page image
final class FrameView: NSView {
    override func draw(_ dirtyRect: NSRect) {
        CP_LINE.setStroke()
        NSBezierPath(rect: bounds.insetBy(dx: 0.5, dy: 0.5)).stroke()
        CP_YELLOW.setStroke()
        let L: CGFloat = 22, T: CGFloat = 3
        let b = bounds.insetBy(dx: 1, dy: 1)
        let corners: [(NSPoint, CGFloat, CGFloat)] = [
            (NSPoint(x: b.minX, y: b.minY), 1, 1),
            (NSPoint(x: b.maxX, y: b.minY), -1, 1),
            (NSPoint(x: b.minX, y: b.maxY), 1, -1),
            (NSPoint(x: b.maxX, y: b.maxY), -1, -1),
        ]
        for (o, sx, sy) in corners {
            let p = NSBezierPath()
            p.lineWidth = T
            p.move(to: NSPoint(x: o.x + L * sx, y: o.y))
            p.line(to: o)
            p.line(to: NSPoint(x: o.x, y: o.y + L * sy))
            p.stroke()
        }
    }
}

// MARK: - Clickable page image
final class PageImageView: NSImageView {
    var onClick: ((Int, Int) -> Void)?
    var onKeyDown: ((NSEvent) -> Void)?
    override var acceptsFirstResponder: Bool { true }
    override func keyDown(with event: NSEvent) {
        if let cb = onKeyDown { cb(event) } else { super.keyDown(with: event) }
    }
    override func mouseDown(with event: NSEvent) {
        guard let img = image else { return }
        let p = convert(event.locationInWindow, from: nil)
        let iw = img.size.width, ih = img.size.height
        let scale = min(bounds.width / iw, bounds.height / ih)
        let w = iw * scale, h = ih * scale
        let rect = NSRect(x: (bounds.width - w) / 2, y: (bounds.height - h) / 2, width: w, height: h)
        guard rect.contains(p) else { return }
        let rx = (p.x - rect.minX) / rect.width
        let ryTop = 1.0 - (p.y - rect.minY) / rect.height
        onClick?(Int(rx * iw), Int(ryTop * ih))
    }
}

func dbg(_ msg: String) {
    let line = "\(Date()) \(msg)\n"
    if let h = FileHandle(forWritingAtPath: "/tmp/bloodapp.log") {
        h.seekToEndOfFile(); h.write(line.data(using: .utf8)!); h.closeFile()
    } else {
        FileManager.default.createFile(atPath: "/tmp/bloodapp.log", contents: line.data(using: .utf8))
    }
}

final class FlippedView: NSView { override var isFlipped: Bool { true } }

// MARK: - App
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    var window: NSWindow!
    var urlField: NSTextField!
    var statusLabel: NSTextField!
    var imageView: PageImageView!
    var frameView: FrameView!
    var textScroll: NSScrollView!
    var textView: NSTextView!
    var backBtn: CPButton!, fwdBtn: CPButton!
    var busy = false
    var activeSel: String?
    var showingText = false
    var typeBuffer = ""
    var flushTimer: Timer?
    var tabsBar: NSView!
    var tabChips: [CPButton] = []
    var tabsSig = ""
    var starBtn: CPButton!
    var bookmarksBar: NSView!
    var bookmarkChips: [CPButton] = []
    var bookmarksSig = ""
    var bookmarkList: [[String: Any]] = []
    var historyPanel: NSScrollView!
    var historyContent: FlippedView!
    var lastHistory: [[String: Any]] = []
    var showingHistory = false
    var findBar: NSView!
    var findField: NSTextField!
    var findLabel: NSTextField!
    var findOpen = false

    func applicationDidFinishLaunching(_ note: Notification) {
        dbg("didFinishLaunching")
        buildWindow()
        dbg("buildWindow done")
        startServiceThenLoad()
    }
    func applicationWillTerminate(_ note: Notification) { dbg("willTerminate") }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    // ---------- window ----------
    func buildWindow() {
        let rect = NSRect(x: 0, y: 0, width: 1360, height: 900)
        window = NSWindow(contentRect: rect,
                          styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
        window.title = "BLOOD BROWSER // NIGHT CITY"
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = CP_BG
        window.minSize = NSSize(width: 920, height: 620)
        window.delegate = self
        window.center()
        let root = NSView()
        root.wantsLayer = true
        root.layer?.backgroundColor = CP_BG.cgColor
        window.contentView = root

        func button(_ title: String, fill: NSColor = CP_YELLOW, fg: NSColor = .black) -> CPButton {
            let b = CPButton()
            b.title = title
            b.fill = fill; b.titleColor = fg
            b.isBordered = false
            b.target = self; b.action = nil
            root.addSubview(b)
            return b
        }
        func field(placeholder: String) -> NSTextField {
            let f = NSTextField()
            f.placeholderString = placeholder
            f.wantsLayer = true
            f.layer?.backgroundColor = CP_PANEL.cgColor
            f.layer?.borderWidth = 1
            f.layer?.borderColor = CP_YELLOW.cgColor
            f.textColor = .white
            f.font = NSFont.monospacedSystemFont(ofSize: 13, weight: .regular)
            f.focusRingType = .none
            root.addSubview(f)
            return f
        }

        backBtn = button("◀ Back"); backBtn.action = #selector(goBack)
        backBtn.identifier = NSUserInterfaceItemIdentifier("back")
        fwdBtn = button("Fwd ▶"); fwdBtn.action = #selector(goFwd)
        fwdBtn.identifier = NSUserInterfaceItemIdentifier("fwd")
        let reloadBtn = button("Reload", fill: CP_PANEL, fg: CP_CYAN); reloadBtn.action = #selector(doReload)
        reloadBtn.identifier = NSUserInterfaceItemIdentifier("reload")
        urlField = field(placeholder: "enter address, choom")
        urlField.target = self; urlField.action = #selector(goURL)
        let goBtn = button("Go ▶", fill: CP_RED, fg: .white); goBtn.action = #selector(goURL)
        goBtn.identifier = NSUserInterfaceItemIdentifier("go")
        starBtn = button("☆", fill: CP_PANEL, fg: CP_YELLOW); starBtn.action = #selector(toggleBookmark)
        starBtn.identifier = NSUserInterfaceItemIdentifier("star")

        let hazard = HazardView()
        root.addSubview(hazard)
        hazard.identifier = NSUserInterfaceItemIdentifier("hazard")

        tabsBar = NSView()
        root.addSubview(tabsBar)
        bookmarksBar = NSView()
        root.addSubview(bookmarksBar)
        findBar = NSView()
        findBar.isHidden = true
        root.addSubview(findBar)
        buildMenu()

        statusLabel = NSTextField(labelWithString: "BOOTING ENGINE…")
        statusLabel.textColor = CP_CYAN
        statusLabel.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .medium)
        root.addSubview(statusLabel)

        frameView = FrameView()
        root.addSubview(frameView)
        imageView = PageImageView()
        imageView.imageScaling = .scaleProportionallyUpOrDown
        imageView.onClick = { [weak self] x, y in
            self?.flushBuffer()
            self?.sendAction(["kind": "click_xy", "x": x, "y": y])
        }
        imageView.onKeyDown = { [weak self] ev in self?.pageKeyDown(ev) }
        frameView.addSubview(imageView)

        historyPanel = NSScrollView()
        historyPanel.hasVerticalScroller = true
        historyPanel.wantsLayer = true
        historyPanel.layer?.backgroundColor = CP_PANEL.cgColor
        historyContent = FlippedView()
        historyPanel.documentView = historyContent
        historyPanel.isHidden = true

        textScroll = NSScrollView()
        textScroll.hasVerticalScroller = true
        textScroll.wantsLayer = true
        textScroll.layer?.backgroundColor = CP_PANEL.cgColor
        textView = NSTextView()
        textView.backgroundColor = CP_PANEL
        textView.textColor = CP_CYAN
        textView.font = NSFont.monospacedSystemFont(ofSize: 13, weight: .regular)
        textView.isEditable = false
        textScroll.documentView = textView
        textScroll.isHidden = true
        frameView.addSubview(textScroll)
        frameView.addSubview(historyPanel)

        let upBtn = button("▲"); upBtn.action = #selector(scrollUp)
        upBtn.identifier = NSUserInterfaceItemIdentifier("up")
        let downBtn = button("▼"); downBtn.action = #selector(scrollDown)
        downBtn.identifier = NSUserInterfaceItemIdentifier("down")
        let textBtn = button("Text", fill: CP_PANEL, fg: CP_CYAN); textBtn.action = #selector(toggleText)
        textBtn.identifier = NSUserInterfaceItemIdentifier("text")

        findField = field(placeholder: "find in page")
        findField.target = self; findField.action = #selector(doFind)
        findBar.addSubview(findField)
        findLabel = NSTextField(labelWithString: "")
        findLabel.textColor = CP_CYAN
        findLabel.font = NSFont.monospacedSystemFont(ofSize: 12, weight: .medium)
        findBar.addSubview(findLabel)
        let prevB = CPButton(); prevB.title = "▲ Prev"; prevB.fill = CP_PANEL; prevB.titleColor = CP_CYAN; prevB.isBordered = false
        prevB.target = self; prevB.action = #selector(findPrev); prevB.identifier = NSUserInterfaceItemIdentifier("findprev")
        findBar.addSubview(prevB)
        let nextB = CPButton(); nextB.title = "▼ Next"; nextB.fill = CP_YELLOW; nextB.titleColor = .black; nextB.isBordered = false
        nextB.target = self; nextB.action = #selector(findNext); nextB.identifier = NSUserInterfaceItemIdentifier("findnext")
        findBar.addSubview(nextB)
        let closeB = CPButton(); closeB.title = "✕"; closeB.fill = CP_PANEL; closeB.titleColor = CP_RED; closeB.isBordered = false
        closeB.target = self; closeB.action = #selector(closeFind); closeB.identifier = NSUserInterfaceItemIdentifier("findclose")
        findBar.addSubview(closeB)

        layout()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func layout() {
        guard let root = window.contentView else { return }
        let W = root.bounds.width, H = root.bounds.height
        let M: CGFloat = 12, barH: CGFloat = 44
        func find(_ id: String) -> NSView? { root.subviews.first { $0.identifier?.rawValue == id } }
        let top = H - M - barH
        backBtn.frame = NSRect(x: M, y: top, width: 96, height: barH)
        fwdBtn.frame = NSRect(x: M + 104, y: top, width: 88, height: barH)
        find("reload")?.frame = NSRect(x: M + 200, y: top, width: 96, height: barH)
        let goW: CGFloat = 104, starW: CGFloat = 48
        urlField.frame = NSRect(x: M + 304, y: top, width: W - (M + 304) - goW - 8 - starW - 8 - M, height: barH)
        find("star")?.frame = NSRect(x: W - M - goW - 8 - starW, y: top, width: starW, height: barH)
        find("go")?.frame = NSRect(x: W - M - goW, y: top, width: goW, height: barH)
        find("hazard")?.frame = NSRect(x: 0, y: top - 14, width: W, height: 6)
        statusLabel.frame = NSRect(x: M, y: top - 38, width: W - 2 * M, height: 18)
        tabsBar.frame = NSRect(x: M, y: top - 78, width: W - 2 * M, height: 32)
        layoutTabs()
        bookmarksBar.frame = NSRect(x: M, y: top - 114, width: W - 2 * M, height: 28)
        layoutBookmarks()
        let findH: CGFloat = findOpen ? 40 : 0
        if findOpen {
            findBar.frame = NSRect(x: M, y: top - 114 - findH, width: W - 2 * M, height: 32)
            findField.frame = NSRect(x: 0, y: 0, width: 280, height: 32)
            findLabel.frame = NSRect(x: 288, y: 7, width: 90, height: 18)
            findBar.subviews.first { $0.identifier?.rawValue == "findprev" }?.frame = NSRect(x: 384, y: 0, width: 92, height: 32)
            findBar.subviews.first { $0.identifier?.rawValue == "findnext" }?.frame = NSRect(x: 484, y: 0, width: 92, height: 32)
            findBar.subviews.first { $0.identifier?.rawValue == "findclose" }?.frame = NSRect(x: 584, y: 0, width: 44, height: 32)
        }
        let frameY = M + 8
        frameView.frame = NSRect(x: M, y: frameY, width: W - 2 * M, height: top - 122 - findH - frameY)
        imageView.frame = frameView.bounds.insetBy(dx: 6, dy: 6)
        textScroll.frame = frameView.bounds.insetBy(dx: 6, dy: 6)
        historyPanel.frame = frameView.bounds.insetBy(dx: 6, dy: 6)
        layoutHistory()
        let tabRowY = top - 78
        find("text")?.frame = NSRect(x: W - M - 88, y: tabRowY, width: 88, height: 32)
        find("down")?.frame = NSRect(x: W - M - 88 - 8 - 52, y: tabRowY, width: 52, height: 32)
        find("up")?.frame = NSRect(x: W - M - 88 - 8 - 52 - 8 - 52, y: tabRowY, width: 52, height: 32)
    }

    func windowDidResize(_ notification: Notification) { layout() }

    // ---------- service ----------
    func startServiceThenLoad() {
        dbg("startServiceThenLoad")
        NSSetUncaughtExceptionHandler { ex in dbg("EXCEPTION: \(ex.name.rawValue) \(ex.reason ?? "-")") }
        apiGetState { [weak self] ok in
            dbg("first state check ok=\(ok)")
            guard let self = self else { return }
            if ok {
                self.refresh()
                return
            }
            // spawn the bundled service binary from Resources
            if let res = Bundle.main.resourcePath {
                let bin = res + "/blood-gui"
                if FileManager.default.fileExists(atPath: bin) {
                    let p = Process()
                    p.executableURL = URL(fileURLWithPath: bin)
                    p.standardOutput = FileHandle.nullDevice
                    p.standardError = FileHandle.nullDevice
                    try? p.run()
                }
            }
            var tries = 0
            func poll() {
                tries += 1
                self.apiGetState { ok2 in
                    if ok2 { self.refresh() }
                    else if tries < 40 { DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { poll() } }
                    else { self.setStatus("ENGINE DID NOT START — CHECK blood-gui", error: true) }
                }
            }
            poll()
        }
    }

    // ---------- networking ----------
    func request(path: String, body: [String: Any]?, done: @escaping ([String: Any]?) -> Void) {
        guard let url = URL(string: API + path) else { done(nil); return }
        var req = URLRequest(url: url)
        if let body = body {
            req.httpMethod = "POST"
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        req.timeoutInterval = 60
        dbg("request \(path)")
        URLSession.shared.dataTask(with: req) { data, _, _ in
            dbg("response \(path) bytes=\(data?.count ?? -1)")
            var dict: [String: Any]? = nil
            if let data = data, let j = try? JSONSerialization.jsonObject(with: data) as? [String: Any] { dict = j }
            DispatchQueue.main.async { done(dict) }
        }.resume()
    }

    func apiGetState(done: @escaping (Bool) -> Void) {
        request(path: "/api/state", body: nil) { [weak self] d in
            guard let d = d else { done(false); return }
            self?.applyState(d)
            done(true)
        }
    }

    func refresh() {
        apiGetState { [weak self] ok in
            if ok, let self = self, (self.urlField.stringValue.isEmpty) {
                self.post(path: "/api/go", body: ["url": "https://blood-lang.org"])
            }
        }
    }

    func post(path: String, body: [String: Any]) {
        dbg("post \(path)")
        if busy { return }
        busy = true
        setStatus("RENDERING…", error: false)
        request(path: path, body: body) { [weak self] d in
            self?.busy = false
            if let d = d { self?.applyState(d) } else { self?.setStatus("NO ANSWER FROM ENGINE", error: true) }
        }
    }

    func applyState(_ d: [String: Any]) {
        dbg("applyState url=\(d["url"] as? String ?? "?")")
        let url = d["url"] as? String ?? ""
        let title = d["title"] as? String ?? ""
        let ms = (d["ms"] as? NSNumber)?.intValue ?? 0
        let err = d["error"] as? String ?? ""
        activeSel = d["active"] as? String
        let isBmk = (d["bookmarked"] as? Bool) ?? false
        starBtn.title = isBmk ? "★" : "☆"
        starBtn.needsDisplay = true
        if let bmks = d["bookmarks"] as? [[String: Any]] { updateBookmarks(bmks) }
        if let f = d["find"] as? [String: Any] {
            let count = (f["count"] as? NSNumber)?.intValue ?? 0
            let idx = (f["index"] as? NSNumber)?.intValue ?? -1
            findLabel.stringValue = count > 0 ? "\(idx + 1) / \(count)" : "0 / 0"
        }
        if let hist = d["history"] as? [[String: Any]] {
            lastHistory = hist
            if showingHistory { buildHistoryRows() }
        }
        if let tabs = d["tabs"] as? [[String: Any]] {
            let active = (d["activeTab"] as? NSNumber)?.intValue ?? 0
            updateTabs(tabs, active: active)
        }
        backBtn.isEnabled = (d["canBack"] as? Bool) ?? false
        fwdBtn.isEnabled = (d["canFwd"] as? Bool) ?? false
        backBtn.needsDisplay = true; fwdBtn.needsDisplay = true
        if !url.isEmpty && window.firstResponder !== urlField {
            urlField.stringValue = url
        }
        textView.string = d["text"] as? String ?? ""
        if !err.isEmpty { setStatus("⚠ " + err, error: true) }
        else if !url.isEmpty {
            if let sel = activeSel {
                setStatus("⌨ TYPING LIVE INTO \(sel) — ESC TO STOP  ·  \(ms) ms", error: false)
            } else {
                setStatus("\(title)  ·  \(url)  ·  \(ms) ms", error: false)
            }
        }
        if activeSel != nil {
            let fr = window.firstResponder
            if fr !== urlField && fr !== findField {
                window.makeFirstResponder(imageView)
            }
        }
        if (d["hasShot"] as? Bool) ?? false {
            guard let u = URL(string: API + "/shot.png?t=\(Date().timeIntervalSince1970)") else { return }
            URLSession.shared.dataTask(with: u) { [weak self] data, _, _ in
                if let data = data, let img = NSImage(data: data) {
                    DispatchQueue.main.async { self?.imageView.image = img }
                }
            }.resume()
        }
    }

    func setStatus(_ s: String, error: Bool) {
        statusLabel.stringValue = s
        statusLabel.textColor = error ? CP_RED : CP_CYAN
    }

    // ---------- tabs ----------
    func updateTabs(_ tabs: [[String: Any]], active: Int) {
        currentActiveTab = active
        let sig = tabs.map { ($0["title"] as? String ?? "") }.joined(separator: "|") + "#\(active)#\(tabs.count)"
        if sig == tabsSig { return }
        tabsSig = sig
        for c in tabChips { c.removeFromSuperview() }
        tabChips = []
        for (i, t) in tabs.enumerated() {
            let chip = CPButton()
            var title = (t["title"] as? String ?? "New Tab")
            if title.isEmpty { title = "New Tab" }
            if title.count > 26 { title = String(title.prefix(25)) + "…" }
            chip.title = title
            if i == active { chip.fill = CP_YELLOW; chip.titleColor = .black }
            else { chip.fill = CP_PANEL; chip.titleColor = CP_CYAN }
            chip.isBordered = false
            chip.tag = i
            chip.target = self
            chip.action = #selector(tabChipClicked(_:))
            tabsBar.addSubview(chip)
            tabChips.append(chip)
        }
        let plus = CPButton()
        plus.title = "+"
        plus.fill = CP_RED; plus.titleColor = .white
        plus.isBordered = false
        plus.target = self; plus.action = #selector(newTab)
        tabsBar.addSubview(plus)
        tabChips.append(plus)
        let close = CPButton()
        close.title = "✕ Tab"
        close.fill = CP_PANEL; close.titleColor = CP_RED
        close.isBordered = false
        close.target = self; close.action = #selector(closeActiveTab)
        tabsBar.addSubview(close)
        tabChips.append(close)
        layoutTabs()
    }

    func layoutTabs() {
        guard let bar = tabsBar, !tabChips.isEmpty else { return }
        let W = bar.bounds.width
        let plusW: CGFloat = 44, closeW: CGFloat = 76, gap: CGFloat = 6
        let n = tabChips.count - 2
        if n <= 0 { return }
        let avail = W - plusW - closeW - 220 - gap * CGFloat(n + 1)
        let chipW = max(90, min(210, avail / CGFloat(n)))
        var x: CGFloat = 0
        for (i, chip) in tabChips.enumerated() {
            if i < n {
                chip.frame = NSRect(x: x, y: 0, width: chipW, height: 32)
                x += chipW + gap
            } else if i == n {
                chip.frame = NSRect(x: x, y: 0, width: plusW, height: 32)
                x += plusW + gap
            } else {
                chip.frame = NSRect(x: x, y: 0, width: closeW, height: 32)
            }
        }
    }

    @objc func tabChipClicked(_ sender: CPButton) {
        flushBuffer()
        post(path: "/api/tab/switch", body: ["index": sender.tag])
    }
    @objc func newTab() {
        flushBuffer()
        post(path: "/api/tab/new", body: [:])
        window.makeFirstResponder(urlField)
        urlField.stringValue = ""
    }
    @objc func closeActiveTab() {
        flushBuffer()
        post(path: "/api/tab/close", body: ["index": currentActiveTab])
    }
    var currentActiveTab = 0

    // ---------- bookmarks ----------
    func updateBookmarks(_ bmks: [[String: Any]]) {
        bookmarkList = bmks
        let sig = bmks.map { ($0["url"] as? String ?? "") }.joined(separator: "|")
        if sig == bookmarksSig { return }
        bookmarksSig = sig
        for c in bookmarkChips { c.removeFromSuperview() }
        bookmarkChips = []
        for (i, b) in bmks.enumerated() {
            let chip = CPButton()
            var title = (b["title"] as? String ?? "Bookmark")
            if title.count > 22 { title = String(title.prefix(21)) + "…" }
            chip.title = "★ " + title
            chip.fill = CP_PANEL; chip.titleColor = CP_YELLOW
            chip.isBordered = false
            chip.tag = i
            chip.target = self
            chip.action = #selector(bookmarkClicked(_:))
            bookmarksBar.addSubview(chip)
            bookmarkChips.append(chip)
        }
        layoutBookmarks()
    }
    func layoutBookmarks() {
        guard let bar = bookmarksBar else { return }
        var x: CGFloat = 0
        for chip in bookmarkChips {
            let w = min(240, 30 + CGFloat(chip.title.count) * 8)
            chip.frame = NSRect(x: x, y: 0, width: w, height: 28)
            x += w + 6
            if x > bar.bounds.width - 100 { break }
        }
    }
    @objc func bookmarkClicked(_ sender: CPButton) {
        guard sender.tag < bookmarkList.count, let url = bookmarkList[sender.tag]["url"] as? String else { return }
        flushBuffer()
        post(path: "/api/go", body: ["url": url])
    }
    @objc func toggleBookmark() {
        if starBtn.title == "★" {
            post(path: "/api/bookmarks/remove", body: ["url": urlField.stringValue])
        } else {
            post(path: "/api/bookmarks/add", body: [:])
        }
    }

    // ---------- history ----------
    @objc func toggleHistory() {
        showingHistory = !showingHistory
        historyPanel.isHidden = !showingHistory
        if showingHistory {
            imageView.isHidden = true
            textScroll.isHidden = true
            buildHistoryRows()
        } else {
            imageView.isHidden = showingText
            textScroll.isHidden = !showingText
        }
    }
    func buildHistoryRows() {
        for v in historyContent.subviews { v.removeFromSuperview() }
        let w = historyPanel.frame.width - 16
        var y: CGFloat = 6
        for (i, h) in lastHistory.enumerated() {
            let title = (h["title"] as? String ?? "")
            let url = (h["url"] as? String ?? "")
            let b = NSButton()
            b.isBordered = false
            b.alignment = .left
            b.tag = i
            b.target = self
            b.action = #selector(historyClicked(_:))
            let label = title.isEmpty ? url : title + "  —  " + url
            b.attributedTitle = NSAttributedString(string: label, attributes: [
                .foregroundColor: CP_CYAN, .font: NSFont.monospacedSystemFont(ofSize: 12, weight: .regular),
            ])
            b.frame = NSRect(x: 6, y: y, width: max(200, w), height: 26)
            historyContent.addSubview(b)
            y += 30
        }
        historyContent.frame = NSRect(x: 0, y: 0, width: historyPanel.frame.width, height: max(y + 6, historyPanel.frame.height))
    }
    func layoutHistory() { if showingHistory { buildHistoryRows() } }
    @objc func historyClicked(_ sender: NSButton) {
        guard sender.tag < lastHistory.count, let url = lastHistory[sender.tag]["url"] as? String else { return }
        toggleHistory()
        flushBuffer()
        post(path: "/api/go", body: ["url": url])
    }

    // ---------- menu & shortcuts ----------
    func buildMenu() {
        let main = NSMenu()
        let appItem = NSMenuItem()
        let appMenu = NSMenu()
        appMenu.addItem(NSMenuItem(title: "Quit Blood Browser", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
        appItem.submenu = appMenu
        main.addItem(appItem)
        let navItem = NSMenuItem()
        let nav = NSMenu(title: "Navigate")
        nav.addItem(NSMenuItem(title: "New Tab", action: #selector(newTab), keyEquivalent: "t"))
        let closeItem = NSMenuItem(title: "Close Tab", action: #selector(closeActiveTab), keyEquivalent: "w")
        nav.addItem(closeItem)
        nav.addItem(NSMenuItem.separator())
        nav.addItem(NSMenuItem(title: "Focus Address Bar", action: #selector(focusURL), keyEquivalent: "l"))
        nav.addItem(NSMenuItem(title: "Bookmark This Page", action: #selector(toggleBookmark), keyEquivalent: "d"))
        nav.addItem(NSMenuItem(title: "History", action: #selector(toggleHistory), keyEquivalent: "y"))
        nav.addItem(NSMenuItem(title: "Find in Page", action: #selector(openFind), keyEquivalent: "f"))
        nav.addItem(NSMenuItem(title: "Reload", action: #selector(doReload), keyEquivalent: "r"))
        nav.addItem(NSMenuItem(title: "Back", action: #selector(goBack), keyEquivalent: "["))
        nav.addItem(NSMenuItem(title: "Forward", action: #selector(goFwd), keyEquivalent: "]"))
        navItem.submenu = nav
        main.addItem(navItem)
        NSApp.mainMenu = main
    }
    @objc func focusURL() {
        window.makeFirstResponder(urlField)
        urlField.selectText(nil)
    }

    // ---------- find ----------
    @objc func openFind() {
        findOpen = true
        findBar.isHidden = false
        layout()
        window.makeFirstResponder(findField)
        findField.selectText(nil)
    }
    @objc func closeFind() {
        findOpen = false
        findBar.isHidden = true
        post(path: "/api/find", body: ["query": ""])
        layout()
    }
    @objc func doFind() {
        post(path: "/api/find", body: ["query": findField.stringValue])
    }
    @objc func findNext() { post(path: "/api/find/next", body: ["dir": 1]) }
    @objc func findPrev() { post(path: "/api/find/next", body: ["dir": -1]) }

    // ---------- actions ----------
    func normalize(_ raw: String) -> String {
        let u = raw.trimmingCharacters(in: .whitespaces)
        if u.isEmpty { return u }
        if u.contains("://") { return u }
        let isLocal = u.hasPrefix("localhost") || u.hasPrefix("127.")
        if !isLocal && (!u.contains(".") || u.contains(" ")) {
            let q = u.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? u
            return "https://html.duckduckgo.com/html/?q=" + q
        }
        return "https://" + u
    }
    @objc func goURL() {
        flushBuffer()
        let u = normalize(urlField.stringValue)
        if !u.isEmpty { post(path: "/api/go", body: ["url": u]) }
    }
    @objc func goBack() { flushBuffer(); post(path: "/api/nav", body: ["dir": -1]) }
    @objc func goFwd() { flushBuffer(); post(path: "/api/nav", body: ["dir": 1]) }
    @objc func doReload() { flushBuffer(); post(path: "/api/reload", body: [:]) }
    @objc func scrollUp() { sendAction(["kind": "scroll", "dy": -600]) }
    @objc func scrollDown() { sendAction(["kind": "scroll", "dy": 600]) }
    @objc func toggleText() {
        if showingHistory { toggleHistory() }
        showingText = !showingText
        textScroll.isHidden = !showingText
        imageView.isHidden = showingText
    }
    // ---------- live typing ----------
    func pageKeyDown(_ ev: NSEvent) {
        guard activeSel != nil else { return }
        if ev.modifierFlags.contains(.command) { return }
        switch ev.keyCode {
        case 53: // Esc — stop live typing
            flushBuffer()
            window.makeFirstResponder(nil)
        case 36, 76: // Return / keypad Enter
            flushBuffer()
            sendAction(["kind": "press", "key": "Enter"])
        case 51: // Delete (backspace)
            if !typeBuffer.isEmpty {
                typeBuffer.removeLast()
                scheduleFlush()
            } else {
                let js = "(()=>{const el=document.activeElement;if(!el||el.value===undefined)return;const st=el.selectionStart??el.value.length,en=el.selectionEnd??el.value.length;if(st===en&&st===0)return;const a=st===en?st-1:st;el.value=el.value.slice(0,a)+el.value.slice(en);try{el.setSelectionRange(a,a)}catch(_){};el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));})()"
                sendAction(["kind": "evaluate", "script": js])
            }
        case 48: // Tab
            flushBuffer()
            sendAction(["kind": "press", "key": "Tab"])
        case 123: flushBuffer(); sendAction(["kind": "press", "key": "ArrowLeft"])
        case 124: flushBuffer(); sendAction(["kind": "press", "key": "ArrowRight"])
        case 125: flushBuffer(); sendAction(["kind": "press", "key": "ArrowDown"])
        case 126: flushBuffer(); sendAction(["kind": "press", "key": "ArrowUp"])
        default:
            if let chars = ev.characters, !chars.isEmpty,
               chars.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) }) {
                typeBuffer += chars
                scheduleFlush()
            }
        }
    }

    func scheduleFlush() {
        flushTimer?.invalidate()
        flushTimer = Timer.scheduledTimer(withTimeInterval: 0.3, repeats: false) { [weak self] _ in
            self?.flushBuffer()
        }
    }

    func flushBuffer() {
        flushTimer?.invalidate()
        flushTimer = nil
        if typeBuffer.isEmpty { return }
        let text = typeBuffer
        typeBuffer = ""
        // JSON string literal for the typed text (safe quoting)
        let lit: String
        if let data = try? JSONSerialization.data(withJSONObject: text, options: [.fragmentsAllowed]),
           let str = String(data: data, encoding: .utf8) {
            lit = str
        } else { lit = "\"\"" }
        let js = "(()=>{const el=document.activeElement;if(!el||el.value===undefined)return;const st=el.selectionStart??el.value.length,en=el.selectionEnd??el.value.length;el.value=el.value.slice(0,st)+\(lit)+el.value.slice(en);const pos=st+\(text.count);try{el.setSelectionRange(pos,pos)}catch(_){};el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));})()"
        sendAction(["kind": "evaluate", "script": js])
    }

    func sendAction(_ body: [String: Any]) { post(path: "/api/action", body: body) }
}

// MARK: - main
dbg("main start")
let delegate = AppDelegate()
let app = NSApplication.shared
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
