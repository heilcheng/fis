// Renders the privacy demo the way a screen recorder with an editor would show it:
// a cursor that moves and clicks, the address typed out, and a camera that eases in
// on what matters. The four pictures are real captures of fis composed by demo.swift.
// It writes raw RGBA frames to standard output for ffmpeg. See scripts/film.sh.
// usage: film <new-tab.png> <typed.png> <testing.png> <result.png>
import AppKit
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count == 5 else {
    FileHandle.standardError.write("usage: film <new-tab> <typed> <testing> <result>\n".data(using: .utf8)!)
    exit(1)
}
func load(_ path: String) -> CGImage {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
        let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    return image
}
let newTab = load(args[1]), typed = load(args[2]), testing = load(args[3]), result = load(args[4])

let scene = CGSize(width: 1600, height: 1000)
let out = CGSize(width: 1200, height: 750)
let fps = 30.0
let length = 12.0

func ease(_ t: Double) -> Double {
    let x = min(max(t, 0), 1)
    return x < 0.5 ? 4 * x * x * x : 1 - pow(-2 * x + 2, 3) / 2
}
/// 0 before `from`, 1 after `to`, eased between.
func ramp(_ t: Double, _ from: Double, _ to: Double) -> Double { ease((t - from) / (to - from)) }
func mix(_ a: Double, _ b: Double, _ k: Double) -> Double { a + (b - a) * k }
func mix(_ a: CGPoint, _ b: CGPoint, _ k: Double) -> CGPoint { CGPoint(x: mix(a.x, b.x, k), y: mix(a.y, b.y, k)) }

// Places in the scene, in its own 1600 by 1000 coordinates from the top left.
let rest = CGPoint(x: 1240, y: 800)
let field = CGPoint(x: 850, y: 503)
let verdict = CGPoint(x: 1335, y: 492)
let centre = CGPoint(x: 800, y: 506)
// The resting view is closer than the whole picture, so the window fills most of it.
let wide = 1600.0 / 1340.0
let fieldView = CGPoint(x: 880, y: 500)
let verdictView = CGPoint(x: 1134, y: 372)
let address = "coveryourtracks.eff.org".count

// The timeline, in seconds.
let reach = (0.7, 1.6)  // cursor goes to the search field
let click = 1.65
let typing = (2.0, 3.5)
let go = 3.9  // the page starts loading
let done = 6.2  // the result arrives
let point = (6.9, 7.9)  // cursor goes to the verdict
let closing = (11.2, 12.0)

func camera(_ t: Double) -> (CGPoint, Double) {
    let inField = ramp(t, 1.2, 2.1) - ramp(t, go, go + 0.9)
    let inVerdict = ramp(t, 7.1, 8.3) - ramp(t, closing.0, closing.1)
    let at = mix(mix(centre, fieldView, inField), verdictView, inVerdict)
    return (at, wide + (1.65 - wide) * inField + (3.3 - wide) * inVerdict)
}
func cursor(_ t: Double) -> CGPoint {
    var at = mix(rest, field, ramp(t, reach.0, reach.1))
    at = mix(at, CGPoint(x: 1010, y: 640), ramp(t, go - 0.2, go + 0.6))
    at = mix(at, verdict, ramp(t, point.0, point.1))
    return mix(at, rest, ramp(t, closing.0, closing.1))
}

