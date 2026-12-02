import SwiftUI

struct ElementInspector: View {
    @ObservedObject var store: TemplateStore
    @State private var layerSearch = ""

    // ------------------------=
    // FUNC: listedElements
    // DESC: Keeps scene artwork discoverable without excluding locked or hidden authored layers.
    // ------------------=
    static func listedElements(_ elements: [StudioElement], scene: Bool, search: String) -> [StudioElement] {
        elements.filter {
            let isScene = $0.role == .sceneBackground || $0.role == .masthead
            return isScene == scene && (search.isEmpty || $0.name.localizedCaseInsensitiveContains(search)
                || $0.codeIdentifier.localizedCaseInsensitiveContains(search) || $0.imageAsset.localizedCaseInsensitiveContains(search))
        }.sorted { $0.zIndex == $1.zIndex ? $0.id.uuidString < $1.id.uuidString : $0.zIndex > $1.zIndex }
    }

    var body: some View {
        VSplitView {
          VStack(spacing: 0) {
            HStack {
                Text("LAYERS").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
                Spacer()
                Button(action: { store.moveLayer(-1) }) { Image(systemName: "square.2.layers.3d.bottom.filled") }
                    .help("Send Backward")
                    .disabled(!store.canReorderSelectedLayer)
                Button(action: { store.moveLayer(1) }) { Image(systemName: "square.2.layers.3d.top.filled") }
                    .help("Bring Forward")
                    .disabled(!store.canReorderSelectedLayer)
            }
            .buttonStyle(.plain)
            .padding(InfinityUIKit.Metrics.controlGap)
            TextField("Find layer or image…", text: $layerSearch)
                .textFieldStyle(.roundedBorder).padding(.horizontal, 12).padding(.bottom, 8)
            List {
                  ForEach(visibleLayers) { element in
                HStack(spacing: 8) {
                    Button(action: { store.selectElement(element.id) }) {
                        HStack(spacing: 8) {
                            Image(systemName: icon(for: element.kind))
                                .foregroundStyle(element.locked ? .orange : InfinityUIKit.Palette.nativeAccent)
                                .frame(width: 18)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(element.name).lineLimit(1)
                                Text(element.codeIdentifier).font(.caption2.monospaced()).foregroundStyle(.secondary)
                            }
                            Spacer()
                            if element.hidden { Image(systemName: "eye.slash").foregroundStyle(.secondary) }
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    Button(action: { store.toggleElementLock(element.id) }) {
                        Image(systemName: element.locked ? "lock.fill" : "lock.open")
                            .foregroundStyle(element.locked ? .orange : .secondary)
                            .frame(width: 18)
                    }
                    .buttonStyle(.borderless)
                    .help(element.locked ? "Unlock Element" : "Lock Element")
                }
                .listRowBackground(store.selectedElementIDs.contains(element.id)
                    ? InfinityUIKit.Palette.nativeAccent.opacity(0.12)
                    : Color.clear)
                .moveDisabled(element.locked || store.selectedCollection == .systemSettings)
                  }
                  .onMove { source, destination in
                      store.moveVisibleLayers(source, to: destination, visible: visibleLayers.map(\.id))
                  }
            }
            .listStyle(.inset)
            .frame(minHeight: 190)
          }.frame(minHeight: 250, idealHeight: 340)
          Group {
            if let element = store.selectedElement {
                ScrollView {
                    VStack(alignment: .leading, spacing: InfinityUIKit.Metrics.controlGap) {
                        inspectorHeader(element)
                        if store.selectedCollection == .desktop && element.role == .desktopBrand {
                            Button("Edit Menu", systemImage: "list.bullet.rectangle") { store.editInfinityMenu() }
                                .buttonStyle(InfinityStudioButtonStyle(emphasis: .primary))
                        }
                        Divider()
                        geometrySection(element)
                        if element.role == .launcherGrid {
                            let values = element.text.split(separator: ",").compactMap { Int($0) }
                            let size = values.first ?? 70
                            let hover = values.dropFirst().first ?? 25
                            Stepper("Icon size: \(size)%", value: Binding(get: { size }, set: { stringBinding(\.text).wrappedValue = "\($0),\(hover)" }), in: 40...100)
                            Stepper("Hover magnification: \(hover)%", value: Binding(get: { hover }, set: { stringBinding(\.text).wrappedValue = "\(size),\($0)" }), in: 0...40)
                        }
                        if element.role == .input {
                            variableSection(element)
                        }
                        if element.role.isSettingsChild {
                            settingsActionSection(element)
                        }
                        if element.kind == .text || element.kind == .button || element.kind == .progressBar || element.role == .input {
                            textSection(element)
                        }
                        if element.kind == .image {
                            if store.selectedCollection == .boot && element.role == .masthead {
                                Text("Animated boot emblem · Replace Image preserves the native reveal animation. The effect follows this layer, not the image filename.")
                                    .font(.caption).foregroundStyle(.secondary)
                            }
                            imageSection(element)
                        }
                        appearanceSection(element)
                        actionSection(element)
                    }
                    .padding(InfinityUIKit.Metrics.gutter)
                }
            } else {
                ContentUnavailableView(
                    "No Selection",
                    systemImage: "square.dashed",
                    description: Text("Select a layer or an object on the canvas.")
                )
            }
          }.frame(minHeight: 190)
        }
        .background(InfinityUIKit.Palette.nativePanel)
        .tint(InfinityUIKit.Palette.nativeAccent)
    }

    private var visibleLayers: [StudioElement] {
        (store.selectedScreen?.elements ?? []).filter {
            layerSearch.isEmpty || $0.name.localizedCaseInsensitiveContains(layerSearch)
                || $0.codeIdentifier.localizedCaseInsensitiveContains(layerSearch)
                || $0.imageAsset.localizedCaseInsensitiveContains(layerSearch)
        }.sorted { $0.zIndex == $1.zIndex ? $0.id.uuidString > $1.id.uuidString : $0.zIndex > $1.zIndex }
    }

    // ------------------------=
    // FUNC: inspectorHeader
    // DESC: Builds the selected element identity and lock-state header.
    // ------------------=
    private func inspectorHeader(_ element: StudioElement) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Label(element.kind.title, systemImage: icon(for: element.kind))
                    .font(.headline)
                Spacer()
                Button(action: { store.toggleElementLock(element.id) }) {
                    Label(
                        element.locked ? "Unlock" : "Lock",
                        systemImage: element.locked ? "lock.fill" : "lock.open"
                    )
                }
                .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
                .tint(element.locked ? .orange : InfinityUIKit.Palette.nativeAccent)
                .controlSize(.regular)
            }
            if store.selectedElementIsRequired {
                Label("Required runtime structure", systemImage: "shield.fill")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(InfinityUIKit.Palette.nativeAccent)
            }
            if element.kind == .button {
                ElementButtonStylePicker(store: store, element: element)
                    .disabled(element.locked)
            }
            GroupBox("Identity") {
                VStack(alignment: .leading, spacing: 7) {
                    TextField("Element ID", text: codeIdentifierBinding)
                        .textFieldStyle(.roundedBorder)
                        .font(.body.monospaced())
                    if !element.hasValidCodeIdentifier {
                        Label("Use dot-camelcase, for example settingsRow.1", systemImage: "exclamationmark.triangle.fill")
                            .font(.caption)
                            .foregroundStyle(.orange)
                    } else if store.selectedCodeIdentifierIsDuplicate {
                        Label("This ID is already used on this screen", systemImage: "exclamationmark.triangle.fill")
                            .font(.caption)
                            .foregroundStyle(.orange)
                    }
                    LabeledContent("UUID") {
                        Text(element.id.uuidString.lowercased())
                            .font(.caption2.monospaced())
                            .foregroundStyle(.secondary)
                            .textSelection(.enabled)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            TextField("Layer name", text: stringBinding(\.name))
                .disabled(element.locked)
            InfinityStudioChoice("Role", selection: enumBinding(\.role, fallback: element.role)) {
                ForEach(StudioElementRole.allCases) { role in Text(role.title).tag(role) }
            }
            .disabled(element.locked || element.kind == .button)
        }
    }

    // ------------------------=
    // FUNC: codeIdentifierBinding
    // DESC: Exposes the application binding identifier independently from visual layer locking.
    // ------------------=
    private var codeIdentifierBinding: Binding<String> {
        Binding(
            get: { store.selectedElement?.codeIdentifier ?? "" },
            set: { store.updateSelectedCodeIdentifier($0) }
        )
    }

    // ------------------------=
    // FUNC: geometrySection
    // DESC: Builds precise normalized position and size controls for an editable element.
    // ------------------=
    private func geometrySection(_ element: StudioElement) -> some View {
        GroupBox(element.role.isSettingsChild ? "Geometry — native parent (0–1000)" : "Geometry — normalized") {
            VStack(alignment: .leading, spacing: 8) {
            Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 8) {
                GridRow {
                    Text("X")
                    TextField("X", value: intBinding(\.frame.x, fallback: element.frame.x), format: .number)
                        .disabled(element.role == .settingsSliderThumb)
                    Text("Y")
                    TextField("Y", value: intBinding(\.frame.y, fallback: element.frame.y), format: .number)
                }
                GridRow {
                    Text("W")
                    TextField("Width", value: intBinding(\.frame.width, fallback: element.frame.width), format: .number)
                    Text("H")
                    TextField("Height", value: intBinding(\.frame.height, fallback: element.frame.height), format: .number)
                }
            }
            .textFieldStyle(.roundedBorder)
            .disabled(element.locked || !store.geometryIsEditable(element))
            if !store.geometryIsEditable(element) {
                Text("OS-responsive layout — these bounds adapt to the native window. Shared surface styles remain editable.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            if element.role.isSettingsChild {
                Text(element.role == .settingsSliderThumb
                    ? "Horizontal position follows the native timeout value and cannot be dragged. Y and height use the detail height; width uses the actual track width."
                    : "Position and size are relative to the native parent. The native preview supplies the exact drag scale.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            }
        }
    }

    // ------------------------=
    // FUNC: settingsActionSection
    // DESC: Edits trusted action-parent and caption bindings without introducing arbitrary executable commands.
    // ------------------=
    private func settingsActionSection(_ element: StudioElement) -> some View {
        GroupBox(element.role == .settingsRowAction ? "Native Settings Action" : "Native Settings Child") {
            VStack(alignment: .leading, spacing: 8) {
                let rows = store.selectedScreen?.elements.filter { $0.role == .metadata } ?? []
                InfinityStudioChoice("Parent row", selection: Binding<UUID?>(
                    get: { store.selectedElement?.parentRowID },
                    set: { if let parent = $0 { store.reparentSelectedSettingsChild(parent) } })) {
                    ForEach(SettingsChildContract.rows(role: element.role, screenID: store.selectedScreenID), id: \.self) { row in
                        if rows.indices.contains(row) {
                            Text("\(row + 1) · \(rows[row].name)").tag(Optional(rows[row].id))
                        }
                    }
                }
                Text("Changing parents exchanges same-role bindings; all required controls remain available.")
                    .font(.caption).foregroundStyle(.secondary)
                if element.role.hasNativeCaption {
                InfinityStudioChoice("Caption", selection: Binding(
                    get: { store.selectedElement?.actionCaptionMode ?? .native },
                    set: { value in store.updateSelected("Caption mode updated") { $0.actionCaptionMode = value } })) {
                    ForEach(SettingsActionCaptionMode.allCases) { mode in Text(mode.title).tag(mode) }
                }
                }
                Text("The parent selects existing OS state. Styling never grants additional authority.")
                    .font(.caption).foregroundStyle(.secondary)
            }
            .disabled(element.locked)
        }
    }

    // ------------------------=
    // FUNC: variableSection
    // DESC: Offers the runtime variable registry applicable to the selected screen collection.
    // ------------------=
    private func variableSection(_ element: StudioElement) -> some View {
        GroupBox("Data Binding") {
            VStack(alignment: .leading, spacing: 8) {
                InfinityStudioChoice("Variable", selection: inputVariableBinding(fallback: element.inputVariable)) {
                    ForEach(availableInputVariables) { variable in
                        Text(variable.title).tag(variable)
                    }
                }
                Text(element.inputVariable.rawValue.isEmpty
                    ? "Choose the value this field edits at runtime."
                    : element.inputVariable.rawValue)
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
            }
            .disabled(element.locked)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var availableInputVariables: [StudioInputVariable] {
        store.selectedCollection == .configuration
            ? [.machineNodeName, .profileName, .displayName, .password, .facialProfileName]
            : [.none]
    }

    // ------------------------=
    // FUNC: textSection
    // DESC: Builds multiline content and typography controls for text-capable elements.
    // ------------------=
    private func textSection(_ element: StudioElement) -> some View {
        GroupBox(element.role == .liveDetails ? "Live details preview" : "Text") {
            VStack(alignment: .leading, spacing: 8) {
                if element.role == .liveDetails {
                    Text("The installer fills this box with live disk, plan, or error details. Move and resize it on the canvas. Preview copy is illustrative; geometry, size, color, and visibility are used in the ISO.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if element.role == .loginAccount {
                    Label("Selected account’s display name", systemImage: "person.crop.circle")
                    Text("Studio shows a sample account. At sign-in, this button shows the last signed-in user or the first active account.")
                        .font(.caption).foregroundStyle(.secondary)
                } else {
                TextEditor(text: stringBinding(\.text))
                    .disabled(element.role.hasNativeCaption && element.actionCaptionMode == .native)
                    .font(.body)
                    .scrollContentBackground(.hidden)
                    .frame(minHeight: 92)
                    .padding(5)
                    .background(
                        InfinityUIKit.Palette.nativePanelRaised,
                        in: RoundedRectangle(cornerRadius: InfinityUIKit.Metrics.controlRadius)
                    )
                }
                if element.role.hasNativeCaption && element.actionCaptionMode == .native {
                    Text("The OS supplies this text. Choose Authored caption to replace it.")
                        .font(.caption).foregroundStyle(.secondary)
                }
                if element.kind == .button {
                    ColorPicker("Caption color", selection: colorBinding(\.captionColor, fallback: element.captionColor), supportsOpacity: true)
                }
                if element.kind == .text || element.kind == .button {
                InfinityStudioChoice("Font family", selection: Binding(
                    get: { store.selectedElement?.fontFamily ?? element.fontFamily },
                    set: { value in store.updateSelected("Font updated") { $0.fontFamily = value } }
                )) {
                    ForEach(StudioElement.fontFamilies.indices, id: \.self) { index in
                        Text(StudioElement.fontFamilies[index]).tag(index)
                    }
                }
                Text("Packaged OS fonts · rendered identically in the native canvas and saved screen.")
                    .font(.caption).foregroundStyle(.secondary)
                HStack {
                    Text("Sharpness")
                    Slider(value: doubleBinding(\.textSharpness, fallback: element.textSharpness), in: 0...100, step: 1)
                    Text("\(element.textSharpness)%").monospacedDigit().frame(width: 38)
                }
                HStack {
                    Text("Text glow")
                    Slider(value: doubleBinding(\.textGlow, fallback: element.textGlow), in: 0...100, step: 1)
                    Text("\(element.textGlow)%").monospacedDigit().frame(width: 38)
                }
                }
                HStack {
                    Text("Size")
                    Slider(value: doubleBinding(\.fontSize, fallback: element.fontSize), in: 8...72, step: 1)
                    Text("\(element.fontSize)").monospacedDigit().frame(width: 28)
                }
            }
            .disabled(element.locked)
        }
    }

    // ------------------------=
    // FUNC: imageSection
    // DESC: Builds image-source inspection and repository import controls.
    // ------------------=
    private func imageSection(_ element: StudioElement) -> some View {
        GroupBox("Image") {
          VStack(alignment: .leading, spacing: 8) {
            if element.locked {
                Text("This image is locked. Unlock it to replace its source or adjust its crop.")
                    .font(.caption).foregroundStyle(.secondary)
                Button("Unlock Image") { store.toggleElementLock(element.id) }
                    .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(element.imageAsset.isEmpty ? "No image selected" : element.imageAsset)
                    .font(.caption.monospaced())
                    .lineLimit(2)
                HStack {
                    Button("Replace Image…", action: store.chooseReplacementImage)
                    Button("Reset Crop") {
                        store.updateSelected("Crop reset") { $0.crop = .none }
                    }
                    .disabled(element.crop == .none)
                }
                Divider()
                InfinityStudioChoice("Image sizing", selection: Binding(
                    get: { store.selectedElement?.imageFit ?? .legacy },
                    set: { fit in store.updateSelected("Image sizing updated") { $0.imageFit = fit } }
                )) {
                    Text("Original role behavior").tag(StudioImageFit.legacy)
                    Text("Fit — show whole image").tag(StudioImageFit.fit)
                    Text("Fill — crop to frame").tag(StudioImageFit.fill)
                }
                cropSlider("Left", keyPath: \.left, value: element.crop.left)
                cropSlider("Top", keyPath: \.top, value: element.crop.top)
                cropSlider("Right", keyPath: \.right, value: element.crop.right)
                cropSlider("Bottom", keyPath: \.bottom, value: element.crop.bottom)
            }
            .disabled(element.locked)
            .frame(maxWidth: .infinity, alignment: .leading)
          }
        }
    }

    // ------------------------=
    // FUNC: cropSlider
    // DESC: Builds one precise normalized image crop-edge control.
    // ------------------=
    private func cropSlider(
        _ label: String,
        keyPath: WritableKeyPath<ImageCrop, Int>,
        value: Int
    ) -> some View {
        HStack {
            Text(label).frame(width: 48, alignment: .leading)
            Slider(value: cropBinding(keyPath), in: 0...90, step: 1)
            Text("\(value)%").monospacedDigit().frame(width: 34)
        }
    }

    // ------------------------=
    // FUNC: appearanceSection
    // DESC: Builds native appearance controls for editable installer elements.
    // ------------------=
    private func appearanceSection(_ element: StudioElement) -> some View {
        GroupBox("Appearance") {
            VStack(spacing: 9) {
                if element.kind == .panel || element.kind == .console || element.kind == .button || element.kind == .progressBar {
                    InfinityStudioChoice("Surface", selection: Binding(
                        get: { store.selectedElement?.surfaceMaterial ?? element.surfaceMaterial },
                        set: { value in store.updateSelected { $0.surfaceMaterial = value } })) {
                        Text("Use UIKit style").tag(UIKitSurfaceMaterial.authored)
                        Text("Glass").tag(UIKitSurfaceMaterial.glass)
                        Text("Matte").tag(UIKitSurfaceMaterial.matte)
                        Text("Flat").tag(UIKitSurfaceMaterial.flat)
                        if element.surfaceMaterial.rawValue >= 4 { Text(element.surfaceMaterial.title).tag(element.surfaceMaterial) }
                    }
                    InfinityStudioChoice("Corners", selection: Binding(
                        get: { store.selectedElement?.surfaceCorners ?? element.surfaceCorners },
                        set: { value in store.updateSelected { $0.surfaceCorners = value } })) {
                        Text("Use UIKit style").tag(UIKitCornerStyle.authored)
                        Text("Square").tag(UIKitCornerStyle.square)
                        Text("Rounded").tag(UIKitCornerStyle.rounded)
                    }
                }
                tokenPicker("Fill source", keyPath: \.fillToken, fallback: element.fillToken)
                ColorPicker("Fill / Text", selection: colorBinding(\.fill, fallback: element.fill), supportsOpacity: true)
                    .disabled(element.fillToken != nil)
                tokenPicker("Rim source", keyPath: \.borderToken, fallback: element.borderToken)
                ColorPicker("Border", selection: colorBinding(\.border, fallback: element.border), supportsOpacity: true)
                    .disabled(element.borderToken != nil)
                if element.fillToken != nil || element.borderToken != nil {
                    Text("Theme-bound colors follow UIKit's palette. Custom colors remain stored when you switch back.")
                        .font(.caption).foregroundStyle(.secondary)
                }
                HStack {
                    Text("Opacity")
                    Slider(value: doubleBinding(\.opacity, fallback: element.opacity), in: 0...100, step: 1)
                    Text("\(element.opacity)%").monospacedDigit().frame(width: 38)
                }
                if element.kind != .text && element.kind != .image { HStack {
                    Text("Border radius")
                    Slider(value: Binding(
                        get: { Double(store.selectedElement?.cornerRadius ?? element.cornerRadius) },
                        set: { value in store.updateSelected("Border radius updated") {
                            $0.cornerRadius = Int(value); $0.surfaceCorners = value == 0 ? .square : .rounded
                        } }), in: 0...40, step: 1)
                    Text("\(element.cornerRadius)").monospacedDigit().frame(width: 28)
                } }
                Toggle("Hidden", isOn: boolBinding(\.hidden, fallback: element.hidden))
            }
            .disabled(element.locked)
        }
    }

    // ------------------------=
    // FUNC: actionSection
    // DESC: Builds duplication and deletion actions while preserving protected controls.
    // ------------------=
    private func actionSection(_ element: StudioElement) -> some View {
        HStack {
            Button("Duplicate", action: store.duplicateSelected)
                .disabled(element.locked && !store.selectedElementIsRequired)
            Spacer()
            Button("Delete", role: .destructive, action: store.deleteSelected)
                .disabled(element.locked && !store.selectedElementIsRequired)
        }
        .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
    }

    // ------------------------=
    // FUNC: icon
    // DESC: Returns the semantic SF Symbol for one designer element kind.
    // ------------------=
    private func icon(for kind: StudioElementKind) -> String {
        switch kind {
        case .panel: "rectangle.inset.filled"
        case .image: "photo"
        case .text: "textformat"
        case .console: "terminal"
        case .button: "button.programmable"
        case .progressBar: "chart.bar.fill"
        }
    }

    // ------------------------=
    // FUNC: stringBinding
    // DESC: Creates an undoable string binding into the selected element.
    // ------------------=
    private func stringBinding(_ keyPath: WritableKeyPath<StudioElement, String>) -> Binding<String> {
        Binding(
            get: { store.selectedElement?[keyPath: keyPath] ?? "" },
            set: { value in store.updateSelected { $0[keyPath: keyPath] = value } }
        )
    }

    // ------------------------=
    // FUNC: intBinding
    // DESC: Creates an undoable integer binding into the selected element.
    // ------------------=
    private func intBinding(
        _ keyPath: WritableKeyPath<StudioElement, Int>,
        fallback: Int
    ) -> Binding<Int> {
        Binding(
            get: { store.selectedElement?[keyPath: keyPath] ?? fallback },
            set: { value in store.updateSelected { $0[keyPath: keyPath] = value } }
        )
    }

    // ------------------------=
    // FUNC: doubleBinding
    // DESC: Creates an undoable slider binding from an integer element property.
    // ------------------=
    private func doubleBinding(
        _ keyPath: WritableKeyPath<StudioElement, Int>,
        fallback: Int
    ) -> Binding<Double> {
        Binding(
            get: { Double(store.selectedElement?[keyPath: keyPath] ?? fallback) },
            set: { value in store.updateSelected { $0[keyPath: keyPath] = Int(value.rounded()) } }
        )
    }

    // ------------------------=
    // FUNC: boolBinding
    // DESC: Creates an undoable Boolean binding into the selected element.
    // ------------------=
    private func boolBinding(
        _ keyPath: WritableKeyPath<StudioElement, Bool>,
        fallback: Bool
    ) -> Binding<Bool> {
        Binding(
            get: { store.selectedElement?[keyPath: keyPath] ?? fallback },
            set: { value in store.updateSelected { $0[keyPath: keyPath] = value } }
        )
    }

    // ------------------------=
    // FUNC: enumBinding
    // DESC: Creates an undoable role binding into the selected element.
    // ------------------=
    private func enumBinding(
        _ keyPath: WritableKeyPath<StudioElement, StudioElementRole>,
        fallback: StudioElementRole
    ) -> Binding<StudioElementRole> {
        Binding(
            get: { store.selectedElement?[keyPath: keyPath] ?? fallback },
            set: { value in
                store.updateSelected {
                    $0[keyPath: keyPath] = value
                    if value != .input { $0.inputVariable = .none }
                }
            }
        )
    }

    // ------------------------=
    // FUNC: inputVariableBinding
    // DESC: Creates an undoable binding between an input layer and its runtime variable identifier.
    // ------------------=
    private func inputVariableBinding(fallback: StudioInputVariable) -> Binding<StudioInputVariable> {
        Binding(
            get: { store.selectedElement?.inputVariable ?? fallback },
            set: { value in store.updateSelected("Variable binding changed") { $0.inputVariable = value } }
        )
    }

    // ------------------------=
    // FUNC: tokenPicker
    // DESC: Binds one screen color explicitly to a semantic theme role without guessing or overwriting its custom value.
    // ------------------=
    private func tokenPicker(_ title: String, keyPath: WritableKeyPath<StudioElement, UIKitColorRole?>,
                             fallback: UIKitColorRole?) -> some View {
        InfinityStudioChoice(title, selection: Binding<UIKitColorRole?>(
            get: { store.selectedElement.map { $0[keyPath: keyPath] } ?? fallback },
            set: { value in store.updateSelected("Theme color binding changed") { $0[keyPath: keyPath] = value } })) {
            Text("Custom color").tag(Optional<UIKitColorRole>.none)
            ForEach(UIKitColorRole.allCases) { role in
                Text("Theme · \(role.title)").tag(Optional(role))
            }
        }
    }

    // ------------------------=
    // FUNC: colorBinding
    // DESC: Creates an undoable native ColorPicker binding into a runtime color token.
    // ------------------=
    private func colorBinding(
        _ keyPath: WritableKeyPath<StudioElement, StudioColor>,
        fallback: StudioColor
    ) -> Binding<Color> {
        Binding(
            get: { (store.selectedElement?.resolvingThemeColors(store.uiKit.document.colors)[keyPath: keyPath] ?? fallback).color },
            set: { value in store.updateSelected { $0[keyPath: keyPath] = StudioColor(value) } }
        )
    }

    // ------------------------=
    // FUNC: cropBinding
    // DESC: Creates an undoable binding to one normalized image crop edge.
    // ------------------=
    private func cropBinding(_ keyPath: WritableKeyPath<ImageCrop, Int>) -> Binding<Double> {
        Binding(
            get: { Double(store.selectedElement?.crop[keyPath: keyPath] ?? 0) },
            set: { value in
                store.updateSelected("Image cropped") {
                    $0.crop[keyPath: keyPath] = Int(value.rounded())
                }
            }
        )
    }
}
