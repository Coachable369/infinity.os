import AppKit
import SwiftUI

/// Stable material IDs match the original ten shared button families and the native atlas order.
enum WindowControlPreset: Int, CaseIterable, Identifiable {
    case optical = 4, liquid, frosted, solid, porcelain, carbon, aurora, outline, floating, tinted
    var id: Int { rawValue }
    var material: UIKitSurfaceMaterial { UIKitSurfaceMaterial(rawValue: rawValue)! }
    var title: String { material.title }
    var style: UIKitSurfaceStyle { UIKitSurfaceStyle(material: material) }
    var accessibilityTitle: String {
        let shape: String
        switch self {
        case .optical, .liquid, .frosted, .outline, .tinted: shape = "circular"
        default: shape = "square"
        }
        return "\(title), \(shape) controls"
    }
}

extension UIKitStore {
    var windowControlPreset: WindowControlPreset? {
        document.styles.indices.contains(8) ? WindowControlPreset(rawValue: document.styles[8].material.rawValue) : nil
    }

    // ------------------------=
    // FUNC: applyWindowControlPreset
    // DESC: Changes only the global window-control record through the shared undo and atomic save path.
    // ------------------=
    func applyWindowControlPreset(_ preset: WindowControlPreset?) {
        setSurfaceStyle(8, style: preset?.style ?? .authored)
    }
}

/// Exact straight-alpha source samples; transparent artwork never contributes hidden RGB to an edge.
struct WindowControlPixel: Equatable {
    var red: UInt8 = 0
    var green: UInt8 = 0
    var blue: UInt8 = 0
    var alpha: UInt8 = 0

    // ------------------------=
    // FUNC: glyph
    // DESC: Keeps Porcelain glyphs dark and otherwise uses the native sampled-center contrast threshold.
    // ------------------=
    func glyph(material: Int) -> Self {
        let luminance = (Int(red) * 54 + Int(green) * 183 + Int(blue) * 19) / 256
        return material == 8 || luminance > 150 ? Self(red: 15, green: 25, blue: 36, alpha: 255)
            : Self(red: 226, green: 242, blue: 252, alpha: 255)
    }
}

struct WindowControlAtlas {
    static let side = 96
    static let themedTarget = "assets/ui-design-kit/default/window-control-styles-v1.rgba"
    static let authoredTarget = "assets/ui-design-kit/default/window-controls-v1.rgba"
    let bytes: [UInt8]
    let themed: Bool

    // ------------------------=
    // FUNC: init
    // DESC: Rejects partial or incompatible atlases before indexing a native family or state cell.
    // ------------------=
    init?(data: Data, themed: Bool) {
        guard data.count == Self.side * Self.side * 4 * 3 * (themed ? 10 : 1) else { return nil }
        bytes = [UInt8](data); self.themed = themed
    }

    // ------------------------=
    // FUNC: pixel
    // DESC: Matches the compositor's integer area filtering, authored tinting and raw-color theme sampling.
    // ------------------=
    func pixel(size: Int, x: Int, y: Int, state: Int, material: Int, primary: UInt32, accent: UInt32) -> WindowControlPixel {
        guard size > 0, (0..<size).contains(x), (0..<size).contains(y), !themed || (4...13).contains(material) else { return .init() }
        let state = min(2, max(0, state))
        let cell = (themed ? (material - 4) * 3 : 0) + state
        let x0 = x * Self.side / size, y0 = y * Self.side / size
        let x1 = min(Self.side, max(x0 + 1, (x + 1) * Self.side / size))
        let y1 = min(Self.side, max(y0 + 1, (y + 1) * Self.side / size))
        var channels = [Int](repeating: 0, count: 4)
        for sy in y0..<y1 { for sx in x0..<x1 {
            let offset = (cell * Self.side * Self.side + sy * Self.side + sx) * 4
            let alpha = Int(bytes[offset + 3])
            for channel in 0..<3 { channels[channel] += Int(bytes[offset + channel]) * alpha }
            channels[3] += alpha
        } }
        let alpha = channels[3]
        guard alpha > 0 else { return .init() }
        let coverage = UInt8(alpha / ((x1 - x0) * (y1 - y0)))
        if themed {
            return .init(red: UInt8(channels[0] / alpha), green: UInt8(channels[1] / alpha),
                         blue: UInt8(channels[2] / alpha), alpha: coverage)
        }
        let reflection = max(0, channels[0] / alpha - 48) * 3 / 5
        let weight = state == 0 ? 0 : state == 1 ? 32 : 20
        let tint: (UInt32) -> UInt8 = { shift in
            // Match the native Sapphire control independently of world/panel colors.
            let base = Int((UInt32(0x0e1c36) >> shift) & 255), accent = Int((UInt32(0x245ad4) >> shift) & 255)
            var glass = (base * (256 - weight) + accent * weight) / 256
            if state == 2 { glass = glass * 4 / 5 }
            return UInt8(min(255, glass + (255 - glass) * reflection / 255))
        }
        return .init(red: tint(16), green: tint(8), blue: tint(0), alpha: coverage)
    }