let ctx = CGContext(
    data: nil, width: Int(out.width), height: Int(out.height), bitsPerComponent: 8,
    bytesPerRow: Int(out.width) * 4, space: CGColorSpaceCreateDeviceRGB(),
    bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
ctx.interpolationQuality = .high

/// Draws a picture over the whole scene, optionally only inside `clip`.
func draw(_ image: CGImage, alpha: Double = 1, clip: CGRect? = nil) {
    guard alpha > 0.001 else { return }
    ctx.saveGState()
    if let clip { ctx.clip(to: clip) }
    ctx.setAlpha(alpha)
    ctx.translateBy(x: 0, y: scene.height)
    ctx.scaleBy(x: 1, y: -1)
    ctx.draw(image, in: CGRect(origin: .zero, size: scene))
    ctx.restoreGState()
}
func arrow(at p: CGPoint, pressed: Double) {
    let shape: [(Double, Double)] = [(0, 0), (0, 17), (4, 13.2), (7, 19.6), (9.5, 18.5), (6.6, 12.4), (12, 12.4)]
    let size = 1.5 * (1 - 0.12 * pressed)
    let path = CGMutablePath()
    for (i, s) in shape.enumerated() {
        let q = CGPoint(x: p.x + s.0 * size, y: p.y + s.1 * size)
        if i == 0 { path.move(to: q) } else { path.addLine(to: q) }
    }
    path.closeSubpath()
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -1.5), blur: 4, color: CGColor(gray: 0, alpha: 0.45))
    ctx.addPath(path)
    ctx.setFillColor(CGColor(gray: 0.05, alpha: 1))
    ctx.fillPath()
    ctx.restoreGState()
    ctx.addPath(path)
    ctx.setStrokeColor(CGColor(gray: 1, alpha: 1))
    ctx.setLineWidth(1.4)
    ctx.setLineJoin(.round)
    ctx.strokePath()
}

let stdout = FileHandle.standardOutput
for n in 0..<Int(length * fps) {
    let t = Double(n) / fps
    let (at, zoom) = camera(t)
    ctx.saveGState()
    // Top-left coordinates, then the camera.
    ctx.translateBy(x: 0, y: out.height)
    ctx.scaleBy(x: 1, y: -1)
    let k = out.width / scene.width * zoom
    ctx.translateBy(x: out.width / 2 - at.x * k, y: out.height / 2 - at.y * k)
    ctx.scaleBy(x: k, y: k)

    draw(newTab)
    // Typing: the typed capture differs from the empty one only in the field's text,
    // so showing more of it from the left is the text appearing letter by letter.
    if t >= typing.0 {
        let letters = min(Double(address), floor((t - typing.0) / (typing.1 - typing.0) * Double(address)) + 1)
        draw(typed, clip: CGRect(x: 628, y: 478, width: 480, height: 46))
        // Cover the letters not typed yet with an empty stretch of the same field.
        let start = 641 + letters * 6.96
        if start < 812 {
            ctx.saveGState()
            ctx.clip(to: CGRect(x: start, y: 484, width: 812 - start, height: 34))
            ctx.translateBy(x: -180, y: 0)
            draw(typed)
            ctx.restoreGState()
        }
        if letters < Double(address) || Int(t * 2) % 2 == 0, t < go {
            ctx.setFillColor(CGColor(red: 0.75, green: 0.85, blue: 0.9, alpha: 0.9))
            ctx.fill(CGRect(x: 641 + letters * 6.96, y: 491, width: 1.2, height: 18))
        }
    }
    draw(testing, alpha: ramp(t, go, go + 0.3))
    draw(result, alpha: ramp(t, done, done + 0.35))
    draw(newTab, alpha: ramp(t, closing.0, closing.1))

    // Click ring.
    let since = t - click
    if since > 0, since < 0.45 {
        let grow = since / 0.45
        ctx.setStrokeColor(CGColor(gray: 1, alpha: 0.55 * (1 - grow)))
        ctx.setLineWidth(2)
        let r = 6 + 20 * grow
        ctx.strokeEllipse(in: CGRect(x: field.x - r, y: field.y - r, width: r * 2, height: r * 2))
    }
    let pressed = since > -0.05 && since < 0.12 ? 1.0 : 0.0
    arrow(at: cursor(t), pressed: pressed)
    ctx.restoreGState()

    stdout.write(Data(bytes: ctx.data!, count: Int(out.width) * Int(out.height) * 4))
}
