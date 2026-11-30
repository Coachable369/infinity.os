import Foundation
import XCTest
@testable import InfinityInstallerStudio

final class AppSceneTests: XCTestCase {
    // ------------------------=
    // FUNC: testProductionPreviewSelection
    // DESC: Checks draft screen dispatch for terminal search, task forms and unsupported screens.
    // ------------------=
    func testProductionPreviewSelection() throws {
        XCTAssertEqual(try NativePreviewSnapshot.applicationScreenIndex(app: "editor", screen: "workspace", searching: true), 2)
        XCTAssertEqual(try NativePreviewSnapshot.applicationScreenIndex(app: "terminal", screen: "workspace", searching: true), 2)
        XCTAssertEqual(try NativePreviewSnapshot.applicationScreenIndex(app: "terminal", screen: "preferences", searching: true), 1)
        XCTAssertEqual(try NativePreviewSnapshot.applicationScreenIndex(app: "tasks", screen: "scheduled-edit-compact", searching: false), 14)
        XCTAssertThrowsError(try NativePreviewSnapshot.applicationScreenIndex(app: "tasks", screen: "scheduled-edit-other", searching: false))
    }

    // ------------------------=
    // FUNC: fixture
    // DESC: Constructs isolated bound controls without presenting a preview fixture as a shipped screen.
    // ------------------=
    private func fixture() -> AppSceneDocument {
        AppSceneDocument(apps: [AppSceneApplication(id: "memory", screens: [
            AppScene(id: "library", title: "Library", width: 1000, height: 700, elements: [
                AppSceneElement(id: "menu", title: "Menu", kind: .panel,
                    frame: AppSceneRect(x: 0, y: 0, width: 1000, height: 36),
                    anchors: ["left", "right", "top"], locked: true),
                AppSceneElement(id: "library", title: "Library", kind: .panel,
                    frame: AppSceneRect(x: 16, y: 100, width: 968, height: 580),
                    anchors: ["left", "right", "top", "bottom"], children: [
                        AppSceneElement(id: "library.save", title: "Save", kind: .button,
                            frame: AppSceneRect(x: 800, y: 520, width: 140, height: 40),
                            anchors: ["right", "bottom"], text: "Save")])])])])
    }

    // ------------------------=
    // FUNC: completeFixture
    // DESC: Supplies isolated full-catalog fixtures for the publication coverage gate, not runtime acceptance.
    // ------------------=
    private func completeFixture() -> AppSceneDocument {
        let screens = fixture().apps[0].screens
        return AppSceneDocument(apps: AppDesign.catalog.map { AppSceneApplication(id: $0.0, screens: screens) })
    }

