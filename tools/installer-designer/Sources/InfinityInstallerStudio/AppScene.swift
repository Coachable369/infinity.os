import Foundation
import SwiftUI

/// Coordinates are logical pixels, never fractions of a changing window size.
struct AppSceneRect: Codable, Equatable {
    var x: Int; var y: Int; var width: Int; var height: Int
    var cgRect: CGRect { CGRect(x: x, y: y, width: width, height: height) }
}

enum AppSceneKind: String, Codable, CaseIterable {
    case panel, label, button, field, table, tabs, image
}

struct AppControlAppearance: Codable, Equatable {
    var caption: String?
    var family: String?
    var pixels: Int?
    var surface: String?
    static let families = ["Inter", "IBM Plex Mono"]
    static let surfaces = ["primary", "secondary"]
}

struct AppSceneElement: Codable, Equatable, Identifiable {
    /// Stable application binding; this is not a user-editable callback or script.
    var id: String
    var title: String
    var kind: AppSceneKind
    var frame: AppSceneRect
    var anchors: [String] = ["left", "top"]
    var text: String = ""
    var fontSize: Int = 16
    var hidden = false
    var locked = false
    var appearance: AppControlAppearance?
    var material: Int = 0
    var children: [AppSceneElement] = []

    // ------------------------=
    // FUNC: supportsAppearance
    // DESC: Identifies command surfaces backed by the packaged UIKit button recipes.
    // ------------------=
    func supportsAppearance(in app: String) -> Bool {
        if ["code", "memory", "fabric", "media"].contains(app) && kind == .field && !locked { return true }
        if app == "holographic" && kind == .panel && !locked { return true }
        if app == "files" && ["file", "performance", "view", "navigate", "help", "home", "personal", "documents",
                              "downloads", "pictures", "music", "videos", "projects", "trash", "storage", "list", "grid"].contains(id)
            && kind == .button && !locked { return true }
        if app == "browser" && ["file_menu", "settings_menu", "edit_menu", "view_menu", "browse", "settings"].contains(id) && kind == .button && !locked { return true }
        if ["memory", "code", "fabric"].contains(app) && kind == .label && !locked { return true }
        return ["code", "fabric", "media", "memory"].contains(app) && kind == .button &&
            !["toggle", "snap"].contains(id) && !locked
    }

    var appearanceMaterials: [String] {
        kind == .label || kind == .panel || id == "inspector.editor" ? ["canvas", "panel", "raised"] : AppControlAppearance.surfaces
    }
    var hasEditableCaption: Bool {
        if kind == .button { return true }
        if kind == .panel { return ["focused", "left", "right", "far_left", "far_right"].contains(id) }
        guard kind == .label else { return false }
        return id.hasSuffix(".caption") || id.hasSuffix(".label") ||
            ["inspector.fact-label", "heading", "layers_heading", "path_label", "node_heading", "job_heading",
             "title", "guidance", "codeLabel"].contains(id)
    }

    // ------------------------=
    // FUNC: resolved
    // DESC: Resolves edge anchors without scaling text, control heights or saved coordinates.
    // ------------------=
    func resolved(from base: CGSize, to size: CGSize) -> AppSceneRect {
        var rect = frame
        let dx = Int(size.width - base.width), dy = Int(size.height - base.height)
        if anchors.contains("right") {
            if anchors.contains("left") { rect.width = max(1, rect.width + dx) }
            else { rect.x += dx }
        }
        if anchors.contains("bottom") {
            if anchors.contains("top") { rect.height = max(1, rect.height + dy) }
            else { rect.y += dy }
        }
        let width = max(1, Int(size.width)), height = max(1, Int(size.height))
        rect.x = min(max(0, rect.x), width - 1)
        rect.y = min(max(0, rect.y), height - 1)
        rect.width = min(max(1, rect.width), width - rect.x)
        rect.height = min(max(1, rect.height), height - rect.y)
        return rect
    }
}

struct AppScene: Codable, Equatable, Identifiable {
    var id: String
    var title: String
    var width: Int
    var height: Int
    var elements: [AppSceneElement]
    var size: CGSize { CGSize(width: width, height: height) }

    // ------------------------=
    // FUNC: element
    // DESC: Finds a nested runtime binding without changing its identity.
    // ------------------=
    func element(_ id: String) -> AppSceneElement? {
        // ------------------------=
        // FUNC: visit
        // DESC: Searches descendants in their authored stacking order.
        // ------------------=
        func visit(_ elements: [AppSceneElement]) -> AppSceneElement? {
            for item in elements {
                if item.id == id { return item }
                if let found = visit(item.children) { return found }
            }
            return nil
        }
        return visit(elements)
    }

