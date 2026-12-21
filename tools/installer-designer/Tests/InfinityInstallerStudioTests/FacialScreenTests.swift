import AppKit
import XCTest
@testable import InfinityInstallerStudio

final class FacialScreenTests: XCTestCase {
    // ------------------------=
    // FUNC: testSavedWizardMatchesPackagedFacialBindings
    // DESC: Compares every authored facial element and style with the exact compiled OS template.
    // ------------------=
    func testSavedWizardMatchesPackagedFacialBindings() throws {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let source = try JSONDecoder().decode(InstallerStudioDocument.self,
            from: Data(contentsOf: root.appending(path: "assets/boot/configuration-screens.infinityui")))
        let runtime = try RuntimeTemplateCodec.decode(Data(contentsOf: root.appending(path: "assets/boot/configuration-screens.iuit")), collection: .configuration)
        // The compiler resolves authored color tokens through the active UIKit.
        let resolved = try RuntimeTemplateCodec.decode(RuntimeTemplateCodec.encode(source, assetRoot: root, collection: .configuration), collection: .configuration)
        let authored = try XCTUnwrap(resolved.screens.first { $0.id == 9 })
        let compiled = try XCTUnwrap(runtime.screens.first { $0.id == 9 })
        XCTAssertEqual(authored.elements.count, compiled.elements.count)
        for element in authored.elements {
            let actual = try XCTUnwrap(compiled.elements.first { $0.id == element.id })
            let lhs = try JSONSerialization.jsonObject(with: JSONEncoder().encode(element)) as! NSDictionary
            let rhs = try JSONSerialization.jsonObject(with: JSONEncoder().encode(actual)) as! NSDictionary
            let differences = lhs.allKeys.compactMap { key -> String? in
                guard let key = key as? String else { return nil }
                return (lhs[key] as? NSObject) == (rhs[key] as? NSObject) ? nil : key
            }
            XCTAssertTrue(element == actual, "\(element.codeIdentifier): \(differences)")
        }
    }
    // ------------------------=
    // FUNC: testGuideAndWorkspaceRemainSeparatedAfterCodecRoundTrip
    // DESC: Checks editable runtime bindings keep the guide left and every enrollment action right.
    // ------------------=
    func testGuideAndWorkspaceRemainSeparatedAfterCodecRoundTrip() throws {
        let original = InstallerStudioDocument.factoryConfiguration()
        let document = try RuntimeTemplateCodec.decode(RuntimeTemplateCodec.encode(original, collection: .configuration), collection: .configuration)
        let screen = try XCTUnwrap(document.screens.first { $0.id == 9 })
        let panel = try XCTUnwrap(screen.elements.first { $0.codeIdentifier == "facePanel" }).frame
        let mask = try XCTUnwrap(screen.elements.first { $0.codeIdentifier == "faceMesh" }).frame
        XCTAssertGreaterThanOrEqual(mask.x, panel.x)
        XCTAssertLessThanOrEqual(mask.x + mask.width, panel.x + panel.width)
        XCTAssertGreaterThanOrEqual(mask.y, panel.y)
        XCTAssertLessThanOrEqual(mask.y + mask.height, panel.y + panel.height)
        for id in ["faceName", "facePreview", "facePhoto0", "facePhoto1", "facePhoto2", "faceBack", "faceSkip", "facePrimary"] {
            let element = try XCTUnwrap(screen.elements.first { $0.codeIdentifier == id })
            XCTAssertGreaterThan(element.frame.x, panel.x + panel.width)
            XCTAssertFalse(element.hidden)
        }
        XCTAssertEqual(document, original)
    }
    // ------------------------=
    // FUNC: testMigrationPreservesExistingScreensAndEdits
    // DESC: Verifies both biometric scenes are appended without replacing authored layouts or later edits.
    // ------------------=
    func testMigrationPreservesExistingScreensAndEdits() throws {
        var old = InstallerStudioDocument.factoryConfiguration()
        old.screens.removeLast(2)
        old.screens[0].title = "My welcome screen"
        var migrated = old.migratedForFacialEnrollment()
        XCTAssertEqual(Array(migrated.screens.prefix(8)), old.screens)
        let title = try XCTUnwrap(migrated.screens[8].elements.firstIndex { $0.role == .title })
        migrated.screens[8].elements[title].frame.x = 43
        let voiceTitle = try XCTUnwrap(migrated.screens[9].elements.firstIndex { $0.role == .title })
        migrated.screens[9].elements[voiceTitle].frame.x = 47
        XCTAssertEqual(migrated.migratedForFacialEnrollment(), migrated)
        try TemplateValidator.validate(migrated, for: .configuration)
        XCTAssertEqual(try RuntimeTemplateCodec.decode(RuntimeTemplateCodec.encode(migrated, collection: .configuration),
            collection: .configuration), migrated)
    }

