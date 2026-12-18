// Renders Haffa's icons and the panel's backdrops from the SVG sources in assets-src. Reproducible,
// no third-party tools: AppKit reads the SVGs (macOS 13+), iconutil builds the .icns.
//
//     pnpm icons        # or: swift scripts/make-icons.swift
//
// Writes src-tauri/icons/{source,icon,128x128@2x,128x128,32x32,tray,dmg-background}.png,
// src-tauri/icons/icon.icns, ui/icon.png and ui/backdrops/haffa-{dark,light}.jpg. Commit the results.
import AppKit
import Foundation

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let src = root.appendingPathComponent("assets-src")
let icons = root.appendingPathComponent("src-tauri/icons")

func load(_ name: String) -> NSImage {
    guard let img = NSImage(contentsOf: src.appendingPathComponent(name)) else {
        fatalError("cannot read \(name) as SVG (needs macOS 13+)")
    }
    return img
}

/// Draws `img` into a w x h sRGB bitmap and writes it as PNG (with alpha), or as JPEG for a .jpg.
func render(_ img: NSImage, _ w: Int, _ h: Int, to url: URL) {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)
    else { fatalError("bitmap") }
    rep.size = NSSize(width: w, height: h)
    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    ctx.imageInterpolation = .high
    NSGraphicsContext.current = ctx
    NSColor.clear.set()
    NSRect(x: 0, y: 0, width: w, height: h).fill()
    img.draw(in: NSRect(x: 0, y: 0, width: w, height: h), from: .zero, operation: .sourceOver, fraction: 1)
    ctx.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    let srgb = rep.converting(to: .sRGB, renderingIntent: .default) ?? rep
    let jpeg = url.pathExtension == "jpg"
    guard let data = srgb.representation(using: jpeg ? .jpeg : .png, properties: jpeg ? [.compressionFactor: 0.9] : [:]) else { fatalError("encode") }
    try! data.write(to: url)
    print("wrote \(url.path.replacingOccurrences(of: root.path + "/", with: "")) (\(w)x\(h))")
}

let app = load("icon/haffa-icon.svg")
for (name, px) in [("source.png", 1024), ("icon.png", 512), ("128x128@2x.png", 256), ("128x128.png", 128), ("32x32.png", 32)] {
    render(app, px, px, to: icons.appendingPathComponent(name))
}
render(app, 128, 128, to: root.appendingPathComponent("ui/icon.png"))
render(load("icon/haffa-tray.svg"), 44, 44, to: icons.appendingPathComponent("tray.png"))
render(load("icon/haffa-dmg.svg"), 1320, 800, to: icons.appendingPathComponent("dmg-background.png"))
for theme in ["dark", "light"] {
    render(load("backdrops/haffa-\(theme).svg"), 1024, 1536, to: root.appendingPathComponent("ui/backdrops/haffa-\(theme).jpg"))
}

// .icns: the standard iconset, then iconutil.
let iconset = FileManager.default.temporaryDirectory.appendingPathComponent("haffa-\(getpid()).iconset")
try? FileManager.default.removeItem(at: iconset)
try! FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    render(app, base, base, to: iconset.appendingPathComponent("icon_\(base)x\(base).png"))
    render(app, base * 2, base * 2, to: iconset.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
let p = Process()
p.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
p.arguments = ["-c", "icns", iconset.path, "-o", icons.appendingPathComponent("icon.icns").path]
try! p.run()
p.waitUntilExit()
precondition(p.terminationStatus == 0, "iconutil failed")
try? FileManager.default.removeItem(at: iconset)
print("wrote src-tauri/icons/icon.icns")
