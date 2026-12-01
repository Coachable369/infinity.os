import SwiftUI

private struct AppScenePreviewKey: Equatable {
    let document: AppSceneDocument
    let app: String
    let screen: String
    let designs: [AppDesign]
    let theme: UIKitDocument
    let searching: Bool
    let viewport: NativePreviewViewport?
}

/// Canvas edits preserve runtime binding identity; no generated callbacks or detached controls.
struct AppSceneWorkspace: View {
    @ObservedObject var store: TemplateStore
    @StateObject private var preview = NativePreviewService()
    @StateObject private var titlePreview = NativePreviewService()
    @State private var previewFailure: String?
    @ObservedObject var scenes: AppSceneStore
    @ObservedObject var designs: AppDesignStore
    @State private var zoom: Double = 0.8
    @State private var searching = false
    @State private var snap = true
    @State private var viewport: NativePreviewViewport?
    @State private var displayedPreviewKey: AppScenePreviewKey?

    var body: some View {
        if store.editingAppAppearance {
            VStack(spacing: 0) {
                Button("Return to screen canvas") { store.editingAppAppearance = false }.padding(12)
                AppDesignWorkspace(store: designs, openUIKit: { store.selectUIKit() },
                    openSettings: { store.selectScreenCollection(.systemSettings, screen: 1) })
            }
        } else if ["holographic", "world", "files", "browser", "editor", "tasks", "terminal", "media", "memory", "fabric", "code"].contains(designs.selectedID), let screen = scenes.selected(designs.selectedID) {
            let previewKey = AppScenePreviewKey(document: scenes.document, app: designs.selectedID,
                screen: screen.id, designs: designs.designs, theme: store.uiKit.document, searching: searching, viewport: viewport)
            let canvasWidth = viewport?.width ?? screen.width
            let canvasHeight = viewport?.height ?? screen.height
            let clientCanvas = ["code", "memory", "media", "fabric"].contains(designs.selectedID)
            HSplitView {
                VStack(spacing: 0) {
                    HStack {
                        Picker("Screen", selection: Binding(get: { screen.id }, set: { id in
                            scenes.selectedScreenID = id
                            scenes.selectedElementID = nil
                        })) {
                            ForEach(scenes.screens(designs.selectedID)) { item in
                                Text(item.title).tag(item.id)
                            }
                        }.frame(maxWidth: .infinity)
                        Button("Appearance settings") { store.editingAppAppearance = true }
                    }.padding(.horizontal, 16).padding(.top, 12)
                    HStack {
                        Picker("Window size", selection: $viewport) {
                            Text("Authored size — edit").tag(Optional<NativePreviewViewport>.none)
                            ForEach(NativePreviewViewport.allCases) { item in
                                Text(item.rawValue + " — preview").tag(Optional(item))
                            }
                        }.frame(width: 220)
                        Spacer()
                        if ["terminal", "editor"].contains(designs.selectedID), screen.id == "workspace" {
                            Toggle("Preview active search", isOn: $searching)
                        }
                        Toggle("Snap 4 px", isOn: $snap).toggleStyle(.switch)
                        Slider(value: $zoom, in: 0.3...1.5).frame(width: 110)
                        Text("\(Int(zoom * 100))%").monospacedDigit().frame(width: 48)
                    }.padding(16)
                    Divider()
                    ScrollView([.horizontal, .vertical]) {
                        VStack(spacing: 0) {
                            if clientCanvas {
                                Group {
                                    if displayedPreviewKey == previewKey, let image = titlePreview.image {
                                        Image(decorative: image, scale: 1).resizable()
                                    } else { Color.clear }
                                }.frame(width: CGFloat(canvasWidth), height: 48)
                            }
                        ZStack(alignment: .topLeading) {
                            if displayedPreviewKey == previewKey, let image = preview.image {
                                Image(decorative: image, scale: 1).resizable().interpolation(.none)
                            } else {
                                Color.clear.overlay(ProgressView("Rendering OS screen"))
                            }
                            if viewport == nil && displayedPreviewKey == previewKey {
                                ForEach(screen.elements) { element in
                                    AppSceneLayer(scenes: scenes, app: designs.selectedID,
                                        screen: screen, element: element, parentSize: screen.size, snap: snap)
                                }
                            }
                        }
                        .frame(width: CGFloat(canvasWidth), height: CGFloat(canvasHeight))
                        }
                        .scaleEffect(zoom, anchor: .topLeading)
                        .frame(width: CGFloat(canvasWidth) * zoom, height: CGFloat(canvasHeight + (clientCanvas ? 48 : 0)) * zoom, alignment: .topLeading)
                        .padding(24)
                    }
                    HStack {
                        if preview.phase == .rendering {
                            ProgressView().controlSize(.small)
                            Text("Updating native preview…")
                        }
                        if let error = scenes.editError { Text(error).foregroundStyle(.orange) }
                        if let error = previewFailure ?? preview.errorMessage { Text(error).foregroundStyle(.orange) }
                        Image(systemName: "link")
                        Text(viewport == nil ? "Registered runtime controls · drag to move · corner grip to resize" :
                            "Native resize preview · saved geometry is unchanged · choose Authored size to edit")
                        Spacer()
                    }.font(.caption).foregroundStyle(.secondary).padding(12)
                }.frame(minWidth: 560)
                inspector(screen).disabled(viewport != nil).frame(minWidth: 280, idealWidth: 310, maxWidth: 360)
            }
            .task(id: previewKey) {
                do {
                    previewFailure = nil
                    try await Task.sleep(for: .milliseconds(140))
                    let snapshot = try NativePreviewSnapshot.captureAppScene(store, screen: screen, viewport: viewport, searching: searching)
                    if clientCanvas {
                        let title = try NativePreviewSnapshot.captureTitle(store, screen: screen, width: canvasWidth)
                        await titlePreview.update(title)
                        try Task.checkCancellation()
                        if let error = titlePreview.errorMessage { throw NativePreviewIssue.invalid(error) }
                    }
                    await preview.update(snapshot)
                    try Task.checkCancellation()
                    if preview.phase == .ready { displayedPreviewKey = previewKey }
                } catch is CancellationError {} catch { previewFailure = error.localizedDescription }
            }
            .onDisappear { preview.cancel(); titlePreview.cancel() }
        } else {
            VStack(alignment: .leading, spacing: 16) {
                Label("Runtime screen bindings pending", systemImage: "link.badge.plus").font(.title2)
                Text("This application still needs complete runtime bindings and a production-rendered screen preview. Its appearance profile is not a WYSIWYG screen editor.")
                    .foregroundStyle(.secondary).frame(maxWidth: 520, alignment: .leading)
                Button("Existing appearance settings") { store.editingAppAppearance = true }
                if let error = scenes.loadError { Text(error).foregroundStyle(.orange) }
            }.padding(32).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    // ------------------------=
    // FUNC: inspector
    // DESC: Lists actual runtime bindings and exposes only geometry supported by the native adapter.
    // ------------------=
    @ViewBuilder private func inspector(_ screen: AppScene) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("LAYERS").font(.caption.weight(.semibold)).foregroundStyle(.secondary)
            List(selection: $scenes.selectedElementID) {
                OutlineGroup(screen.elements, children: \.optionalChildren) { item in
                    Label(item.title, systemImage: item.locked ? "lock" : "rectangle")
                        .tag(item.id)
                }
            }.frame(minHeight: 160, idealHeight: 240)
            Divider()
            if let id = scenes.selectedElementID, let element = screen.element(id) {
                Text(element.title).font(.headline)
                Text(element.id).font(.caption.monospaced()).foregroundStyle(.secondary)
                if element.locked {
                    Label("Required runtime geometry", systemImage: "lock.fill")
                } else {
                    Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 12) {
                        GridRow { dimension("X", \.x, element, screen); dimension("Y", \.y, element, screen) }
                        GridRow { dimension("Width", \.width, element, screen); dimension("Height", \.height, element, screen) }
                    }
                    if element.supportsAppearance(in: designs.selectedID) {
                        appearanceInspector(element, screen)
                    }
                    Text("Anchors").font(.subheadline.weight(.semibold))
                    HStack {
                        ForEach(["left", "right", "top", "bottom"], id: \.self) { edge in
                            Toggle(edge.capitalized, isOn: Binding(get: { element.anchors.contains(edge) }, set: { enabled in
                                scenes.edit(app: designs.selectedID, screen: screen.id, element: id) {
                                    $0.anchors.removeAll { $0 == edge }; if enabled { $0.anchors.append(edge) }
                                }
                            })).toggleStyle(.button)
                        }
                    }
                }
            } else { Text("Select a bound control on the canvas.").foregroundStyle(.secondary) }
            Spacer()
        }.padding(16)
    }

    // ------------------------=
    // FUNC: appearanceInspector
    // DESC: Edits the live command surface without changing its action or geometry.
    // ------------------=
    private func appearanceInspector(_ element: AppSceneElement, _ screen: AppScene) -> some View {
        let appearance = element.appearance ?? AppControlAppearance()
        // ------------------------=
        // FUNC: update
        // DESC: Routes each appearance edit through undo and runtime preview.
        // ------------------=
        func update(_ change: (inout AppControlAppearance) -> Void) {
            scenes.edit(app: designs.selectedID, screen: screen.id, element: element.id) { item in
                var value = item.appearance ?? AppControlAppearance()
                change(&value)
                item.appearance = value == AppControlAppearance() ? nil : value
            }
        }
        return VStack(alignment: .leading) {
            if element.hasEditableCaption {
                TextField("Caption", text: Binding(get: { appearance.caption ?? "" }, set: { text in
                update { $0.caption = text.isEmpty ? nil : text }
            })).textFieldStyle(.roundedBorder)
            }
            Picker("Font", selection: Binding(get: { appearance.family ?? "" }, set: { font in
                update { $0.family = font.isEmpty ? nil : font }
            })) {
                Text("App font").tag("")
                ForEach(AppControlAppearance.families, id: \.self) { Text($0).tag($0) }
            }
            Picker("Size", selection: Binding(get: { appearance.pixels ?? 0 }, set: { size in
                update { $0.pixels = size == 0 ? nil : size }
            })) {
                Text("App size").tag(0)
                ForEach(12...48, id: \.self) { Text("\($0) px").tag($0) }
            }
            Picker("Material", selection: Binding(get: { appearance.surface ?? "" }, set: { surface in
                update { $0.surface = surface.isEmpty ? nil : surface }
            })) {
                Text("App material").tag("")
                ForEach(element.appearanceMaterials, id: \.self) { Text($0.capitalized).tag($0) }
            }
        }
    }

    // ------------------------=
    // FUNC: dimension
    // DESC: Edits logical geometry through the same undo transaction used by canvas gestures.
    // ------------------=
    private func dimension(_ title: String, _ key: WritableKeyPath<AppSceneRect, Int>,
                           _ element: AppSceneElement, _ screen: AppScene) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(title).font(.caption).foregroundStyle(.secondary)
            TextField(title, value: Binding(get: { element.frame[keyPath: key] }, set: { value in
                scenes.edit(app: designs.selectedID, screen: screen.id, element: element.id) { $0.frame[keyPath: key] = value }
            }), format: .number).textFieldStyle(.roundedBorder)
        }
    }
}