    // ------------------------=
    // FUNC: testNativeFacialPixelsFollowAuthoredEdits
    // DESC: Exercises production illustration visibility and control geometry through Studio, saving a reviewable screenshot.
    // ------------------=
    @MainActor func testNativeFacialPixelsFollowAuthoredEdits() async throws {
        let store = TemplateStore()
        store.configurationDocument = .factoryConfiguration()
        store.selectScreenCollection(.configuration, screen: 9)
        let runner = NativePreviewRunner(timeout: .seconds(60))
        let original = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        let image = try XCTUnwrap(original.image())
        let png = try XCTUnwrap(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
        try png.write(to: try XCTUnwrap(store.projectRoot).appending(path: "builds/studio-facial-preview.png"))
        let mesh = try XCTUnwrap(store.selectedScreen?.elements.first { $0.codeIdentifier == "faceMesh" })
        store.selectElement(mesh.id)
        store.updateSelected { $0.hidden = true }
        let hidden = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        XCTAssertNotEqual(original.pixels, hidden.pixels)
        store.undo()
        let button = try XCTUnwrap(store.selectedScreen?.elements.first { $0.role == .primaryButton })
        store.selectElement(button.id)
        store.toggleElementLock(button.id)
        store.updateSelected { $0.frame.x = 600; $0.frame.width = 270 }
        let moved = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        XCTAssertNotEqual(original.pixels, moved.pixels)
        store.undo()
        let restored = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        XCTAssertEqual(restored.pixels, original.pixels)
    }

    // ------------------------=
    // FUNC: testNativeVoicePixelsFollowAuthoredEdits
    // DESC: Verifies voice enrollment selection, WYSIWYG geometry, undo and runtime serialization preserve editable controls.
    // ------------------=
    @MainActor func testNativeVoicePixelsFollowAuthoredEdits() async throws {
        let store = TemplateStore()
        store.configurationDocument = .factoryConfiguration()
        store.selectScreenCollection(.configuration, screen: 10)
        let runner = NativePreviewRunner(timeout: .seconds(60))
        let original = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        let image = try XCTUnwrap(original.image())
        let png = try XCTUnwrap(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
        try png.write(to: try XCTUnwrap(store.projectRoot).appending(path: "builds/studio-voice-preview.png"))
        let sprite = try XCTUnwrap(store.selectedScreen?.elements.first { $0.codeIdentifier == "voiceSprite" })
        store.selectElement(sprite.id)
        store.updateSelected { $0.frame.x -= 30 }
        let moved = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        XCTAssertNotEqual(original.pixels, moved.pixels)
        let encoded = try RuntimeTemplateCodec.encode(store.configurationDocument, collection: .configuration)
        XCTAssertEqual(try RuntimeTemplateCodec.decode(encoded, collection: .configuration), store.configurationDocument)
        store.undo()
        let restored = try await runner.render(NativePreviewSnapshot.capture(store, width: 1600, height: 900))
        XCTAssertEqual(restored.pixels, original.pixels)
    }
}
