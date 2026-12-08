import AppKit

/// Freehand stroke, smoothed with quadratic curves through segment midpoints.
struct PenAnnotation: Annotation {
    private(set) var points: [CGPoint]
    let style: AnnotationStyle

    init(start: CGPoint, style: AnnotationStyle) {
        points = [start]
        self.style = style
    }

    private init(points: [CGPoint], style: AnnotationStyle) {
        self.points = points
        self.style = style
    }

    var isEmpty: Bool { points.isEmpty }

    var bounds: CGRect {
        guard let first = points.first else { return .null }
        let minX = points.reduce(first.x) { min($0, $1.x) }, maxX = points.reduce(first.x) { max($0, $1.x) }
        let minY = points.reduce(first.y) { min($0, $1.y) }, maxY = points.reduce(first.y) { max($0, $1.y) }
        return CGRect(x: minX, y: minY, width: maxX - minX, height: maxY - minY)
            .insetBy(dx: -style.lineWidth / 2, dy: -style.lineWidth / 2)
    }

    var moveHandle: CGPoint? { points.isEmpty ? nil : points[points.count / 2] }

    func hit(_ point: CGPoint, tolerance: CGFloat) -> Bool {
        let reach = tolerance + style.lineWidth / 2
        guard let first = points.first else { return false }
        if points.count == 1 { return hypot(point.x - first.x, point.y - first.y) <= reach }
        return zip(points, points.dropFirst()).contains { distance(from: point, toSegment: $0, $1) <= reach }
    }

    func translated(by delta: CGSize) -> Annotation {
        PenAnnotation(points: points.map { CGPoint(x: $0.x + delta.width, y: $0.y + delta.height) }, style: style)
    }

    mutating func add(_ point: CGPoint) {
        guard let last = points.last, hypot(point.x - last.x, point.y - last.y) >= 0.75 else { return }
        points.append(point)
    }

    func draw(in context: CGContext) {
        guard let first = points.first else { return }
        context.saveGState()
        defer { context.restoreGState() }

        context.setStrokeColor(style.color.cgColor)
        context.setFillColor(style.color.cgColor)
        context.setLineWidth(style.lineWidth)
        context.setLineCap(.round)
        context.setLineJoin(.round)

        if points.count == 1 {
            let d = style.lineWidth
            context.fillEllipse(in: CGRect(x: first.x - d / 2, y: first.y - d / 2, width: d, height: d))
            return
        }

        context.move(to: first)
        for index in 1..<points.count {
            let previous = points[index - 1]
            let current = points[index]
            let mid = CGPoint(x: (previous.x + current.x) / 2, y: (previous.y + current.y) / 2)
            context.addQuadCurve(to: mid, control: previous)
        }
        context.addLine(to: points[points.count - 1])
        context.strokePath()
    }
}