    // ------------------------=
    // FUNC: edit
    // DESC: Changes one bound element while retaining its application callback and siblings.
    // ------------------=
    mutating func edit(_ id: String, _ change: (inout AppSceneElement) -> Void) {
        // ------------------------=
        // FUNC: visit
        // DESC: Applies a nested layer edit exactly once.
        // ------------------=
        func visit(_ items: inout [AppSceneElement]) -> Bool {
            for index in items.indices {
                if items[index].id == id { change(&items[index]); return true }
                if visit(&items[index].children) { return true }
            }
            return false
        }
        _ = visit(&elements)
    }
}

struct AppSceneApplication: Codable, Equatable, Identifiable {
    var id: String
    var screens: [AppScene]
}

struct AppSceneDocument: Codable, Equatable {
    var version = 1
    var apps: [AppSceneApplication]

    // ------------------------=
    // FUNC: runtimeData
    // DESC: Encodes parent-relative bindings for the allocation-free native geometry resolver.
    // ------------------=
    func runtimeData() throws -> Data {
        try validate()
        var records: [Data] = []
        var captions = Data()
        var nativeAppearance = false
        // ------------------------=
        // FUNC: append
        // DESC: Encodes nested controls against their authored parent while preserving stable identities.
        // ------------------=
        func append(_ items: [AppSceneElement], prefix: String, width: Int, height: Int) throws {
            for item in items {
                let key = Array((prefix + "." + item.id).utf8)
                guard key.count <= 96, records.count < 8192 else {
                    throw UIKitIssue.invalid("Native screen binding exceeds its bounded record capacity")
                }
                var record = Data(repeating: 0, count: 128)
                record[0] = UInt8(key.count)
                for (index, edge) in ["left", "right", "top", "bottom"].enumerated() {
                    if item.anchors.contains(edge) { record[1] |= UInt8(1 << index) }
                }
                for (index, value) in [width, height, item.frame.x, item.frame.y, item.frame.width, item.frame.height].enumerated() {
                    record[2 + index * 2] = UInt8(value & 255)
                    record[3 + index * 2] = UInt8((value >> 8) & 255)
                }
                record.replaceSubrange(16..<(16 + key.count), with: key)
                if (prefix.hasPrefix("browser.") || prefix.hasPrefix("files.") || prefix.hasPrefix("holographic.")), let style = item.appearance {
                    nativeAppearance = true
                    record[112] = style.family == "IBM Plex Mono" ? 10 : (style.family == nil ? 0 : 1)
                    record[113] = UInt8(style.pixels ?? 0)
                    record[114] = ["primary": 1, "secondary": 2, "canvas": 3, "panel": 4, "raised": 5][style.surface ?? ""] ?? 0
                    if let caption = style.caption {
                        record[115] = 1
                        let offset = captions.count
                        let length = caption.utf8.count
                        for i in 0..<4 { record[116 + i] = UInt8(truncatingIfNeeded: offset >> (8*i)) }
                        record[120] = UInt8(truncatingIfNeeded: length)
                        record[121] = UInt8(length >> 8)
                        captions.append(contentsOf: caption.utf8)
                    }
                }
                records.append(record)
                try append(item.children, prefix: prefix, width: item.frame.width, height: item.frame.height)
            }
        }
        for app in apps {
            for screen in app.screens {
                try append(screen.elements, prefix: app.id + "." + screen.id, width: screen.width, height: screen.height)
            }
        }
        var result = Data((nativeAppearance ? "ISC2" : "ISC1").utf8)
        let count = UInt32(records.count)
        for shift in [0, 8, 16, 24] { result.append(UInt8((count >> shift) & 255)) }
        for record in records { result.append(record) }
        result.append(captions)
        return result
    }

    // ------------------------=
    // FUNC: validateCoverage
    // DESC: Prevents publishing a partial internal-app inventory as the universal screen catalog.
    // ------------------=
    func validateCoverage() throws {
        try validate()
        guard Set(apps.map(\.id)) == Set(AppDesign.catalog.map(\.0)) else {
            throw UIKitIssue.invalid("Every internal application must register its editable screens before publishing")
        }
    }