    // ------------------------=
    // FUNC: testShippedBindingsEncodeExactly
    // DESC: Validates the installed authoring catalog and its byte-identical native geometry payload.
    // ------------------=
    func testShippedBindingsEncodeExactly() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let source = try Data(contentsOf: root.appending(path: "runtime/install/System/app-screens.json"))
        let registry = try Data(contentsOf: root.appending(path: "assets/ui-design-kit/default/app-screen-bindings.json"))
        let document = try JSONDecoder().decode(AppSceneDocument.self, from: source)
        try document.validateBindings(against: JSONDecoder().decode(AppSceneDocument.self, from: registry))
        XCTAssertEqual(try document.runtimeData(), try Data(contentsOf: root.appending(path: "assets/ui-design-kit/default/app-screens.bin")))
    }

    // ------------------------=
    // FUNC: testIncompleteCatalogCannotPublish
    // DESC: Rejects empty and partial inventories while allowing a complete validated catalog.
    // ------------------=
    func testIncompleteCatalogCannotPublish() throws {
        XCTAssertThrowsError(try AppSceneDocument(apps: []).validateCoverage())
        XCTAssertThrowsError(try fixture().validateCoverage())
        XCTAssertNoThrow(try completeFixture().validateCoverage())
        var invalid = completeFixture()
        invalid.apps[0].screens.removeAll()
        XCTAssertThrowsError(try invalid.validateCoverage())
    }

    // ------------------------=
    // FUNC: testResizePreservesHeaderAndAnchors
    // DESC: Checks menu height, fixed control size and content expansion across restored and maximized viewports.
    // ------------------=
    func testResizePreservesHeaderAndAnchors() throws {
        let screen = fixture().apps[0].screens[0]
        let menu = try XCTUnwrap(screen.element("menu"))
        let body = try XCTUnwrap(screen.element("library"))
        let button = try XCTUnwrap(screen.element("library.save"))
        let expanded = CGSize(width: 1600, height: 1000)
        XCTAssertEqual(menu.resolved(from: screen.size, to: expanded), AppSceneRect(x: 0, y: 0, width: 1600, height: 36))
        let content = body.resolved(from: screen.size, to: expanded)
        XCTAssertEqual(content, AppSceneRect(x: 16, y: 100, width: 1568, height: 880))
        XCTAssertEqual(button.resolved(from: CGSize(width: 968, height: 580),
            to: CGSize(width: content.width, height: content.height)),
            AppSceneRect(x: 1400, y: 820, width: 140, height: 40))
        XCTAssertEqual(menu.resolved(from: screen.size, to: screen.size), menu.frame)
        XCTAssertEqual(button.fontSize, 16)
        XCTAssertEqual(button.resolved(from: CGSize(width: 968, height: 580),
            to: CGSize(width: 20, height: 10)), AppSceneRect(x: 0, y: 0, width: 20, height: 10))
        XCTAssertEqual(menu.resolved(from: screen.size, to: CGSize(width: 20, height: 10)),
            AppSceneRect(x: 0, y: 0, width: 20, height: 10))
    }

    // ------------------------=
    // FUNC: testBindingValidationRejectsDetachedControls
    // DESC: Prevents unknown callbacks, reparented controls, missing screens and changes to required chrome.
    // ------------------=
    func testBindingValidationRejectsDetachedControls() throws {
        let reference = fixture()
        var changed = reference
        changed.apps[0].screens[0].edit("library.save") { $0.frame.x = 700; $0.text = "Save fact" }
        XCTAssertNoThrow(try changed.validateBindings(against: reference))
        changed.apps[0].screens[0].edit("library.save") { $0.id = "unregistered" }
        XCTAssertThrowsError(try changed.validateBindings(against: reference))
        changed = reference
        changed.apps[0].screens[0].edit("menu") { $0.frame.height = 80 }
        XCTAssertThrowsError(try changed.validateBindings(against: reference))
        changed = reference
        changed.apps[0].screens.removeAll()
        XCTAssertThrowsError(try changed.validateBindings(against: reference))
        changed = reference
        let child = changed.apps[0].screens[0].elements[1].children.removeLast()
        changed.apps[0].screens[0].elements.append(child)
        XCTAssertThrowsError(try changed.validateBindings(against: reference))
    }

    // ------------------------=
    // FUNC: testInvalidGeometryAndDuplicateBindings
    // DESC: Rejects out-of-parent controls and duplicate identities before writing a scene.
    // ------------------=
    func testInvalidGeometryAndDuplicateBindings() throws {
        var document = fixture()
        document.apps[0].screens[0].edit("library.save") { $0.frame.x = 950 }
        XCTAssertThrowsError(try document.validate())
        document = fixture()
        document.apps[0].screens[0].edit("library.save") { $0.id = "menu" }
        XCTAssertThrowsError(try document.validate())
    }

    // ------------------------=
    // FUNC: testEditUndoAndReload
    // DESC: Verifies one gesture is one undo transaction, locked chrome stays fixed, and saved bindings survive reload.
    // ------------------=
    @MainActor func testEditUndoAndReload() throws {
        let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
            .appending(path: "build/tmp/app-scene-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: root) }
        let source = root.appending(path: "runtime/install/System/app-screens.json")
        let registry = root.appending(path: "assets/ui-design-kit/default/app-screen-bindings.json")
        for file in [source, registry] {
            try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
            try JSONEncoder().encode(completeFixture()).write(to: file)
        }
        let store = AppSceneStore(root: root)
        let before = store.document
        store.edit(app: "memory", screen: "library", element: "menu") { $0.frame.height = 100 }
        XCTAssertEqual(store.document, before)
        XCTAssertFalse(store.canUndo)
        store.edit(app: "memory", screen: "library", element: "library.save") {
            $0.frame.x = 720
            $0.appearance = AppControlAppearance(caption: "Keep fact", family: "IBM Plex Mono", pixels: 22, surface: "primary")
        }
        let edited = store.document
        store.edit(app: "memory", screen: "library", element: "library.save") { $0.frame.width = 4000 }
        XCTAssertEqual(store.document, edited)
        XCTAssertNotNil(store.editError)
        XCTAssertTrue(store.isDirty)
        store.undo(); XCTAssertEqual(store.document, before)
        store.redo(); XCTAssertEqual(store.document, edited)
        let writes = try store.prepareSave(root: root)
        XCTAssertEqual(writes.count, 2)
        try writes[0].data.write(to: source)
        store.didSave()
        XCTAssertFalse(store.isDirty)
        XCTAssertEqual(AppSceneStore(root: root).document, edited)
        store.edit(app: "memory", screen: "library", element: "library.save") { $0.text = "Unsupported label" }
        XCTAssertThrowsError(try store.prepareSave(root: root))
        store.undo()
        XCTAssertNoThrow(try store.prepareSave(root: root))
        try FileManager.default.removeItem(at: registry)
        XCTAssertThrowsError(try store.prepareSave(root: root))
    }
    // ------------------------=
    // FUNC: testNativeBindingArtifact
    // DESC: Verifies native binding geometry and anchors without leaving an unused binary in the source tree.
    // ------------------=
    func testNativeBindingArtifact() throws {
        var document = fixture()
        document.apps[0].screens[0].edit("library.save") { $0.frame.x = 720 }
        let data = try document.runtimeData()
        XCTAssertEqual(data.count, 8 + 3 * 128)
        let record = 8 + 2 * 128
        XCTAssertEqual(data[record + 1], 10) // Right and bottom anchors.
        let values = stride(from: record + 2, to: record + 14, by: 2).map {
            Int(data[$0]) | (Int(data[$0 + 1]) << 8)
        }
        XCTAssertEqual(values, [968, 580, 720, 520, 140, 40])
    }

}
