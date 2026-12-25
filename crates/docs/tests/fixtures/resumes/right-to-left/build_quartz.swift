// Prints a resume in markdown to a PDF with macOS, as "Save as PDF" of any Mac app does:
// swift build_quartz.swift arabic.md arabic.pdf

import AppKit

let paths = CommandLine.arguments
let markdown = try String(contentsOfFile: paths[1], encoding: .utf8)
let text = NSMutableAttributedString()
for line in markdown.split(separator: "\n") {
    let (words, size): (String, CGFloat) =
        line.hasPrefix("# ") ? (String(line.dropFirst(2)), 20)
        : line.hasPrefix("## ") ? (String(line.dropFirst(3)), 14)
        : line.hasPrefix("- ") ? ("• " + line.dropFirst(2), 11)
        : (String(line), 11)
    let style = NSMutableParagraphStyle()
    style.baseWritingDirection = .natural
    style.alignment = .natural
    style.paragraphSpacing = 12
    let font = NSFont(name: "Geeza Pro", size: size)!
    text.append(NSAttributedString(string: words + "\n", attributes: [.font: font, .paragraphStyle: style]))
}
var page = CGRect(x: 0, y: 0, width: 595, height: 842)
let pdf = CGContext(URL(fileURLWithPath: paths[2]) as CFURL, mediaBox: &page, nil)!
let setter = CTFramesetterCreateWithAttributedString(text)
let frame = CGPath(rect: page.insetBy(dx: 40, dy: 40), transform: nil)
pdf.beginPDFPage(nil)
CTFrameDraw(CTFramesetterCreateFrame(setter, CFRange(location: 0, length: 0), frame, nil), pdf)
pdf.endPDFPage()
pdf.closePDF()
