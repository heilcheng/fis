// Compose the social image: a fis window capture over a built-in macOS wallpaper.
// Usage: swift scripts/demo.swift <window capture> <wallpaper | stars> <output.png>
// With "stars" in place of a wallpaper file, a quiet night sky is drawn instead.
// With "grey", a plain light grey.
import AppKit
import CoreImage

let args = CommandLine.arguments
guard args.count == 4, let shot = NSImage(contentsOfFile: args[1]),
      let shotCG = shot.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
    print("usage: demo.swift <window capture> <wallpaper> <output.png>"); exit(1)
}
let canvas = CGSize(width: 1600, height: 1000)
let window = CGSize(width: CGFloat(shotCG.width), height: CGFloat(shotCG.height))
let frame = CGRect(x: (canvas.width - window.width) / 2, y: (canvas.height - window.height) / 2 - 6, width: window.width, height: window.height)
let space = CGColorSpaceCreateDeviceRGB()
let ctx = CGContext(data: nil, width: Int(canvas.width), height: Int(canvas.height), bitsPerComponent: 8, bytesPerRow: 0, space: space,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
if args[2] == "stars" {
    // Night sky: a deep gradient, a faint band of glow, and stars from a fixed seed.
    let colours = [CGColor(red: 0.02, green: 0.04, blue: 0.09, alpha: 1), CGColor(red: 0.04, green: 0.09, blue: 0.16, alpha: 1), CGColor(red: 0.07, green: 0.15, blue: 0.22, alpha: 1)] as CFArray
    let sky = CGGradient(colorsSpace: space, colors: colours, locations: [0, 0.6, 1])!
    ctx.drawLinearGradient(sky, start: CGPoint(x: 0, y: canvas.height), end: CGPoint(x: canvas.width * 0.25, y: 0), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    let glow = CGGradient(colorsSpace: space, colors: [CGColor(red: 0.25, green: 0.45, blue: 0.6, alpha: 0.16), CGColor(red: 0.25, green: 0.45, blue: 0.6, alpha: 0)] as CFArray, locations: [0, 1])!
    ctx.drawRadialGradient(glow, startCenter: CGPoint(x: canvas.width * 0.72, y: canvas.height * 0.3), startRadius: 0, endCenter: CGPoint(x: canvas.width * 0.72, y: canvas.height * 0.3), endRadius: 760, options: [])
    var seed: UInt64 = 0x5EED_F15
    func next() -> CGFloat {
        seed = seed &* 6364136223846793005 &+ 1442695040888963407
        return CGFloat((seed >> 33) % 1_000_000) / 1_000_000
    }
    for _ in 0..<520 {
        let (x, y, size) = (next() * canvas.width, next() * canvas.height, next())
        let radius = size > 0.985 ? 1.7 : size > 0.9 ? 1.1 : 0.6
        let tint = next()
        ctx.setFillColor(CGColor(red: 0.82 + tint * 0.18, green: 0.9, blue: 1, alpha: 0.25 + next() * 0.6))
        ctx.fillEllipse(in: CGRect(x: x, y: y, width: radius * 2, height: radius * 2))
        if radius > 1.5 {
            ctx.setFillColor(CGColor(red: 0.8, green: 0.9, blue: 1, alpha: 0.10))
            ctx.fillEllipse(in: CGRect(x: x - 3, y: y - 3, width: radius * 2 + 6, height: radius * 2 + 6))
        }
    }
} else if args[2] == "grey" {
    // Plain light grey, a touch lighter at the top.
    let colours = [CGColor(red: 0.925, green: 0.93, blue: 0.94, alpha: 1), CGColor(red: 0.86, green: 0.87, blue: 0.885, alpha: 1)] as CFArray
    let paper = CGGradient(colorsSpace: space, colors: colours, locations: [0, 1])!
    ctx.drawLinearGradient(paper, start: CGPoint(x: 0, y: canvas.height), end: CGPoint(x: 0, y: 0), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
} else {
    guard let paper = NSImage(contentsOfFile: args[2]), let paperCG = paper.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
        print("cannot read the wallpaper"); exit(1)
    }
    // Wallpaper, scaled to fill.
    let scale = max(canvas.width / CGFloat(paperCG.width), canvas.height / CGFloat(paperCG.height))
    let paperSize = CGSize(width: CGFloat(paperCG.width) * scale, height: CGFloat(paperCG.height) * scale)
    let paperRect = CGRect(x: (canvas.width - paperSize.width) / 2, y: (canvas.height - paperSize.height) / 2, width: paperSize.width, height: paperSize.height)
    ctx.interpolationQuality = .high
    ctx.draw(paperCG, in: paperRect)
}
let backdrop = ctx.makeImage()!
// The same wallpaper blurred, for the glass behind the window.
let blurred = CIImage(cgImage: backdrop).clampedToExtent().applyingGaussianBlur(sigma: 34).cropped(to: CGRect(origin: .zero, size: canvas))
let glass = CIContext().createCGImage(blurred, from: CGRect(origin: .zero, size: canvas))!
// The capture's own corners carry a pale fringe, so the window is drawn a little larger
// than the shape it is clipped to.
let shape = CGPath(roundedRect: frame, cornerWidth: 13, cornerHeight: 13, transform: nil)
// Shadow.
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -22), blur: 60, color: CGColor(red: 0, green: 0, blue: 0, alpha: args[2] == "grey" ? 0.3 : 0.55))
ctx.addPath(shape)
ctx.setFillColor(CGColor(red: 0.05, green: 0.09, blue: 0.12, alpha: 1))
ctx.fillPath()
ctx.restoreGState()
// Glass, then the window slightly see-through, as it is on screen.
ctx.saveGState()
ctx.addPath(shape)
ctx.clip()
if args[2] == "grey" {
    // On a pale backdrop the glass would wash the window out, so it sits on its own dark.
    ctx.setFillColor(CGColor(red: 0.13, green: 0.17, blue: 0.2, alpha: 1))
    ctx.fill(frame)
} else {
    ctx.draw(glass, in: CGRect(origin: .zero, size: canvas))
}
ctx.setAlpha(args[2] == "grey" ? 1 : 0.9)
ctx.interpolationQuality = .high
ctx.draw(shotCG, in: frame.insetBy(dx: -2, dy: -2))
ctx.setAlpha(1)
// The capture is of a window in the background. Give it the buttons of an active one.
for (x, colour) in [(13.5, (1.0, 0.37, 0.34)), (36.5, (1.0, 0.74, 0.18)), (59.5, (0.16, 0.78, 0.25))] {
    ctx.setFillColor(CGColor(red: colour.0, green: colour.1, blue: colour.2, alpha: 1))
    ctx.fillEllipse(in: CGRect(x: frame.minX + x - 7, y: frame.maxY - 13.5 - 7, width: 14, height: 14))
}
ctx.restoreGState()
// A hairline edge.
ctx.addPath(CGPath(roundedRect: frame.insetBy(dx: 0.5, dy: 0.5), cornerWidth: 12.5, cornerHeight: 12.5, transform: nil))
ctx.setStrokeColor(CGColor(red: 1, green: 1, blue: 1, alpha: 0.10))
ctx.setLineWidth(1)
ctx.strokePath()
let out = NSBitmapImageRep(cgImage: ctx.makeImage()!)
try! out.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[3]))
print("wrote", args[3])