    // ------------------------=
    // FUNC: validate
    // DESC: Rejects invalid bindings, duplicate screens and unsafe geometry before publishing.
    // ------------------=
    func validate() throws {
        guard version == 1, Set(apps.map(\.id)).count == apps.count,
              apps.allSatisfy({ AppDesign.catalog.map(\.0).contains($0.id) }) else {
            throw UIKitIssue.invalid("Invalid app screen catalog")
        }
        for app in apps {
            guard !app.screens.isEmpty, Set(app.screens.map(\.id)).count == app.screens.count else {
                throw UIKitIssue.invalid("Missing or duplicate screens for \(app.id)")
            }
            for screen in app.screens {
                let minimumHeight = app.id == "media" && screen.id == "compact" ? 142 : 200
                guard (320...4096).contains(screen.width), (minimumHeight...4096).contains(screen.height) else {
                    throw UIKitIssue.invalid("Invalid viewport for \(app.id)/\(screen.id)")
                }
                var ids = Set<String>()
                // ------------------------=
                // FUNC: validateElements
                // DESC: Bounds a screen tree and requires unique native binding identities.
                // ------------------=
                func validateElements(_ elements: [AppSceneElement], depth: Int, bounds: CGSize) throws {
                    guard depth <= 8 else { throw UIKitIssue.invalid("Screen is too complex") }
                    for item in elements {
                        guard ids.count < 512, !item.id.isEmpty, item.id.utf8.count <= 96, ids.insert(item.id).inserted,
                              item.id.allSatisfy({ $0.isASCII && ($0.isLetter || $0.isNumber || "._-".contains($0)) }),
                              (1...4096).contains(item.frame.width), (1...4096).contains(item.frame.height),
                              (0...4096).contains(item.frame.x), (0...4096).contains(item.frame.y),
                              item.frame.x + item.frame.width <= Int(bounds.width),
                              item.frame.y + item.frame.height <= Int(bounds.height),
                              (12...48).contains(item.fontSize), item.text.utf8.count <= 4096,
                              (0...255).contains(item.material),
                              item.anchors.allSatisfy({ ["left", "right", "top", "bottom"].contains($0) }),
                              Set(item.anchors).count == item.anchors.count else {
                            throw UIKitIssue.invalid("Invalid element \(app.id)/\(screen.id)/\(item.id)")
                        }
                        if let style = item.appearance {
                            guard item.supportsAppearance(in: app.id),
                                  (style.caption == nil || item.hasEditableCaption),
                                  (style.caption?.utf8.count ?? 0) <= 512,
                                  style.family.map(AppControlAppearance.families.contains) ?? true,
                                  style.pixels.map({ (12...48).contains($0) }) ?? true,
                                  style.surface.map(item.appearanceMaterials.contains) ?? true else {
                                throw UIKitIssue.invalid("Invalid control appearance for \(item.id)")
                            }
                        }
                        try validateElements(item.children, depth: depth + 1,
                            bounds: CGSize(width: item.frame.width, height: item.frame.height))
                    }
                }
                try validateElements(screen.elements, depth: 0, bounds: screen.size)
            }
        }
    }

    // ------------------------=
    // FUNC: validateBindings
    // DESC: Requires an exact runtime-owned binding tree; design edits cannot invent or detach controls.
    // ------------------=
    func validateBindings(against registered: AppSceneDocument) throws {
        try validate()
        try registered.validate()
        guard Set(apps.map(\.id)) == Set(registered.apps.map(\.id)) else {
            throw UIKitIssue.invalid("Application screen coverage differs from the runtime registry")
        }
        // ------------------------=
        // FUNC: compare
        // DESC: Preserves parentage, control type and locked runtime structure while allowing visual edits.
        // ------------------=
        func compare(_ authored: [AppSceneElement], _ bindings: [AppSceneElement]) throws {
            guard Set(authored.map(\.id)) == Set(bindings.map(\.id)) else {
                throw UIKitIssue.invalid("Missing or unknown application control binding")
            }
            for binding in bindings {
                guard let element = authored.first(where: { $0.id == binding.id }),
                      element.kind == binding.kind, element.locked == binding.locked,
                      !binding.locked || (element.frame == binding.frame && element.anchors == binding.anchors &&
                        element.text == binding.text && element.fontSize == binding.fontSize &&
                        element.hidden == binding.hidden && element.material == binding.material) else {
                    throw UIKitIssue.invalid("Required application structure changed: \(binding.id)")
                }
                try compare(element.children, binding.children)
            }
        }
        for app in apps {
            let reference = registered.apps.first { $0.id == app.id }!
            guard Set(app.screens.map(\.id)) == Set(reference.screens.map(\.id)) else {
                throw UIKitIssue.invalid("Screen coverage differs for \(app.id)")
            }
            for screen in app.screens {
                try compare(screen.elements, reference.screens.first { $0.id == screen.id }!.elements)
            }
        }
    }
}

@MainActor final class AppSceneStore: ObservableObject {
    @Published private(set) var document = AppSceneDocument(apps: [])
    @Published var selectedScreenID = ""
    @Published var selectedElementID: String?
    @Published private(set) var loadError: String?
    @Published private(set) var editError: String?
    private var saved = AppSceneDocument(apps: [])
    private var undoStack: [AppSceneDocument] = []
    private var redoStack: [AppSceneDocument] = []
    let root: URL?
    var isDirty: Bool { document != saved }
    var canUndo: Bool { !undoStack.isEmpty }
    var canRedo: Bool { !redoStack.isEmpty }

