import AppKit
import XCTest
@testable import InfinityInstallerStudio

final class LoginSceneTests: XCTestCase {
    // ------------------------=
    // FUNC: testLoginPresentationBounds
    // DESC: Rejects invalid native presentation ranges and keeps simulation disabled without device authority.
    // ------------------=
    func testLoginPresentationBounds() throws {
        XCTAssertEqual(NativePreviewLoginStage.allCases.map(\.rawValue), Array(0...5))
        var simulation = NativePreviewSimulation()
        for level in [0, 32767] {
            simulation.loginVoiceLevel = level
            for time in [0, Int(UInt32.max)] {
                simulation.loginVoiceTime = time
                XCTAssertNoThrow(try simulation.loginVoiceArguments())
            }
        }
        simulation.loginVoiceTime = Int(UInt32.max) + 1
        XCTAssertThrowsError(try simulation.loginVoiceArguments())
        simulation.loginVoiceTime = -1
        XCTAssertThrowsError(try simulation.loginVoiceArguments())
        simulation.loginVoiceTime = 0
        for level in [-1, 32768] {
            simulation.loginVoiceLevel = level
            XCTAssertThrowsError(try simulation.loginVoiceArguments())
        }
        simulation.loginVoiceLevel = 1200
        simulation.enabled = false
        XCTAssertTrue(try simulation.loginVoiceArguments().isEmpty)
    }

    // ------------------------=
    // FUNC: testLoginActivityUsesNativePixelsAndAuthoredBounds
    // DESC: Verifies measured level, processing motion, reduced motion and unsaved button geometry through the production login compositor.
    // ------------------=
    @MainActor func testLoginActivityUsesNativePixelsAndAuthoredBounds() async throws {
        let store = TemplateStore()
        store.loginDocument = .factoryLogin()
        store.selectScreenCollection(.login)
        let buttonIndex = try XCTUnwrap(store.loginDocument.screens[0].elements.firstIndex { $0.role == .loginSecurityKey })
        let original = store.loginDocument
        let button = original.screens[0].elements[buttonIndex]
        let runner = NativePreviewRunner(timeout: .seconds(60))
        store.nativePreviewSimulation.loginVoiceStage = .listening
        store.nativePreviewSimulation.loginVoiceLevel = 160
        let low = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        store.nativePreviewSimulation.loginVoiceLevel = 2400
        let high = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        assertChanges(low, high, confinedTo: button.frame)

        store.nativePreviewSimulation.loginVoiceStage = .verifyingVoice
        let checking = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        store.nativePreviewSimulation.loginVoiceTime = 200
        let checkingLater = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        assertChanges(checking, checkingLater, confinedTo: button.frame)
        store.nativePreviewSimulation.loginReducedMotion = true
        let reduced = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        store.nativePreviewSimulation.loginVoiceTime = 700
        let reducedLater = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        XCTAssertEqual(reduced.pixels, reducedLater.pixels)
        XCTAssertEqual(store.loginDocument, original)

        store.selectElement(button.id)
        store.updateSelected { $0.frame.x += 300; $0.frame.y -= 80; $0.surfaceMaterial = .matte }
        let moved = try XCTUnwrap(store.selectedElement)
        store.nativePreviewSimulation.loginVoiceStage = .listening
        store.nativePreviewSimulation.loginVoiceLevel = 160
        let draft = try NativePreviewSnapshot.capture(store, width: 1280, height: 800)
        let decoded = try RuntimeTemplateCodec.decode(draft.template, collection: .login)
        let projected = try XCTUnwrap(decoded.screens[0].elements.first { $0.id == moved.id })
        XCTAssertEqual(projected.frame, moved.frame)
        XCTAssertEqual(projected.surfaceMaterial, .matte)
        XCTAssertEqual(projected.role, button.role)
        let movedLow = try await runner.render(draft)
        store.nativePreviewSimulation.loginVoiceLevel = 2400
        let movedHigh = try await runner.render(NativePreviewSnapshot.capture(store, width: 1280, height: 800))
        assertChanges(movedLow, movedHigh, confinedTo: moved.frame)

        let evidence = try XCTUnwrap(store.projectRoot).appending(path: "builds/validation/login-voice")
        try FileManager.default.createDirectory(at: evidence, withIntermediateDirectories: true)
        for (name, frame) in [("studio-listening-low", low), ("studio-listening-high", high),
                              ("studio-verifying", checking), ("studio-reduced-motion", reduced),
                              ("studio-authored-button", movedHigh)] {
            let bitmap = NSBitmapImageRep(cgImage: try XCTUnwrap(frame.image()))
            try XCTUnwrap(bitmap.representation(using: .png, properties: [:]))
                .write(to: evidence.appending(path: name + ".png"))
        }
    }

