import AppKit

/// Straight arrow with a solid head that scales with the line weight.
struct ArrowAnnotation: Annotation {
    var start: CGPoint
    var end: CGPoint
    let style: AnnotationStyle

    var isEmpty: Bool { hypot(end.x - start.x, end.y - start.y) < 4 }

    var bounds: CGRect {
        let pad = style.lineWidth * 3.5 + 6
        return CGRect(x: min(start.x, end.x), y: min(start.y, end.y), width: abs(end.x - start.x), height: abs(end.y - start.y))
            .insetBy(dx: -pad / 2, dy: -pad / 2)
    }

    var handles: [CGPoint] { [start, end] }

    var moveHandle: CGPoint? { CGPoint(x: (start.x + end.x) / 2, y: (start.y + end.y) / 2) }

    func hit(_ point: CGPoint, tolerance: CGFloat) -> Bool {
        distance(from: point, toSegment: start, end) <= tolerance + max(style.lineWidth, 8) / 2
    }

    func translated(by delta: CGSize) -> Annotation {
        var copy = self
        copy.start = CGPoint(x: start.x + delta.width, y: start.y + delta.height)
        copy.end = CGPoint(x: end.x + delta.width, y: end.y + delta.height)
        return copy
    }

    func moving(handle index: Int, to point: CGPoint) -> Annotation {
        var copy = self
        if index == 0 { copy.start = point } else { copy.end = point }
        return copy
    }

    func draw(in context: CGContext) {
        let dx = end.x - start.x
        let dy = end.y - start.y
        let length = hypot(dx, dy)
        guard length > 1 else { return }

        let ux = dx / length
        let uy = dy / length
        let headLength = min(max(style.lineWidth * 3.5 + 6, 12), length)
        let headHalfWidth = headLength * 0.55

        let base = CGPoint(x: end.x - ux * headLength, y: end.y - uy * headLength)
        let left = CGPoint(x: base.x + uy * headHalfWidth, y: base.y - ux * headHalfWidth)
        let right = CGPoint(x: base.x - uy * headHalfWidth, y: base.y + ux * headHalfWidth)
        // End the shaft inside the head so the round cap never pokes out of the tip.
        let shaftEnd = CGPoint(x: end.x - ux * headLength * 0.6, y: end.y - uy * headLength * 0.6)

        context.saveGState()
        defer { context.restoreGState() }

        context.setStrokeColor(style.color.cgColor)
        context.setFillColor(style.color.cgColor)
        context.setLineCap(.round)
        context.setLineJoin(.round)

        if length > headLength {
            context.setLineWidth(style.lineWidth)
            context.move(to: start)
            context.addLine(to: shaftEnd)
            context.strokePath()
        }

        context.setLineWidth(max(1, style.lineWidth * 0.5))
        context.move(to: end)
        context.addLine(to: left)
        context.addLine(to: right)
        context.closePath()
        context.drawPath(using: .fillStroke)
    }
}
