import AppKit
import XCTest
@testable import InfinityInstallerStudio

final class AIGalaxyPreviewTests: XCTestCase {
    private let galaxyPath = "assets/ui-design-kit/default/ai-galaxy-glass.bmp"
    private var repository: URL {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        return root
    }

    // ------------------------=
    // FUNC: testGalaxyDraftReachesNativeAIBackgroundWithoutChangingBindings
    // DESC: Imports an unsaved UIKit replacement into an isolated project and observes native scene-three pixels while all control bindings remain byte-identical.
    // ------------------=
    @MainActor func testGalaxyDraftReachesNativeAIBackgroundWithoutChangingBindings() async throws {
        let root = try fixtureRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let store = TemplateStore(projectRoot: root)
        store.desktopDocument = .factoryDesktop()
        store.selectScreenCollection(.desktop, screen: 3)
        let originalDocument = store.desktopDocument
        let panel = try XCTUnwrap(store.selectedScreen?.elements.first { $0.role == .console })
        XCTAssertEqual(panel.surfaceMaterial, .authored)
        XCTAssertEqual(panel.surfaceCorners, .authored)
        XCTAssertEqual(panel.cornerRadius, 10)
        XCTAssertTrue(panel.imageAsset.isEmpty)
        let controls = try XCTUnwrap(store.selectedScreen).elements.filter { (65...71).contains($0.role.rawValue) }
        XCTAssertEqual(Set(controls.map { $0.role.rawValue }), Set(65...71))
        let source = try Data(contentsOf: root.appending(path: galaxyPath))
        let before = try NativePreviewSnapshot.capture(store, width: 1280, height: 900)
        XCTAssertEqual(before.kind, "desktop")
        XCTAssertEqual(before.screen, 3)
        XCTAssertEqual(try XCTUnwrap(before.assets.first { $0.names == [galaxyPath] }).bytes, source)
        let renderer = NativePreviewRunner(executableOverride: repository.appending(path:
            "builds/.studio-work/behavior-tests/infinity-studio-native-renderer"), timeout: .seconds(60))
        let normal = try await renderer.render(before)

        let asset = try XCTUnwrap(store.uiKit.assets.first { $0.target == galaxyPath })
        XCTAssertEqual(asset.width, 512)
        XCTAssertEqual(asset.height, 768)
        let upload = root.appending(path: "replacement.png")
        try replacementPNG().write(to: upload)
        try store.uiKit.importAsset(from: upload, for: asset)
        XCTAssertTrue(store.uiKit.isDirty)
        XCTAssertFalse(FileManager.default.fileExists(atPath: root.appending(path: "assets/ui-design-kit/uikit.infinityui").path))
        let draft = try NativePreviewSnapshot.capture(store, width: 1280, height: 900)
        let projected = try XCTUnwrap(draft.assets.first { $0.names == [galaxyPath] })
        XCTAssertEqual(draft.assets.filter { $0.names.contains(galaxyPath) }.count, 1)
        XCTAssertNotEqual(projected.bytes, source)
        XCTAssertTrue(NativeBitmapEncoder.supportedBitmap(projected.bytes))
        let replacement = try XCTUnwrap(store.uiKit.document.overrides.first { $0.id == asset.id })
        XCTAssertEqual(projected.bytes, try NativeBitmapEncoder.read(root.appending(path: replacement.source)))
        XCTAssertEqual(draft.template, before.template)
        XCTAssertEqual(draft.styles, before.styles)
        XCTAssertEqual(store.desktopDocument, originalDocument)
        XCTAssertEqual(try XCTUnwrap(store.selectedScreen).elements.filter { (65...71).contains($0.role.rawValue) }, controls)
        let changed = try await renderer.render(draft)
        XCTAssertNotEqual(changed.pixels, normal.pixels)
        XCTAssertEqual(changed.width, normal.width)
        XCTAssertEqual(changed.height, normal.height)
        XCTAssertEqual(try Data(contentsOf: root.appending(path: galaxyPath)), source)

        store.uiKit.undo()
        let restored = try NativePreviewSnapshot.capture(store, width: 1280, height: 900)
        XCTAssertEqual(restored, before)
        let restoredFrame = try await renderer.render(restored)
        XCTAssertEqual(restoredFrame.pixels, normal.pixels)
        let evidence = repository.appending(path: "builds/validation/ai-galaxy-widget")
        try FileManager.default.createDirectory(at: evidence, withIntermediateDirectories: true)
        for (name, frame) in [("studio-native-default.png", normal), ("studio-native-draft.png", changed)] {
            let bitmap = NSBitmapImageRep(cgImage: try XCTUnwrap(frame.image()))
            try XCTUnwrap(bitmap.representation(using: .png, properties: [:])).write(to: evidence.appending(path: name))
        }
    }

    // ------------------------=
    // FUNC: fixtureRoot
    // DESC: Copies only required desktop and preview assets into a disposable repository-owned project, leaving authored files untouched.
    // ------------------=
    private func fixtureRoot() throws -> URL {
        let root = repository.appending(path: "builds/validation/ai-galaxy-widget/studio-fixture-\(UUID().uuidString)")
        let document = InstallerStudioDocument.factoryDesktop()
        var paths = Set(document.screens.flatMap(\.elements).map(\.imageAsset).filter { !$0.isEmpty })
        paths.formUnion([
            "build-kit.toml", galaxyPath, "assets/ui-design-kit/default/eclipse-precision-v1.rgba",
            "assets/ui-design-kit/default/eclipse-access-glyphs-v1.rgba",
            "assets/ui-design-kit/default/ai-window-tab-v1.rgba",
            "assets/ui-design-kit/default/window-controls-v1.rgba",
            "assets/ui-design-kit/default/window-control-styles-v1.rgba"
        ])
        for path in paths.sorted() {
            let destination = root.appending(path: path)
            try FileManager.default.createDirectory(at: destination.deletingLastPathComponent(), withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: repository.appending(path: path), to: destination)
        }
        return root
    }

    // ------------------------=
    // FUNC: replacementPNG
    // DESC: Produces deterministic synthetic test pixels that visibly distinguish the unsaved background from the galaxy artwork.
    // ------------------=
    private func replacementPNG() throws -> Data {
        let bytes = Data(Array(repeating: [UInt8(100), 24, 68, 255], count: 512 * 768).flatMap { $0 })
        let provider = try XCTUnwrap(CGDataProvider(data: bytes as CFData))
        let image = try XCTUnwrap(CGImage(width: 512, height: 768, bitsPerComponent: 8, bitsPerPixel: 32,
            bytesPerRow: 512 * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
            decode: nil, shouldInterpolate: false, intent: .defaultIntent))
        return try XCTUnwrap(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
    }
}
