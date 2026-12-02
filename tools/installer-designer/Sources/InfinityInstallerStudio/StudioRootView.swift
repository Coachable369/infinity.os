import SwiftUI

struct StudioRootView: View {
    @ObservedObject var store: TemplateStore
    @ObservedObject private var kit: UIKitStore

    // ------------------------=
    // FUNC: init
    // DESC: Observes each workspace independently while retaining their edits across navigation.
    // ------------------=
    init(store: TemplateStore) {
        self.store = store
        kit = store.uiKit
    }

    var body: some View {
        VStack(spacing: 0) {
            StudioToolbar(store: store, kit: kit)
            Divider()
            if store.showISOUpdate {
                ISOUpdatePanel(store: store, updater: store.isoUpdater)
                Divider()
            }
            HSplitView {
                ScreenSidebar(store: store, kit: kit)
                    .frame(minWidth: 220, idealWidth: 248, maxWidth: 290)
                if store.editingApps {
                    AppSceneWorkspace(store: store, scenes: store.appScenes, designs: store.appDesigns)
                } else if store.editingUIKit {
                    UIKitWorkspace(store: kit).frame(minWidth: 560)
                    UIKitInspector(store: kit).frame(minWidth: 280, idealWidth: 310, maxWidth: 360)
                } else if store.editingMenu {
                    MenuEditor(store: store)
                } else {
                    InstallerCanvas(store: store).frame(minWidth: 560)
                    ElementInspector(store: store).frame(minWidth: 280, idealWidth: 310, maxWidth: 360)
                }
            }
            Divider()
            StudioStatusBar(store: store)
        }
        .background(InfinityUIKit.Palette.nativeCanvas)
        .background(StudioWindowCloseGuard(store: store).frame(width: 0, height: 0))
        .tint(InfinityUIKit.Palette.nativeAccent)
        .alert("Template Validation", isPresented: .constant(!store.validationIssues.isEmpty)) {
            Button("OK") { store.validationIssues = [] }
        } message: {
            Text(store.validationIssues.joined(separator: "\n"))
        }
        .alert("UIKit", isPresented: Binding(get: { !kit.validationIssues.isEmpty },
            set: { if !$0 { kit.validationIssues = [] } })) {
            Button("OK") { kit.validationIssues = [] }
        } message: { Text(kit.validationIssues.joined(separator: "\n")) }
    }
}

private struct StudioToolbar: View {
    @ObservedObject var store: TemplateStore
    @ObservedObject var kit: UIKitStore