    // ------------------------=
    // FUNC: group
    // DESC: Renders live minimize, maximize and close glyphs with the compositor's 26-pixel controls and 8-pixel gutters.
    // ------------------=
    func group(state: Int, material: Int, primary: UInt32, accent: UInt32, scale: Int) -> Data? {
        guard (1...4).contains(scale) else { return nil }
        let size = 26 * scale, width = 94 * scale
        var output = Data(count: width * size * 4)
        for control in 0..<3 {
            let left = control * 34 * scale
            for y in 0..<size { for x in 0..<size {
                Self.put(pixel(size: size, x: x, y: y, state: state, material: material, primary: primary, accent: accent),
                         x: left + x, y: y, width: width, height: size, into: &output)
            } }
            let glyph = pixel(size: size, x: size / 2, y: size / 2, state: state,
                              material: material, primary: primary, accent: accent).glyph(material: material)
            let cx = left + size / 2, cy = size / 2, radius = max(3, size / 5), unit = max(1, size / 20)
            for inset in 0..<unit {
                switch control {
                case 0:
                    Self.line(cx - radius, cy + inset, cx + radius, cy + inset, color: glyph, width: width, height: size, into: &output)
                case 1:
                    let x = cx - radius + inset, y = cy - radius + inset, side = radius * 2 - inset * 2
                    Self.line(x, y, x + side - 1, y, color: glyph, width: width, height: size, into: &output)
                    Self.line(x, y + side - 1, x + side - 1, y + side - 1, color: glyph, width: width, height: size, into: &output)
                    Self.line(x, y, x, y + side - 1, color: glyph, width: width, height: size, into: &output)
                    Self.line(x + side - 1, y, x + side - 1, y + side - 1, color: glyph, width: width, height: size, into: &output)
                default:
                    Self.line(cx - radius + inset, cy - radius, cx + radius + inset, cy + radius,
                              color: glyph, width: width, height: size, into: &output)
                    Self.line(cx + radius + inset, cy - radius, cx - radius + inset, cy + radius,
                              color: glyph, width: width, height: size, into: &output)
                }
            }
        }
        return output
    }

    // ------------------------=
    // FUNC: put
    // DESC: Stores one bounded straight-alpha pixel without painting into another control or gutter.
    // ------------------=
    private static func put(_ color: WindowControlPixel, x: Int, y: Int, width: Int, height: Int, into bytes: inout Data) {
        guard (0..<width).contains(x), (0..<height).contains(y) else { return }
        let offset = (y * width + x) * 4
        bytes[offset] = color.red; bytes[offset + 1] = color.green
        bytes[offset + 2] = color.blue; bytes[offset + 3] = color.alpha
    }

    // ------------------------=
    // FUNC: line
    // DESC: Uses the native integer line walk so preview glyphs stay aligned to production control pixels.
    // ------------------=
    private static func line(_ startX: Int, _ startY: Int, _ endX: Int, _ endY: Int,
                             color: WindowControlPixel, width: Int, height: Int, into bytes: inout Data) {
        var x = startX, y = startY
        let dx = abs(endX - x), sx = x < endX ? 1 : -1
        let dy = -abs(endY - y), sy = y < endY ? 1 : -1
        var error = dx + dy
        while true {
            put(color, x: x, y: y, width: width, height: height, into: &bytes)
            if x == endX && y == endY { break }
            let twice = error * 2
            if twice >= dy { error += dy; x += sx }
            if twice <= dx { error += dx; y += sy }
        }
    }
}

@MainActor enum WindowControlPreviewImage {
    private static let cache = NSCache<NSString, CGImage>()

    // ------------------------=
    // FUNC: image
    // DESC: Shows draft replacement artwork through the exact native sampling contract without saving or invoking window actions.
    // ------------------=
    static func image(store: UIKitStore, preset: WindowControlPreset?, state: Int, scale: Int = 2) -> CGImage? {
        let target = preset == nil ? WindowControlAtlas.authoredTarget : WindowControlAtlas.themedTarget
        guard let data = store.previewAtlas(target: target) else { return nil }
        let primary = store.document.colors[1], accent = store.document.colors[6]
        let key = "\(data.hashValue)|\(preset?.rawValue ?? 0)|\(state)|\(scale)|\(primary)|\(accent)" as NSString
        if let image = cache.object(forKey: key) { return image }
        guard let atlas = WindowControlAtlas(data: data, themed: preset != nil),
              let pixels = atlas.group(state: state, material: preset?.rawValue ?? 0, primary: primary, accent: accent, scale: scale),
              let provider = CGDataProvider(data: pixels as CFData), let colorSpace = CGColorSpace(name: CGColorSpace.sRGB),
              let image = CGImage(width: 94 * scale, height: 26 * scale, bitsPerComponent: 8, bitsPerPixel: 32,
                bytesPerRow: 94 * scale * 4, space: colorSpace,
                bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
                decode: nil, shouldInterpolate: false, intent: .defaultIntent) else { return nil }
        cache.totalCostLimit = 4 * 1024 * 1024
        cache.setObject(image, forKey: key, cost: pixels.count)
        return image
    }
}