    // ------------------------=
    // FUNC: assertChanges
    // DESC: Counts actual changed framebuffer pixels inside and outside the normalized authored button rectangle.
    // ------------------=
    private func assertChanges(_ before: NativePreviewFrame, _ after: NativePreviewFrame, confinedTo rect: CanvasRect,
                               file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(before.width, after.width, file: file, line: line)
        XCTAssertEqual(before.height, after.height, file: file, line: line)
        let left = rect.x * before.width / 1000, top = rect.y * before.height / 1000
        let right = rect.x * 2 + rect.width == 1000 ? before.width - left : (rect.x + rect.width) * before.width / 1000
        let bottom = (rect.y + rect.height) * before.height / 1000
        let a = [UInt8](before.pixels), b = [UInt8](after.pixels)
        guard a.count == b.count else { XCTFail("Framebuffer size changed", file: file, line: line); return }
        var inside = 0, outside = 0
        for offset in stride(from: 0, to: a.count, by: 4) where a[offset..<offset + 4] != b[offset..<offset + 4] {
            let pixel = offset / 4, x = pixel % before.width, y = pixel / before.width
            if x >= left && x < right && y >= top && y < bottom { inside += 1 } else { outside += 1 }
        }
        XCTAssertGreaterThan(inside, 0, file: file, line: line)
        XCTAssertEqual(outside, 0, file: file, line: line)
    }

    // ------------------------=
    // FUNC: testMotionMigrationPreservesIntentionalEdits
    // DESC: Restores missing legacy motion once and retains geometry, deletion and native binding across saves.
    // ------------------=
    func testMotionMigrationPreservesIntentionalEdits() throws {
        var old = InstallerStudioDocument.factoryLogin()
        old.explicitLoginMotion = nil
        old.screens[0].elements.removeAll { $0.role == .progressHero }
        var migrated = old.migratedForLoginMotion()
        let i = try XCTUnwrap(migrated.screens[0].elements.firstIndex { $0.role == .progressHero })
        migrated.screens[0].elements[i].frame.x = 550
        migrated.screens[0].elements[i].opacity = 65
        XCTAssertEqual(migrated.migratedForLoginMotion(), migrated)
        let saved = try JSONDecoder().decode(InstallerStudioDocument.self, from: JSONEncoder().encode(migrated))
        XCTAssertEqual(saved, migrated)
        migrated.screens[0].elements.remove(at: i)
        XCTAssertFalse(migrated.migratedForLoginMotion().screens[0].elements.contains { $0.role == .progressHero })
    }
    // ------------------------=
    // FUNC: testEditableLoginRoundTripAndUndo
    // DESC: Exercises authored authentication layers, undo, binary persistence and protected credential controls.
    // ------------------=
    @MainActor func testEditableLoginRoundTripAndUndo() throws {
        let store = TemplateStore()
        store.loginDocument = .factoryLogin()
        store.selectScreenCollection(.login)
        let original = store.loginDocument
        let image = try XCTUnwrap(store.selectedScreen?.elements.first { $0.codeIdentifier == "loginWordmark" })
        store.selectElement(image.id)
        XCTAssertFalse(store.selectedElementIsRequired)
        store.updateSelected { $0.frame.x = 500; $0.opacity = 60 }
        XCTAssertNotEqual(store.loginDocument, original)
        store.undo()
        XCTAssertEqual(store.loginDocument, original)
        let bytes = try RuntimeTemplateCodec.encode(store.loginDocument, assetRoot: store.projectRoot, collection: .login)
        XCTAssertEqual(try RuntimeTemplateCodec.decode(bytes, collection: .login), original)
        var invalid = original
        let password = try XCTUnwrap(invalid.screens[0].elements.firstIndex { $0.role == .input })
        invalid.screens[0].elements[password].inputVariable = .none
        XCTAssertThrowsError(try TemplateValidator.validate(invalid, for: .login))
    }

    // ------------------------=
    // FUNC: testProductionLoginPixelsFollowEdits
    // DESC: Renders the native login compositor and verifies that hiding decorative artwork changes its actual pixels.
    // ------------------=
    @MainActor func testProductionLoginPixelsFollowEdits() async throws {
        let store = TemplateStore()
        store.loginDocument = .factoryLogin()
        store.selectScreenCollection(.login)
        let runner = NativePreviewRunner(timeout: .seconds(60))
        let frame = try await runner.render(NativePreviewSnapshot.capture(store, width: 1536, height: 1024))
        store.nativePreviewSimulation.loginPhase = 900
        let impact = try await runner.render(NativePreviewSnapshot.capture(store, width: 1536, height: 1024))
        XCTAssertNotEqual(frame.pixels, impact.pixels)
        store.nativePreviewSimulation.loginPhase = 0
        let image = try XCTUnwrap(frame.image())
        let png = try XCTUnwrap(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]))
        try png.write(to: try XCTUnwrap(store.projectRoot).appending(path: "builds/studio-login-preview.png"))
        let index = try XCTUnwrap(store.loginDocument.screens[0].elements.firstIndex { $0.codeIdentifier == "loginWordmark" })
        store.loginDocument.screens[0].elements[index].hidden = true
        let hidden = try await runner.render(NativePreviewSnapshot.capture(store, width: 1536, height: 1024))
        XCTAssertNotEqual(frame.pixels, hidden.pixels)
    }
}
