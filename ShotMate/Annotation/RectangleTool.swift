import AppKit

/// Rectangular outline dragged from one corner to the other.
struct RectangleAnnotation: Annotation {
    var start: CGPoint
    var end: CGPoint
    let style: AnnotationStyle

    var rect: CGRect {
        CGRect(x: min(start.x, end.x), y: min(start.y, end.y), width: abs(end.x - start.x), height: abs(end.y - start.y))
    }

    var isEmpty: Bool { rect.width < 3 && rect.height < 3 }

    var bounds: CGRect { rect.insetBy(dx: -style.lineWidth / 2, dy: -style.lineWidth / 2) }

    var handles: [CGPoint] {
        let r = rect
        return [CGPoint(x: r.minX, y: r.minY), CGPoint(x: r.maxX, y: r.minY),
                CGPoint(x: r.maxX, y: r.maxY), CGPoint(x: r.minX, y: r.maxY)]
    }

    var moveHandle: CGPoint? { CGPoint(x: rect.midX, y: rect.minY) }

    func hit(_ point: CGPoint, tolerance: CGFloat) -> Bool {
        let reach = tolerance + style.lineWidth / 2
        return rect.insetBy(dx: -reach, dy: -reach).contains(point) && !rect.insetBy(dx: reach, dy: reach).contains(point)
    }

    func translated(by delta: CGSize) -> Annotation {
        var copy = self
        copy.start = CGPoint(x: start.x + delta.width, y: start.y + delta.height)
        copy.end = CGPoint(x: end.x + delta.width, y: end.y + delta.height)
        return copy
    }

    /// Dragging a corner keeps the opposite corner fixed.
    func moving(handle index: Int, to point: CGPoint) -> Annotation {
        var copy = self
        copy.start = handles[(index + 2) % 4]
        copy.end = point
        return copy
    }

    func draw(in context: CGContext) {
        context.saveGState()
        defer { context.restoreGState() }

        context.setStrokeColor(style.color.cgColor)
        context.setLineWidth(style.lineWidth)
        context.setLineJoin(.round)
        let radius = min(style.lineWidth, rect.width / 2, rect.height / 2)
        context.addPath(CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil))
        context.strokePath()
    }
}
