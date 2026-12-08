import AppKit

/// Transparent layer above the frozen screen image that holds and draws annotations.
final class AnnotationCanvas: NSView {
    private(set) var annotations: [Annotation] = []
    private var inProgress: Annotation?

    /// Annotations are only visible inside the selection, matching the exported image.
    var clipRect: CGRect? {
        didSet { needsDisplay = true }
    }

    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    var hasAnnotations: Bool { !annotations.isEmpty }

    private(set) var selectedIndex: Int? {
        didSet { needsDisplay = true }
    }

    private static let hitTolerance: CGFloat = 8
    private static let handleHitRadius: CGFloat = 10

    func hitAnnotation(at point: CGPoint) -> Int? {
        annotations.indices.reversed().first { annotations[$0].hit(point, tolerance: Self.hitTolerance) }
    }

    func select(_ index: Int?) {
        selectedIndex = index
    }

    func handle(at point: CGPoint) -> Int? {
        guard let selectedIndex else { return nil }
        return annotations[selectedIndex].handles.firstIndex { hypot($0.x - point.x, $0.y - point.y) <= Self.handleHitRadius }
    }

    func isOnMoveHandle(_ point: CGPoint) -> Bool {
        guard let selectedIndex, let handle = annotations[selectedIndex].moveHandle else { return false }
        return hypot(handle.x - point.x, handle.y - point.y) <= Self.handleHitRadius
    }

    func replace(at index: Int, with annotation: Annotation) {
        guard annotations.indices.contains(index) else { return }
        annotations[index] = annotation
        needsDisplay = true
    }

    func deleteSelected() {
        guard let selectedIndex else { return }
        annotations.remove(at: selectedIndex)
        self.selectedIndex = nil
    }

    func begin(_ tool: AnnotationTool, at point: CGPoint, style: AnnotationStyle) {
        selectedIndex = nil
        switch tool {
        case .pen: inProgress = PenAnnotation(start: point, style: style)
        case .arrow: inProgress = ArrowAnnotation(start: point, end: point, style: style)
        case .rectangle: inProgress = RectangleAnnotation(start: point, end: point, style: style)
        case .text: inProgress = nil
        }
        needsDisplay = true
    }

    func update(to point: CGPoint) {
        switch inProgress {
        case var pen as PenAnnotation:
            pen.add(point)
            inProgress = pen
        case var arrow as ArrowAnnotation:
            arrow.end = point
            inProgress = arrow
        case var rectangle as RectangleAnnotation:
            rectangle.end = point
            inProgress = rectangle
        default:
            return
        }
        needsDisplay = true
    }

    func end() {
        if let annotation = inProgress, !annotation.isEmpty {
            annotations.append(annotation)
            selectedIndex = annotations.count - 1
        }
        inProgress = nil
        needsDisplay = true
    }

    func add(_ annotation: Annotation) {
        guard !annotation.isEmpty else { return }
        annotations.append(annotation)
        selectedIndex = annotations.count - 1
        needsDisplay = true
    }

    @discardableResult
    func undo() -> Bool {
        guard !annotations.isEmpty else { return false }
        annotations.removeLast()
        selectedIndex = nil
        needsDisplay = true
        return true
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let clipRect, let context = NSGraphicsContext.current?.cgContext else { return }
        context.saveGState()
        context.clip(to: clipRect)
        for annotation in annotations {
            annotation.draw(in: context)
        }
        inProgress?.draw(in: context)
        if let selectedIndex, inProgress == nil {
            drawSelectionOutline(for: annotations[selectedIndex], in: context)
        }
        context.restoreGState()
    }

    /// Editing aid only: it is drawn here, never in the exported image.
    private func drawSelectionOutline(for annotation: Annotation, in context: CGContext) {
        context.saveGState()
        defer { context.restoreGState() }
        context.setLineWidth(1)
        context.setStrokeColor(NSColor.black.withAlphaComponent(0.4).cgColor)
        context.setFillColor(NSColor.white.cgColor)
        for point in annotation.handles + (annotation.moveHandle.map { [$0] } ?? []) {
            let dot = CGRect(x: point.x - 4, y: point.y - 4, width: 8, height: 8)
            context.fillEllipse(in: dot)
            context.strokeEllipse(in: dot)
        }
    }
}