struct GlobalWindowControlStylePicker: View {
    @ObservedObject var store: UIKitStore
    @State private var expanded = false
    @FocusState private var focused: Int?
    private var choices: [Int] { [0] + WindowControlPreset.allCases.map(\.rawValue) }

    var body: some View {
        Button { expanded.toggle() } label: { Label("Window Controls", systemImage: "macwindow") }
            .buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
            .help("Choose the shared minimize, maximize and close appearance")
            .accessibilityIdentifier("studio.global.window-controls")
            .popover(isPresented: $expanded, arrowEdge: .bottom) {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Window controls").font(.headline)
                    Text("Current: \(store.windowControlPreset?.title ?? "Kit default")")
                        .font(.caption).foregroundStyle(.secondary)
                    ScrollViewReader { proxy in
                        ScrollView {
                            VStack(spacing: 8) {
                                choice(nil)
                                ForEach(WindowControlPreset.allCases) { preset in choice(preset) }
                            }
                        }.frame(maxHeight: 450)
                            .onMoveCommand(perform: moveFocus)
                            .onChange(of: focused) { _, value in
                                if let value { proxy.scrollTo(value, anchor: .center) }
                            }
                            .onAppear {
                                focused = store.windowControlPreset?.rawValue ?? 0
                                proxy.scrollTo(focused ?? 0, anchor: .center)
                            }
                    }
                    Divider()
                    Text("Applies to every window. Save All Sections or Save & Update ISO to publish.")
                        .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    HStack {
                        Button("Undo", action: store.undo).disabled(!store.canUndo)
                        Button("Redo", action: store.redo).disabled(!store.canRedo)
                        Spacer()
                        Button("Done") { expanded = false }
                            .buttonStyle(InfinityStudioButtonStyle(emphasis: .primary))
                    }.buttonStyle(InfinityStudioButtonStyle(emphasis: .secondary))
                }.padding(16).frame(width: 388).background(InfinityUIKit.Palette.nativePanel)
                    .onExitCommand { expanded = false }
            }
    }

    // ------------------------=
    // FUNC: choice
    // DESC: Presents one accessible selectable family with its normal, hover and pressed native three-button groups.
    // ------------------=
    private func choice(_ preset: WindowControlPreset?) -> some View {
        let value = preset?.rawValue ?? 0
        return Button { store.applyWindowControlPreset(preset) } label: {
            WindowControlStyleRow(store: store, preset: preset, selected: store.windowControlPreset == preset,
                                  focused: focused == value)
        }.buttonStyle(UIKitPreviewInteractionStyle())
            .focused($focused, equals: value)
            .accessibilityLabel(preset?.accessibilityTitle ?? "Kit default")
            .accessibilityValue(store.windowControlPreset == preset ? "Selected" : "Not selected")
            .accessibilityHint(preset == nil ? "Restore the authored window controls" : "Apply to all window controls")
            .accessibilityIdentifier("studio.window-controls.\(value)")
            .id(value)
    }

    // ------------------------=
    // FUNC: moveFocus
    // DESC: Moves keyboard focus through the finite family list without applying a style until the button is activated.
    // ------------------=
    private func moveFocus(_ direction: MoveCommandDirection) {
        guard direction == .up || direction == .down else { return }
        let index = choices.firstIndex(of: focused ?? 0) ?? 0
        focused = choices[min(choices.count - 1, max(0, index + (direction == .down ? 1 : -1)))]
    }
}

struct WindowControlStyleRow: View {
    @ObservedObject var store: UIKitStore
    let preset: WindowControlPreset?
    let selected: Bool
    let focused: Bool
    @State private var hovering = false
    @Environment(\.uiKitPreviewPressed) private var pressing

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text(preset?.title ?? "Kit default").font(.callout.weight(.semibold))
                Spacer()
                Image(systemName: selected ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(selected ? InfinityUIKit.Palette.nativeAccent : Color.secondary)
            }
            HStack(spacing: 12) {
                ForEach(0..<3) { state in
                    VStack(spacing: 6) {
                        if let image = WindowControlPreviewImage.image(store: store, preset: preset,
                            state: state == 0 ? (pressing ? 2 : hovering ? 1 : 0) : state) {
                            Image(decorative: image, scale: 2).interpolation(.none).frame(width: 94, height: 26)
                        } else {
                            Text("Artwork unavailable").font(.caption2).foregroundStyle(.orange).frame(width: 94, height: 26)
                        }
                        Text(["Normal · try me", "Hover", "Pressed"][state]).font(.caption2).foregroundStyle(.secondary)
                    }
                }
            }
        }.foregroundStyle(Color(red: 0.91, green: 0.95, blue: 1)).padding(10)
            .background(RoundedRectangle(cornerRadius: 8).fill(Color.white.opacity(hovering ? 0.065 : selected ? 0.035 : 0)))
            .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(
                focused ? InfinityUIKit.Palette.nativeAccent : Color.clear, lineWidth: 1))
            .contentShape(Rectangle()).onHover { hovering = $0 }
            .accessibilityElement(children: .ignore)
    }
}