    var body: some View {
        HStack(spacing: 10) {
            if let image = studioIcon() {
                Image(nsImage: image)
                    .resizable()
                    .frame(width: 30, height: 30)
                    .clipShape(RoundedRectangle(cornerRadius: 7))
            } else {
                Image(systemName: "infinity")
                    .font(.title2.weight(.semibold))
                    .foregroundStyle(InfinityUIKit.Palette.nativeAccent)
            }
            VStack(alignment: .leading, spacing: 0) {
                Text("Infinity Studio").font(.headline)
                Text(store.editingApps ? "App Design" : store.editingUIKit ? "Shared OS UIKit" : "\(store.selectedCollection.title)")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Divider().frame(height: 28).padding(.horizontal, 4)
            if !store.editingApps && !store.editingUIKit && !store.editingMenu {
            Button(action: store.toggleMarqueeSelection) {
                Label(
                    store.marqueeSelectionEnabled ? "Marquee On" : "Marquee Select",
                    systemImage: "rectangle.dashed"
                )
            }
            .buttonStyle(InfinityStudioButtonStyle(
                emphasis: store.marqueeSelectionEnabled ? .primary : .secondary
            ))
            .fixedSize()
            .layoutPriority(20)
            .accessibilityLabel("Marquee Selection")
            .accessibilityValue(store.marqueeSelectionEnabled ? "On" : "Off")
            .help("Select enclosed objects and move them as a group (Shift-Command-M)")
            }
            Button(action: store.undo) { Label("Undo", systemImage: "arrow.uturn.backward") }
                .labelStyle(.iconOnly).help("Undo")
                .disabled(!store.canUndo)
            Button(action: store.redo) { Label("Redo", systemImage: "arrow.uturn.forward") }
                .labelStyle(.iconOnly).help("Redo")
                .disabled(!store.canRedo)
            Divider().frame(height: 28)
            GlobalButtonStylePicker(store: kit)
            GlobalWindowFrameEditor(store: kit)
            GlobalWindowControlStylePicker(store: kit)
            GlobalTaskTrayStylePicker(store: kit)
            if !store.editingApps && !store.editingUIKit && !store.editingMenu && store.selectedCollection == .desktop {
                Button(action: store.editInfinityMenu) {
                    Label("Infinity System Menu", systemImage: "list.bullet.indent")
                }
                .help("Edit the dropdown attached to the top-left Infinity icon")
            }
            if store.editingUIKit {
                Button(action: kit.chooseReplacementImage) {
                    Label("Upload Artwork…", systemImage: "photo.badge.plus")
                }
                .disabled(kit.selectedAsset == nil)
                Button(action: kit.resetSelectedAsset) {
                    Label("Reset Artwork", systemImage: "arrow.counterclockwise")
                }
                .disabled(kit.selectedAsset == nil)
            } else if !store.editingApps && !store.editingMenu {
            Menu {
                Button("Panel") { store.addElement(kind: .panel) }
                Button("Text") { store.addElement(kind: .text) }
                Button("Image…") { store.chooseAndAddImage() }
                Button("Console") { store.addElement(kind: .console) }
                Button("Progress Bar") { store.addElement(kind: .progressBar) }
                Divider()
                Button("Live Installer Details…") { store.selectLiveDetails() }
                    .disabled(store.selectedScreen?.elements.contains(where: { $0.role == .liveDetails }) != true)
            } label: {
                Label("Add", systemImage: "plus")
            }
            Menu {
                Menu("Console Layout") {
                    ForEach(ConsoleLayoutPreset.allCases) { preset in
                        Button(preset.title) { store.applyConsoleLayout(preset) }
                    }
                }
            Toggle(isOn: $store.showGrid) { Label("Grid", systemImage: "grid") }
            Toggle(isOn: $store.snapEnabled) { Label("Snap", systemImage: "magnet") }
            InfinityStudioChoice("Grid", selection: $store.gridSize) {
                Text("5").tag(5)
                Text("10").tag(10)
                Text("20").tag(20)
                Text("50").tag(50)
            }
            } label: { Label("Canvas", systemImage: "slider.horizontal.3") }
            .help("Grid, snapping and console layouts")
            }
            Spacer()
            Button(action: store.save) {
                Label("Save Section", systemImage: "square.and.arrow.down")
            }
            .buttonStyle(InfinityStudioButtonStyle(emphasis: .primary))
            Menu {
                Button("Validate Section") { _ = store.validate() }
                Button("Save All Sections") { store.saveAll() }
                Divider()
                Button("Save & Update ISO…") { store.showISOUpdate = true }
            } label: { Image(systemName: "chevron.down") }
            .help("Save all sections or update an existing ISO")
        }
        .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
        .controlSize(.regular)
        .padding(.horizontal, InfinityUIKit.Metrics.gutter)
        .frame(height: InfinityUIKit.Metrics.toolbarHeight)
        .background(InfinityUIKit.Palette.nativePanel)
    }

    // ------------------------=
    // FUNC: studioIcon
    // DESC: Loads the generated Installer Studio identity from the packaged resource bundle.
    // ------------------=
    private func studioIcon() -> NSImage? {
        Bundle.module.url(forResource: "InstallerStudioIcon-v1", withExtension: "png")
            .flatMap(NSImage.init(contentsOf:))
    }
}

private struct ScreenSidebar: View {
    @ObservedObject var store: TemplateStore
    @ObservedObject var kit: UIKitStore
    @AppStorage("studio.sidebar.apps") private var appsExpanded = true
    @AppStorage("studio.sidebar.uikit") private var uikitExpanded = false
    @AppStorage("studio.sidebar.installation") private var installationExpanded = true
    @AppStorage("studio.sidebar.configuration") private var configurationExpanded = true
    @AppStorage("studio.sidebar.settings") private var settingsExpanded = false
    @AppStorage("studio.sidebar.boot") private var bootExpanded = true
    @AppStorage("studio.sidebar.desktop") private var desktopExpanded = true

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            List {
                DisclosureGroup(isExpanded: $appsExpanded) {
                    ForEach(AppDesign.catalog, id: \.0) { app in
                        if app.0 == "settings" {
                            DisclosureGroup("System Settings") {
                                Button("Window appearance") {
                                    store.editingUIKit = false; store.editingMenu = false
                                    store.appDesigns.selectedID = app.0; store.editingApps = true; store.editingAppAppearance = true
                                }
                                screenRows(for: .systemSettings, screens: store.settingsDocument.screens)
                            }
                        } else {
                            Button(app.1) {
                                store.editingUIKit = false; store.editingMenu = false
                                store.appDesigns.selectedID = app.0; store.editingApps = true; store.editingAppAppearance = false
                            }
                            .foregroundStyle(store.editingApps && store.appDesigns.selectedID == app.0 ? InfinityUIKit.Palette.nativeAccent : .primary)
                        }
                    }
                } label: { Label("APP DESIGN", systemImage: "macwindow").font(.caption.weight(.semibold)) }
                DisclosureGroup(isExpanded: $uikitExpanded) {
                    kitCategory("Themes", icon: "paintbrush.pointed")
                    kitCategory("Colors & Theme", icon: "paintpalette")
                    kitCategory("Surface Styles", icon: "square.on.square")
                    ForEach(kit.categories, id: \.self) { category in
                        kitCategory(category, icon: "square.grid.2x2")
                    }
                } label: {
                    Label("UIKIT", systemImage: "square.stack.3d.up")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(store.editingUIKit ? InfinityUIKit.Palette.nativeAccent : .secondary)
                        .contentShape(Rectangle())
                        .onTapGesture { store.selectUIKit() }
                }
                DisclosureGroup {
                    screenRows(for: .login, screens: store.loginDocument.screens)
                } label: {
                    collectionHeader(.login)
                }
                .id(ScreenCollection.login)
                DisclosureGroup(isExpanded: $desktopExpanded) {
                    Button(action: store.editInfinityMenu) {
                        Label("Infinity System Menu", systemImage: "list.bullet.indent")
                    }
                    .help("Add, reorder and configure the top-left Infinity menu items and submenus")
                    screenRows(for: .desktop, screens: store.desktopDocument.screens)
                } label: {
                    collectionHeader(.desktop)
                }
                .id(ScreenCollection.desktop)
                DisclosureGroup(isExpanded: $bootExpanded) {
                    screenRows(for: .boot, screens: store.bootDocument.screens)
                } label: {
                    collectionHeader(.boot)
                }
                .id(ScreenCollection.boot)
                DisclosureGroup(isExpanded: $configurationExpanded) {
                    screenRows(for: .configuration, screens: store.configurationDocument.screens)
                } label: {
                    collectionHeader(.configuration)
                }
                .id(ScreenCollection.configuration)
                DisclosureGroup(isExpanded: $installationExpanded) {
                    screenRows(for: .installation, screens: store.document.screens)
                } label: {
                    collectionHeader(.installation)
                }
                .id(ScreenCollection.installation)
                DisclosureGroup(isExpanded: $settingsExpanded) {
                    screenRows(for: .systemSettings, screens: store.settingsDocument.screens)
                } label: {
                    collectionHeader(.systemSettings)
                }
                .id(ScreenCollection.systemSettings)
            }
            .listStyle(.sidebar)
            .scrollContentBackground(.hidden)
            Divider()
            if !store.editingApps && !store.editingUIKit && !store.editingMenu && store.selectedScreen != nil {
                VStack(alignment: .leading, spacing: 8) {
                    Text("SCREEN NAME")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(.secondary)
                    Button("Edit Background…", action: store.selectScreenBackground)
                        .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
                    TextField(
                        "Screen name",
                        text: Binding(
                            get: { store.selectedScreen?.title ?? "" },
                            set: { value in store.renameSelectedScreen(value) }
                        )
                    )
                    HStack(spacing: 6) {
                        Button(action: store.duplicateScreen) {
                            Image(systemName: "plus.square.on.square")
                        }
                        .help("Duplicate Screen")
                        .disabled(!store.canAddScreen)
                        Button(action: { store.moveScreen(-1) }) {
                            Image(systemName: "arrow.up")
                        }
                        .help("Move Screen Up")
                        .disabled(store.selectedScreenIndex == 0)
                        Button(action: { store.moveScreen(1) }) {
                            Image(systemName: "arrow.down")
                        }
                        .help("Move Screen Down")
                        .disabled(store.selectedScreenIndex == store.activeScreens.count - 1)
                        Spacer()
                        Button(role: .destructive, action: store.removeScreen) {
                            Image(systemName: "trash")
                        }
                        .help("Remove Screen")
                        .disabled(!store.canRemoveScreen)
                    }
                    .buttonStyle(InfinityStudioButtonStyle(emphasis: .quiet))
                }
                .controlSize(.regular)
                .padding(InfinityUIKit.Metrics.gutter)
            }
            Divider()
            if !store.editingApps && !store.editingUIKit { Button(role: .destructive, action: store.resetScreen) {
                Label("Reset Current Screen", systemImage: "arrow.counterclockwise")
            }
            .buttonStyle(InfinityStudioButtonStyle(emphasis: .quiet))
            .foregroundStyle(.red)
            .padding(InfinityUIKit.Metrics.gutter)
            }
        }
        .background(InfinityUIKit.Palette.nativePanel)
    }

    // ------------------------=
    // FUNC: kitCategory
    // DESC: Selects a browsable UIKit family without changing either wizard document.
    // ------------------=
    private func kitCategory(_ category: String, icon: String) -> some View {
        let selected = store.editingUIKit && kit.selectedCategory == category
        return Button { store.selectUIKit(category: category) } label: {
            Label(category, systemImage: icon)
                .font(.callout)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                .padding(.vertical, 5)
        }
        .buttonStyle(.plain)
        .listRowBackground(selected ? InfinityUIKit.Palette.nativeAccent.opacity(0.13) : Color.clear)
        .accessibilityIdentifier("studio.uikit.category.\(category)")
    }

    // ------------------------=
    // FUNC: collectionHeader
    // DESC: Renders an expandable collection heading with a scoped add-screen action.
    // ------------------=
    private func collectionHeader(_ collection: ScreenCollection) -> some View {
        HStack(spacing: 8) {
            Image(systemName: collection == .installation
                ? "shippingbox"
                : collection == .configuration ? "person.crop.rectangle.stack" : "gearshape.2")
                .foregroundStyle(!store.editingUIKit && store.selectedCollection == collection
                    ? InfinityUIKit.Palette.nativeAccent
                    : InfinityUIKit.Palette.nativeTextSecondary)
            Text(collection.title.uppercased())
                .font(.caption.weight(.semibold))
                .foregroundStyle(store.selectedCollection == collection ? .primary : .secondary)
            Spacer()
            Button(action: { store.addScreenToCollection(collection) }) {
                Image(systemName: "plus")
            }
            .buttonStyle(.borderless)
            .disabled(store.selectedCollection == collection && !store.canAddScreen)
            .help("Add \(collection.title.dropLast())")
        }
        .contentShape(Rectangle())
        .onTapGesture { store.selectScreenCollection(collection) }
    }

    // ------------------------=
    // FUNC: screenRows
    // DESC: Renders selectable, reorderable rows for one independently numbered screen flow.
    // ------------------=
    @ViewBuilder
    private func screenRows(
        for collection: ScreenCollection,
        screens: [InstallerScreenTemplate]
    ) -> some View {
        ForEach(screens) { screen in
            let selected = !store.editingUIKit && collection == store.selectedCollection && screen.id == store.selectedScreenID
            Button(action: { store.selectScreenCollection(collection, screen: screen.id) }) {
                HStack(spacing: 10) {
                    Text(String(format: "%02d", screen.id))
                        .font(.system(.caption, design: .monospaced).weight(.bold))
                        .foregroundStyle(selected ? .black : InfinityUIKit.Palette.nativeAccent)
                        .frame(width: 28, height: 28)
                        .background(selected
                            ? InfinityUIKit.Palette.nativeAccent
                            : InfinityUIKit.Palette.nativeAccent.opacity(0.12))
                        .clipShape(RoundedRectangle(cornerRadius: 7))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(screen.title).font(.callout.weight(.medium))
                        Text("\(screen.elements.count) layers")
                            .font(.caption2)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .listRowBackground(selected ? InfinityUIKit.Palette.nativeAccent.opacity(0.13) : Color.clear)
        }
        .onMove { offsets, destination in
            store.moveScreensInCollection(collection, fromOffsets: offsets, toOffset: destination)
        }
    }
}

private struct StudioStatusBar: View {
    @ObservedObject var store: TemplateStore

    var body: some View {
        HStack(spacing: 14) {
            Circle()
                .fill(store.validationIssues.isEmpty ? Color.green : Color.orange)
                .frame(width: 7, height: 7)
            Text(store.editingUIKit ? store.uiKit.status : store.status).lineLimit(1)
            if store.hasUnsavedChanges {
                Text("Unsaved changes").foregroundStyle(.orange).fixedSize()
            }
            if !store.editingUIKit {
            if store.selectedElementIDs.count > 1 {
                Divider().frame(height: 14)
                Text("\(store.selectedElementIDs.count) elements")
                    .font(.system(.caption, design: .monospaced))
                    .foregroundStyle(InfinityUIKit.Palette.nativeAccent)
            } else if let element = store.selectedElement {
                Divider().frame(height: 14)
                Text("\(element.frame.x), \(element.frame.y)   \(element.frame.width) × \(element.frame.height)")
                    .font(.system(.caption, design: .monospaced))
            }
            Spacer()
            Text(store.snapEnabled ? "Snap \(store.gridSize)" : "Free positioning")
            HStack(spacing: 5) {
                Button(action: store.zoomOut) {
                    Image(systemName: "minus.magnifyingglass")
                }
                .help("Zoom Out")
                Slider(
                    value: $store.zoom,
                    in: TemplateStore.minimumZoom...TemplateStore.maximumZoom,
                    step: 0.05
                )
                .frame(width: 130)
                Button(action: store.resetZoom) {
                    Text("\(Int(store.zoom * 100))%")
                        .monospacedDigit()
                        .frame(width: 42)
                }
                .buttonStyle(.borderless)
                .help("Reset Zoom")
                Button(action: store.zoomIn) {
                    Image(systemName: "plus.magnifyingglass")
                }
                .help("Zoom In")
            }
            .buttonStyle(InfinityStudioButtonStyle(emphasis: .quiet))
            } else {
                Spacer()
                Text("\(store.uiKit.assets.count) OS assets · Save & Update ISO to publish")
            }
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .padding(.horizontal, InfinityUIKit.Metrics.gutter)
        .frame(height: InfinityUIKit.Metrics.statusBarHeight)
        .background(InfinityUIKit.Palette.nativePanel)
    }
}
