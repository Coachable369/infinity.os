import Foundation

extension InstallerStudioDocument {
    // ------------------------=
    // FUNC: migratedForFacialEnrollment
    // DESC: Appends the runtime facial screen without renumbering or replacing existing authored screens.
    // ------------------=
    func migratedForFacialEnrollment() -> InstallerStudioDocument {
        var result = self
        if result.screens.count == 8 { result.screens.append(Self.facialEnrollmentScreen()) }
        if result.screens.count == 9 { result.screens.append(Self.voiceEnrollmentScreen()) }
        return result
    }

    // ------------------------=
    // FUNC: facialEnrollmentScreen
    // DESC: Defines editable native enrollment bindings; camera and mesh layers retain their live behavior.
    // ------------------=
    static func facialEnrollmentScreen() -> InstallerScreenTemplate {
        var elements: [StudioElement] = []
        // ------------------------=
        // FUNC: add
        // DESC: Creates a stable typed screen binding using the shared Precision component palette.
        // ------------------=
        func add(_ name: String, _ identifier: String, _ kind: StudioElementKind,
                 _ role: StudioElementRole, _ x: Int, _ y: Int, _ w: Int, _ h: Int,
                 _ text: String = "", _ size: Int = 20, _ image: String = "") {
            var item = StudioElement.make(name: name, kind: kind, role: role,
                codeIdentifier: identifier, frame: CanvasRect(x: x, y: y, width: w, height: h),
                text: text, locked: role == .backButton || role == .primaryButton,
                zIndex: elements.count)
            item.id = UUID(uuidString: String(format: "FAC10000-0000-4000-8000-%012X", elements.count + 1))!
            item.fontSize = size
            item.imageAsset = image
            if !image.isEmpty { item.imageFit = (identifier == "faceSprite" || identifier.hasPrefix("facePoseGuide")) ? .fit : .legacy }
            if identifier.hasPrefix("facePoseGuide"), let slot = Int(identifier.suffix(1)) {
                item.crop = ImageCrop(left: [0,33,67][slot], top: 0, right: [67,33,0][slot], bottom: 0)
            }
            if identifier == "faceName" { item.inputVariable = .facialProfileName }
            if kind == .panel || kind == .console || kind == .button {
                item.surfaceMaterial = .glass
                item.surfaceCorners = .rounded
                item.cornerRadius = 14
            }
            if identifier == "facePanel" {
                item.fill = StudioColor(red: 7, green: 23, blue: 48, alpha: 190)
                item.cornerRadius = 20
            } else if identifier == "faceWorkspace" {
                item.fill = StudioColor(red: 7, green: 20, blue: 40, alpha: 210)
                item.border.alpha = 0
            } else if identifier.hasPrefix("facePhotoCard") || identifier == "facePreviewCard" {
                item.fill = StudioColor(red: 10, green: 32, blue: 60, alpha: 135)
            } else if identifier == "facePrimary" {
                item.fill = StudioColor(red: 35, green: 107, blue: 255, alpha: 255)
            }
            if ["facePreview", "facePhoto0", "facePhoto1", "facePhoto2"].contains(identifier) {
                item.fill.alpha = 0
                item.border.alpha = 0
            }
            elements.append(item)
        }
        add("First-Boot Background", "firstBootBackground", .image, .masthead, 0, 0, 1000, 1000, "", 19, "installer-assets/Glossy-Blue-Infinity-Wave-Wallpaper-2.png")
        add("facePanel", "facePanel", .console, .console, 40, 90, 340, 840, "", 20, "")
        add("Enrollment workspace", "faceWorkspace", .panel, .decoration, 400, 90, 575, 840, "", 20, "")
        add("faceEyebrow", "faceEyebrow", .text, .decoration, 415, 105, 550, 25, "FACIAL SIGN-IN", 20, "")
        add("faceTitle", "faceTitle", .text, .title, 415, 140, 550, 55, "Set up facial sign-in", 40, "")
        add("faceSubtitle", "faceSubtitle", .text, .decoration, 415, 195, 550, 40, "Capture three views, then verify your identity.", 24, "")
        add("facePreview", "facePreviewCard", .panel, .decoration, 415, 260, 280, 285, "", 20, "")
        add("facePreview", "facePreview", .panel, .decoration, 425, 300, 260, 235, "", 20, "")
        add("facePreviewLabel", "facePreviewLabel", .text, .decoration, 428, 270, 250, 26, "Live camera", 18, "")
        add("faceGuidance", "faceGuidance", .text, .body, 730, 442, 230, 115, "", 22, "")
        add("faceNameLabel", "faceNameLabel", .text, .decoration, 730, 270, 230, 28, "Identity name", 20, "")
        add("faceName", "faceName", .panel, .input, 730, 310, 230, 55, "", 22, "")
        add("facePhotoCard0", "facePhotoCard0", .console, .decoration, 415, 575, 174, 185, "", 20, "")
        add("facePhotoLabel0", "facePhotoLabel0", .text, .decoration, 427, 585, 150, 30, "1   Front", 21, "")
        add("Front pose guide", "facePoseGuide0", .image, .decoration, 459, 615, 86, 112, "", 20, "installer-assets/Face-Enrollment-Poses-v2.png")
        add("facePhoto0", "facePhoto0", .panel, .decoration, 438, 620, 128, 98, "", 20, "")
        add("facePhotoStatus0", "facePhotoStatus0", .text, .decoration, 427, 730, 150, 26, "", 21, "")
        add("facePhotoCard1", "facePhotoCard1", .console, .decoration, 603, 575, 174, 185, "", 20, "")
        add("facePhotoLabel1", "facePhotoLabel1", .text, .decoration, 615, 585, 150, 30, "2   Left", 21, "")
        add("Left pose guide", "facePoseGuide1", .image, .decoration, 647, 615, 86, 112, "", 20, "installer-assets/Face-Enrollment-Poses-v2.png")
        add("facePhoto1", "facePhoto1", .panel, .decoration, 626, 620, 128, 98, "", 20, "")
        add("facePhotoStatus1", "facePhotoStatus1", .text, .decoration, 615, 730, 150, 26, "", 21, "")
        add("facePhotoCard2", "facePhotoCard2", .console, .decoration, 791, 575, 174, 185, "", 20, "")
        add("facePhotoLabel2", "facePhotoLabel2", .text, .decoration, 803, 585, 150, 30, "3   Right", 21, "")
        add("Right pose guide", "facePoseGuide2", .image, .decoration, 835, 615, 86, 112, "", 20, "installer-assets/Face-Enrollment-Poses-v2.png")
        add("facePhoto2", "facePhoto2", .panel, .decoration, 814, 620, 128, 98, "", 20, "")
        add("facePhotoStatus2", "facePhotoStatus2", .text, .decoration, 803, 730, 150, 26, "", 21, "")
        add("Scanning face sprite", "faceSprite", .image, .decoration, 78, 240, 264, 510, "", 19, "installer-assets/Face-Enrollment-Scan-v2.png")
        add("faceMesh", "faceMesh", .panel, .decoration, 78, 240, 264, 510, "", 20, "")
        add("faceStatus", "faceStatus", .text, .decoration, 415, 775, 550, 85, "", 17, "")
        add("faceBack", "faceBack", .button, .backButton, 415, 865, 140, 58, "Back", 23, "")
        add("faceSkip", "faceSkip", .button, .decoration, 568, 865, 155, 58, "Skip for now", 23, "")
        add("facePrimary", "facePrimary", .button, .primaryButton, 736, 865, 225, 58, "", 23, "")
        add("Capture step heading", "faceStepTitle", .text, .decoration, 730, 390, 230, 44, "Face the camera", 28, "")
        add("Privacy Mark", "privacyMark", .text, .decoration, 242, 120, 101, 24, "LOCAL | PRIVATE", 16, "")
        add("InfinityOS Wordmark", "infinityOSWordmark", .text, .decoration, 72, 120, 125, 24, "INFINITYOS", 20, "")
        add("Progress Segment 1", "progressSegment.1", .panel, .progressSegment, 72, 170, 31, 20, "", 8, "")
        add("Progress Segment 2", "progressSegment.2", .panel, .progressSegment, 107, 170, 31, 20, "", 8, "")
        add("Progress Segment 3", "progressSegment.3", .panel, .progressSegment, 142, 170, 31, 20, "", 8, "")
        add("Progress Segment 4", "progressSegment.4", .panel, .progressSegment, 177, 170, 31, 20, "", 8, "")
        add("Progress Segment 5", "progressSegment.5", .panel, .progressSegment, 212, 170, 31, 20, "", 8, "")
        add("Progress Segment 6", "progressSegment.6", .panel, .progressSegment, 247, 170, 31, 20, "", 8, "")
        add("Progress Segment 7", "progressSegment.7", .panel, .progressSegment, 282, 170, 31, 20, "", 8, "")
        add("Progress Segment 8", "progressSegment.8", .panel, .progressSegment, 317, 170, 31, 20, "", 8, "")
        add("Pose guide caption", "faceGuideCaption", .text, .decoration, 110, 790, 230, 40, "Follow the pose guide", 24, "")
        return InstallerScreenTemplate(id: 9, title: "Facial Recognition", elements: elements)
    }
}