extension AppSceneElement {
    var optionalChildren: [AppSceneElement]? { children.isEmpty ? nil : children }
}

private struct AppSceneLayer: View {
    @ObservedObject var scenes: AppSceneStore
    let app: String
    let screen: AppScene
    let element: AppSceneElement
    let parentSize: CGSize
    let snap: Bool
    @GestureState private var translation: CGSize = .zero
    @GestureState private var enlargement: CGSize = .zero
    private var selected: Bool { scenes.selectedElementID == element.id }
    private var rectangle: AppSceneRect { element.frame }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.clear
            ForEach(element.children) { child in
                AppSceneLayer(scenes: scenes, app: app, screen: screen, element: child,
                    parentSize: CGSize(width: rectangle.width, height: rectangle.height), snap: snap)
            }
            if selected {
                Rectangle().stroke(Color.cyan, lineWidth: 1).allowsHitTesting(false)
                if !element.locked {
                    Rectangle().fill(.white).frame(width: 8, height: 8)
                        .overlay(Rectangle().stroke(Color.cyan))
                        .position(x: CGFloat(rectangle.width) + enlargement.width, y: CGFloat(rectangle.height) + enlargement.height)
                        .gesture(DragGesture(coordinateSpace: .local)
                            .updating($enlargement) { value, state, _ in state = value.translation }
                            .onEnded { commit($0.translation, resize: true) })
                }
            }
        }
        .frame(width: max(1, CGFloat(rectangle.width) + enlargement.width), height: max(1, CGFloat(rectangle.height) + enlargement.height))
        .contentShape(Rectangle())
        .onTapGesture { scenes.selectedElementID = element.id }
        .gesture(DragGesture(minimumDistance: 3, coordinateSpace: .local)
            .updating($translation) { value, state, _ in if !element.locked { state = value.translation } }
            .onChanged { _ in scenes.selectedElementID = element.id }
            .onEnded { commit($0.translation, resize: false) }, including: element.locked ? .subviews : .all)
        .offset(x: CGFloat(rectangle.x) + translation.width, y: CGFloat(rectangle.y) + translation.height)
    }

    // ------------------------=
    // FUNC: commit
    // DESC: Bounds and snaps a completed gesture while retaining the control's native callback.
    // ------------------=
    private func commit(_ delta: CGSize, resize: Bool) {
        guard !element.locked else { return }
        let step = snap ? 4.0 : 1.0
        let dx = Int((delta.width / step).rounded() * step), dy = Int((delta.height / step).rounded() * step)
        scenes.edit(app: app, screen: screen.id, element: element.id) {
            if resize {
                $0.frame.width = min(Int(parentSize.width) - rectangle.x, max(16, rectangle.width + dx))
                $0.frame.height = min(Int(parentSize.height) - rectangle.y, max(16, rectangle.height + dy))
            } else {
                $0.frame.x = min(Int(parentSize.width) - rectangle.width, max(0, rectangle.x + dx))
                $0.frame.y = min(Int(parentSize.height) - rectangle.height, max(0, rectangle.y + dy))
            }
        }
    }
}
