// MainWindowController.swift — the window: it shows the gallery or one example. And the menus.
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
import GalleryCore

/// What fills the window.
@MainActor
protocol GalleryPage: NSViewController {
    var toolbar: NSToolbar { get }
    var subtitle: String { get }
    /// ⌘F
    func find()
}

final class MainWindowController: NSWindowController, NSMenuItemValidation {
    private let container = NSViewController()
    private let gallery = GalleryViewController()
    private var example: ExampleViewController?
    private var page: GalleryPage?

    init() {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1320, height: 860),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false)
        window.toolbarStyle = .unified
        window.tabbingMode = .disallowed
        super.init(window: window)
        container.view = NSView(frame: window.contentLayoutRect)
        window.contentViewController = container
        window.setContentSize(NSSize(width: 1320, height: 860))
        window.contentMinSize = NSSize(width: 900, height: 560)
        window.center()
        window.setFrameAutosaveName("Gallery")
        gallery.onOpen = { [weak self] in self?.open($0) }
        show(gallery)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func open(_ example: GalleryExample) {
        let page = ExampleViewController(example)
        page.onBack = { [weak self] in self?.back(nil) }
        self.example = page
        show(page)
    }

    private func show(_ page: GalleryPage) {
        self.page?.view.removeFromSuperview()
        self.page?.removeFromParent()
        self.page = page
        container.addChild(page)
        page.view.frame = container.view.bounds
        page.view.autoresizingMask = [.width, .height]
        container.view.addSubview(page.view)
        window?.toolbar = page.toolbar
        window?.title = page.title ?? ""
        window?.subtitle = page.subtitle
    }

    // MARK: Menu

    @objc func back(_ sender: Any?) {
        guard let example else { return }
        example.close()
        self.example = nil
        show(gallery)
    }

    @objc func find(_ sender: Any?) { page?.find() }
    @objc func runSource(_ sender: Any?) { example?.run() }
    @objc func resetSource(_ sender: Any?) { example?.reset() }
    @objc func toggleDark(_ sender: Any?) { example?.isDark.toggle() }
    @objc func toggleDecal(_ sender: Any?) { example?.hasDecal.toggle() }
    @objc func toggleEngine(_ sender: Any?) { example?.isWeb.toggle() }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(find(_:)): return true
        case #selector(resetSource(_:)): return example?.isEdited ?? false
        case #selector(toggleDark(_:)): item.state = example?.isDark == true ? .on : .off
        case #selector(toggleDecal(_:)): item.state = example?.hasDecal == true ? .on : .off
        case #selector(toggleEngine(_:)): item.state = example?.isWeb == true ? .on : .off
        default: break
        }
        return example != nil
    }
}

/// A toolbar that makes its items when it is made.
final class PageToolbar: NSToolbar, NSToolbarDelegate {
    private let order: [NSToolbarItem.Identifier]
    private let own: [NSToolbarItem]

    init(_ name: String, _ order: [NSToolbarItem.Identifier], _ own: [NSToolbarItem]) {
        self.order = order
        self.own = own
        super.init(identifier: name)
        displayMode = .iconOnly
        allowsUserCustomization = false
        delegate = self
    }

    func toolbar(
        _ toolbar: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar: Bool
    ) -> NSToolbarItem? { own.first { $0.itemIdentifier == id } }
    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { order }
    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { order }
}

@MainActor
func makeMainMenu(_ main: MainWindowController) -> NSMenu {
    let menu = NSMenu()
    func add(_ title: String, _ items: [NSMenuItem]) -> NSMenu {
        let holder = NSMenuItem()
        let submenu = NSMenu(title: title)
        items.forEach(submenu.addItem)
        holder.submenu = submenu
        menu.addItem(holder)
        return submenu
    }
    func item(
        _ title: String, _ action: Selector, _ key: String = "", _ modifiers: NSEvent.ModifierFlags = .command,
        _ target: AnyObject? = nil
    ) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = modifiers
        item.target = target
        return item
    }
    _ = add("ChartsNative Gallery", [
        item("关于 ChartsNative Gallery", #selector(NSApplication.orderFrontStandardAboutPanel(_:))),
        .separator(),
        item("隐藏 ChartsNative Gallery", #selector(NSApplication.hide(_:)), "h"),
        item("隐藏其他", #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]),
        item("全部显示", #selector(NSApplication.unhideAllApplications(_:))),
        .separator(),
        item("退出 ChartsNative Gallery", #selector(NSApplication.terminate(_:)), "q"),
    ])
    _ = add("编辑", [
        item("撤销", Selector(("undo:")), "z"),
        item("重做", Selector(("redo:")), "z", [.command, .shift]),
        .separator(),
        item("剪切", #selector(NSText.cut(_:)), "x"),
        item("拷贝", #selector(NSText.copy(_:)), "c"),
        item("粘贴", #selector(NSText.paste(_:)), "v"),
        item("全选", #selector(NSText.selectAll(_:)), "a"),
        .separator(),
        item("查找…", #selector(MainWindowController.find(_:)), "f", .command, main),
    ])
    _ = add("图表", [
        item("运行", #selector(MainWindowController.runSource(_:)), "r", .command, main),
        item("还原源码", #selector(MainWindowController.resetSource(_:)), "r", [.command, .shift], main),
        .separator(),
        item("使用 echarts.js 渲染", #selector(MainWindowController.toggleEngine(_:)), "e", .command, main),
        item("深色模式", #selector(MainWindowController.toggleDark(_:)), "d", .command, main),
        item("无障碍花纹", #selector(MainWindowController.toggleDecal(_:)), "d", [.command, .shift], main),
        .separator(),
        item("返回示例列表", #selector(MainWindowController.back(_:)), "[", .command, main),
    ])
    NSApp.windowsMenu = add("窗口", [
        item("关闭", #selector(NSWindow.performClose(_:)), "w"),
        item("最小化", #selector(NSWindow.performMiniaturize(_:)), "m"),
        item("缩放", #selector(NSWindow.performZoom(_:))),
        item("进入全屏幕", #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control]),
    ])
    return menu
}
#endif
