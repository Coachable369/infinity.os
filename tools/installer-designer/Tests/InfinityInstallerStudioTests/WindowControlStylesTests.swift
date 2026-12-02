import XCTest
import SwiftUI
@testable import InfinityInstallerStudio

final class WindowControlStylesTests: XCTestCase {
    // ------------------------=
    // FUNC: testPickerRowsRenderAuthoredAndTenFamilies
    // DESC: Captures the real selectable row component and every required state at its actual popover width for visual review.
    // ------------------=
    @MainActor func testPickerRowsRenderAuthoredAndTenFamilies() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        let store = UIKitStore(projectRoot: root)
        XCTAssertNotNil(WindowControlPreviewImage.image(store: store, preset: nil, state: 0))
        for preset in WindowControlPreset.allCases { for state in 0..<3 {
            XCTAssertNotNil(WindowControlPreviewImage.image(store: store, preset: preset, state: state))
        } }
        let view = VStack(alignment: .leading, spacing: 8) {
            Text("Window controls").font(.headline)
            WindowControlStyleRow(store: store, preset: nil, selected: false, focused: false)
            ForEach(WindowControlPreset.allCases) { preset in
                WindowControlStyleRow(store: store, preset: preset, selected: preset == .optical, focused: preset == .optical)
            }
        }.padding(16).frame(width: 388).background(InfinityUIKit.Palette.nativePanel)
            .environment(\.colorScheme, .dark)
        let renderer = ImageRenderer(content: view)
        renderer.scale = 2
        let image = try XCTUnwrap(renderer.cgImage)
        XCTAssertEqual(image.width, 776)
        let folder = root.appending(path: "builds/validation/window-control-styles")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let bitmap = NSBitmapImageRep(cgImage: image)
        try XCTUnwrap(bitmap.representation(using: .png, properties: [:]))
            .write(to: folder.appending(path: "studio-picker-rows.png"))
    }

    // ------------------------=
    // FUNC: testPreviewSamplesEqualProductionAtBothScales
    // DESC: Compares every preview sample against the raw production sampler fixture for all ten families and three states.
    // ------------------=
    func testPreviewSamplesEqualProductionAtBothScales() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        let atlas = try XCTUnwrap(WindowControlAtlas(data: Data(contentsOf: root.appending(path: WindowControlAtlas.themedTarget)), themed: true))
        let native = try Data(contentsOf: root.appending(path: "build/validation/window-control-styles-samples.rgba"))
        XCTAssertEqual(native.count, 405_600)
        var sampled = Data()
        sampled.reserveCapacity(native.count)
        for material in 4...13 { for state in 0..<3 { for size in [26, 52] {
            for y in 0..<size { for x in 0..<size {
                let pixel = atlas.pixel(size: size, x: x, y: y, state: state, material: material, primary: 0, accent: 0)
                sampled.append(contentsOf: [pixel.red, pixel.green, pixel.blue, pixel.alpha])
            } }
        } } }
        XCTAssertEqual(sampled, native)
    }

    // ------------------------=
    // FUNC: testLegacyDocumentsPreserveAllRecipesAndAuthoredControls
    // DESC: Migrates six, seven and eight-record documents in memory while keeping every existing surface byte and color unchanged.
    // ------------------=
    func testLegacyDocumentsPreserveAllRecipesAndAuthoredControls() throws {
        for count in 6...8 {
            var document = UIKitDocument()
            document.colors[6] = 0xff1467ab
            for index in 0..<count {
                document.styles[index] = UIKitSurfaceStyle(material: .glass, corners: .rounded,
                    radius: index + 1, fill: 0xff123400 + UInt32(index), border: 0xff778899)
            }
            var object = try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(document)) as? [String: Any])
            let original = Array(document.styles.prefix(count))
            object["styles"] = Array(try XCTUnwrap(object["styles"] as? [[String: Any]]).prefix(count))
            let migrated = try JSONDecoder().decode(UIKitDocument.self, from: JSONSerialization.data(withJSONObject: object))
            XCTAssertEqual(migrated.styles.count, 9)
            XCTAssertEqual(Array(migrated.styles.prefix(count)), original)
            XCTAssertEqual(migrated.styles[8], .authored)
            XCTAssertEqual(migrated.colors, document.colors)
            let binary = try migrated.runtimeStyles()
            XCTAssertEqual(binary.count, 120)
            XCTAssertEqual(Array(binary[8..<12]), [1, 0, 9, 0])
            XCTAssertEqual(binary[108], 0)
        }
    }

    // ------------------------=
    // FUNC: testTenFamiliesMatchButtonIDsAndRejectUnsupportedControls
    // DESC: Keeps the shared material mapping exact and prevents unrelated frame recipes from becoming window-control selections.
    // ------------------=
    func testTenFamiliesMatchButtonIDsAndRejectUnsupportedControls() throws {
        XCTAssertEqual(WindowControlPreset.allCases.map(\.rawValue), Array(4...13))
        for (preset, button) in zip(WindowControlPreset.allCases, GlassButtonPreset.modern.prefix(10)) {
            XCTAssertEqual(preset.material, button.style.material)
            var document = UIKitDocument()
            document.styles[8] = preset.style
            XCTAssertEqual(try document.runtimeStyles()[108], UInt8(preset.rawValue))
        }
        var invalid = UIKitDocument()
        invalid.styles[8].material = .frame0
        XCTAssertThrowsError(try invalid.runtimeStyles())
    }

    // ------------------------=
    // FUNC: testSelectionSaveReloadUndoAndDefaultAreIndependent
    // DESC: Exercises the actual store and saved runtime record while preserving unrelated dirty palette and button changes.
    // ------------------=
    @MainActor func testSelectionSaveReloadUndoAndDefaultAreIndependent() throws {
        let root = try fixtureRoot()
        defer { try? FileManager.default.removeItem(at: root) }
        let store = UIKitStore(projectRoot: root)
        store.setColor(.accent, argb: 0xff2877ab)
        store.applyButtonPreset(.carbon)
        let before = store.document
        store.applyWindowControlPreset(.porcelain)
        XCTAssertEqual(store.windowControlPreset, .porcelain)
        XCTAssertEqual(Array(store.document.styles.prefix(8)), Array(before.styles.prefix(8)))
        XCTAssertEqual(store.document.colors, before.colors)
        store.undo()
        XCTAssertEqual(store.document, before)
        store.redo()
        try store.save()
        let loaded = UIKitStore(projectRoot: root)
        XCTAssertEqual(loaded.document, store.document)
        XCTAssertEqual(loaded.windowControlPreset, .porcelain)
        let bytes = try Data(contentsOf: root.appending(path: "assets/ui-design-kit/default/uikit-styles.bin"))
        XCTAssertEqual(bytes, try store.document.runtimeStyles())
        XCTAssertEqual(bytes[108], 8)
        loaded.applyWindowControlPreset(nil)
        XCTAssertNil(loaded.windowControlPreset)
        XCTAssertEqual(loaded.document.styles[8], .authored)
        XCTAssertEqual(Array(loaded.document.styles.prefix(8)), Array(before.styles.prefix(8)))
        loaded.undo()
        XCTAssertEqual(loaded.windowControlPreset, .porcelain)
    }

    // ------------------------=
    // FUNC: testAreaFilterPreservesColorAndExcludesTransparentRGB
    // DESC: Verifies weighted color and alpha at a scaled edge and isolates all thirty family/state cells.
    // ------------------=
    func testAreaFilterPreservesColorAndExcludesTransparentRGB() throws {
        var bytes = Data(count: 10 * 3 * 96 * 96 * 4)
        for cell in 0..<30 {
            let offset = cell * 96 * 96 * 4
            bytes[offset] = UInt8(cell + 10); bytes[offset + 1] = 40; bytes[offset + 2] = 80; bytes[offset + 3] = 128
            bytes[offset + 4] = 255; bytes[offset + 5] = 255; bytes[offset + 6] = 255
        }
        let atlas = try XCTUnwrap(WindowControlAtlas(data: bytes, themed: true))
        for material in 4...13 { for state in 0..<3 {
            let pixel = atlas.pixel(size: 48, x: 0, y: 0, state: state, material: material, primary: 0xffffff, accent: 0xffffff)
            XCTAssertEqual(pixel, WindowControlPixel(red: UInt8((material - 4) * 3 + state + 10), green: 40, blue: 80, alpha: 32))
            XCTAssertEqual(atlas.pixel(size: 48, x: 1, y: 0, state: state, material: material, primary: 0, accent: 0), .init())
        } }
        XCTAssertNil(WindowControlAtlas(data: bytes.dropLast(), themed: true))
        XCTAssertEqual(atlas.pixel(size: 0, x: 0, y: 0, state: 0, material: 4, primary: 0, accent: 0), .init())
        XCTAssertEqual(atlas.pixel(size: 26, x: 26, y: 0, state: 0, material: 4, primary: 0, accent: 0), .init())
    }

    // ------------------------=
    // FUNC: testGroupGeometryAndLiveGlyphContrast
    // DESC: Checks fixed control gutters and live glyph pixels at both scales, including dark Porcelain glyphs on a dark source sample.
    // ------------------=
    func testGroupGeometryAndLiveGlyphContrast() throws {
        let atlas = try XCTUnwrap(WindowControlAtlas(data: Data(count: 10 * 3 * 96 * 96 * 4), themed: true))
        for scale in 1...2 {
            let width = 94 * scale, size = 26 * scale
            let bytes = try XCTUnwrap(atlas.group(state: 0, material: 8, primary: 0, accent: 0, scale: scale))
            XCTAssertEqual(bytes.count, width * size * 4)
            for y in 0..<size { for x in 26 * scale..<34 * scale {
                XCTAssertEqual(bytes[(y * width + x) * 4 + 3], 0)
            } }
            let center = ((size / 2) * width + size / 2) * 4
            XCTAssertEqual(Array(bytes[center..<center + 4]), [15, 25, 36, 255])
            let closeCenter = ((size / 2) * width + 68 * scale + size / 2) * 4
            XCTAssertEqual(Array(bytes[closeCenter..<closeCenter + 4]), [15, 25, 36, 255])
        }
        XCTAssertNil(atlas.group(state: 0, material: 4, primary: 0, accent: 0, scale: 0))
        XCTAssertEqual(WindowControlPixel(red: 250, green: 250, blue: 250, alpha: 255).glyph(material: 4).red, 15)
        XCTAssertEqual(WindowControlPixel().glyph(material: 4).red, 226)
    }

    // ------------------------=
    // FUNC: fixtureRoot
    // DESC: Creates disposable project data only beneath the repository-owned validation directory.
    // ------------------=
    private func fixtureRoot() throws -> URL {
        var repository = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { repository.deleteLastPathComponent() }
        let root = repository.appending(path: "builds/validation/studio-window-controls/\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root.appending(path: "assets/ui-design-kit/default"), withIntermediateDirectories: true)
        return root
    }
}