    // ------------------------=
    // FUNC: init
    // DESC: Opens the runtime screen source without inventing unsupported app screens.
    // ------------------=
    init(root: URL?) {
        self.root = root
        guard let root else { return }
        let file = root.appending(path: "runtime/install/System/app-screens.json")
        guard FileManager.default.fileExists(atPath: file.path) else { return }
        do {
            let data = try Data(contentsOf: file)
            guard data.count <= 4 * 1024 * 1024 else { throw UIKitIssue.invalid("App screen source exceeds 4 MiB") }
            document = try JSONDecoder().decode(AppSceneDocument.self, from: data)
            try document.validate(); saved = document
        } catch { loadError = error.localizedDescription; document = AppSceneDocument(apps: []) }
    }

    // ------------------------=
    // FUNC: screens
    // DESC: Lists only actual registered screens for the selected application.
    // ------------------=
    func screens(_ app: String) -> [AppScene] { document.apps.first { $0.id == app }?.screens ?? [] }

    // ------------------------=
    // FUNC: selected
    // DESC: Resolves selection when switching between applications with different screen sets.
    // ------------------=
    func selected(_ app: String) -> AppScene? {
        screens(app).first { $0.id == selectedScreenID } ?? screens(app).first
    }

    // ------------------------=
    // FUNC: edit
    // DESC: Commits one canvas gesture or inspector edit as one undo transaction.
    // ------------------=
    func edit(app: String, screen: String, element: String, change: (inout AppSceneElement) -> Void) {
        guard let a = document.apps.firstIndex(where: { $0.id == app }),
              let s = document.apps[a].screens.firstIndex(where: { $0.id == screen }),
              document.apps[a].screens[s].element(element)?.locked == false else { return }
        let old = document
        var candidate = document
        candidate.apps[a].screens[s].edit(element, change)
        do {
            try candidate.validate()
            editError = nil
            if old != candidate { document = candidate; undoStack.append(old); redoStack.removeAll() }
        } catch { editError = error.localizedDescription }
    }

    // ------------------------=
    // FUNC: undo
    // DESC: Restores a complete screen transaction.
    // ------------------=
    func undo() { guard let item = undoStack.popLast() else { return }; redoStack.append(document); document = item; editError = nil }
    // ------------------------=
    // FUNC: redo
    // DESC: Reapplies a screen transaction.
    // ------------------=
    func redo() { guard let item = redoStack.popLast() else { return }; undoStack.append(document); document = item; editError = nil }

    // ------------------------=
    // FUNC: prepareSave
    // DESC: Produces the same screen source consumed by installed applications.
    // ------------------=
    func prepareSave(root: URL) throws -> [StudioFileWrite] {
        if let loadError { throw UIKitIssue.invalid(loadError) }
        let registryURL = root.appending(path: "assets/ui-design-kit/default/app-screen-bindings.json")
        guard FileManager.default.fileExists(atPath: registryURL.path) else {
            throw UIKitIssue.invalid("Runtime application screen bindings are not installed; scene publishing is unavailable")
        }
        let data = try Data(contentsOf: registryURL)
        guard data.count <= 4 * 1024 * 1024 else { throw UIKitIssue.invalid("App binding registry exceeds 4 MiB") }
        let registered = try JSONDecoder().decode(AppSceneDocument.self, from: data)
        try registered.validate()
        guard !registered.apps.isEmpty else { throw UIKitIssue.invalid("Runtime screen registry is empty") }
        try document.validateBindings(against: registered)
        // The registry describes factory defaults. Persist user styling separately in appearance.
        for app in document.apps {
            for screen in app.screens {
                let reference = registered.apps.first { $0.id == app.id }!.screens.first { $0.id == screen.id }!
                guard screen.width == reference.width, screen.height == reference.height else {
                    throw UIKitIssue.invalid("Runtime viewport changes are not supported yet")
                }
                // ------------------------=
                // FUNC: validateProjection
                // DESC: Rejects properties not represented by the native geometry adapter.
                // ------------------=
                func validateProjection(_ elements: [AppSceneElement]) throws {
                    for item in elements {
                        guard let binding = reference.element(item.id), item.text == binding.text,
                              item.fontSize == binding.fontSize, item.hidden == binding.hidden,
                              item.material == binding.material else {
                            throw UIKitIssue.invalid("Edit this control through its appearance properties: \(item.id)")
                        }
                        try validateProjection(item.children)
                    }
                }
                try validateProjection(screen.elements)
            }
        }
        let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return [StudioFileWrite(url: root.appending(path: "runtime/install/System/app-screens.json"), data: try encoder.encode(document)),
            StudioFileWrite(url: root.appending(path: "assets/ui-design-kit/default/app-screens.bin"), data: try document.runtimeData())]
    }
    // ------------------------=
    // FUNC: didSave
    // DESC: Clears dirty state only after the complete atomic file transaction succeeds.
    // ------------------=
    func didSave() { saved = document }
}
