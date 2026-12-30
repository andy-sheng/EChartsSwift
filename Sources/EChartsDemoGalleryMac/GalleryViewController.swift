// GalleryViewController.swift — all charts on one page, after the examples page of the ECharts website: the
// categories in the sidebar, a card for each example.
#if canImport(AppKit) && !canImport(UIKit)
import AppKit
import GalleryCore

enum GalleryStyle {
    static let background = color(0xF3F4FA, 0x1B1B1E)
    static let card = color(0xFFFFFF, 0x2A2A2E)
    static let title = color(0x1F2A52, 0xE8EAF2)
    static let radius: CGFloat = 12

    private static func color(_ light: UInt32, _ dark: UInt32) -> NSColor {
        return NSColor(name: nil) { appearance in
            let hex = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light
            return NSColor(
                srgbRed: CGFloat(hex >> 16) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        }
    }

    static func symbol(_ name: String) -> NSImage? {
        return NSImage(systemSymbolName: name, accessibilityDescription: nil)
            ?? NSImage(systemSymbolName: "chart.bar", accessibilityDescription: nil)
    }
}

/// A view with a colour that follows the appearance.
class ColorView: NSView {
    var color: NSColor { didSet { needsDisplay = true } }

    init(_ color: NSColor) {
        self.color = color
        super.init(frame: .zero)
        wantsLayer = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override var isFlipped: Bool { true }
    override var wantsUpdateLayer: Bool { true }
    override func updateLayer() { layer?.backgroundColor = color.cgColor }

    /// Cuts what is in the view too.
    func roundCorners() {
        layer?.cornerRadius = GalleryStyle.radius
        layer?.cornerCurve = .continuous
        layer?.masksToBounds = true
    }
}

final class GalleryViewController: NSSplitViewController, GalleryPage {
    var onOpen: ((GalleryExample) -> Void)? {
        get { grid.onOpen }
        set { grid.onOpen = newValue }
    }
    var subtitle: String { "\(count) 个示例" }
    private(set) lazy var toolbar: NSToolbar = PageToolbar(
        "gallery", [.toggleSidebar, .sidebarTrackingSeparator, .flexibleSpace, search.itemIdentifier], [search])

    private let count = GalleryExample.all.count
    private let search = NSSearchToolbarItem(itemIdentifier: .init("search"))
    private let categories = CategoryList()
    private let grid = GridViewController()

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "图表示例"
        let sidebar = NSSplitViewItem(sidebarWithViewController: categories)
        sidebar.minimumThickness = 170
        sidebar.maximumThickness = 260
        addSplitViewItem(sidebar)
        addSplitViewItem(NSSplitViewItem(viewController: grid))
        splitView.autosaveName = "Gallery"

        search.searchField.placeholderString = "搜索 \(count) 个示例"
        search.searchField.delegate = self
        search.preferredWidthForSearchField = 260
        categories.onSelect = { [weak grid] in grid?.scroll(to: $0) }
        grid.onCategory = { [weak categories] in categories?.select($0) }
        reload()
    }

    override func viewDidAppear() {
        super.viewDidAppear()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { ExampleViewController.prepareScript() }
    }

    func find() { search.beginSearchInteraction() }

    private func reload() {
        let sections = GallerySection.matching(search.searchField.stringValue)
        categories.sections = sections
        grid.show(sections)
    }
}

extension GalleryViewController: NSSearchFieldDelegate {
    func controlTextDidChange(_ notification: Notification) { reload() }
}

// MARK: - The categories

private final class CategoryList: NSViewController, NSTableViewDataSource, NSTableViewDelegate {
    var onSelect: ((String) -> Void)?
    var sections: [GallerySection] = [] {
        didSet { if oldValue.map(\.id) != sections.map(\.id) { update { list.reloadData() } } }
    }
    private let list = NSTableView()
    /// The selection follows the page, which must not scroll again for it.
    private var isUpdating = false

    override func loadView() {
        list.style = .sourceList
        list.headerView = nil
        list.rowHeight = 28
        list.allowsEmptySelection = true
        list.addTableColumn(NSTableColumn(identifier: .init("category")))
        list.dataSource = self
        list.delegate = self
        list.setAccessibilityIdentifier("categories")
        let scroll = NSScrollView()
        scroll.documentView = list
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        view = scroll
    }

    private func update(_ body: () -> Void) {
        isUpdating = true
        body()
        isUpdating = false
    }

    func select(_ id: String?) {
        let row = sections.firstIndex { $0.id == id } ?? -1
        guard row != list.selectedRow else { return }
        update {
            if row < 0 { return list.deselectAll(nil) }
            list.selectRowIndexes([row], byExtendingSelection: false)
            list.scrollRowToVisible(row)
        }
    }

    func numberOfRows(in tableView: NSTableView) -> Int { sections.count }

    func tableView(_ tableView: NSTableView, viewFor column: NSTableColumn?, row: Int) -> NSView? {
        let id = NSUserInterfaceItemIdentifier("cell")
        let cell = tableView.makeView(withIdentifier: id, owner: nil) as? NSTableCellView ?? {
            let cell = NSTableCellView()
            cell.identifier = id
            let image = NSImageView(), text = NSTextField(labelWithString: "")
            // It would be read as what the symbol shows, such as an aeroplane.
            image.setAccessibilityElement(false)
            text.lineBreakMode = .byTruncatingTail
            for child in [image, text] {
                child.translatesAutoresizingMaskIntoConstraints = false
                cell.addSubview(child)
            }
            cell.imageView = image
            cell.textField = text
            NSLayoutConstraint.activate([
                image.leadingAnchor.constraint(equalTo: cell.leadingAnchor, constant: 2),
                image.widthAnchor.constraint(equalToConstant: 22),
                image.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
                text.leadingAnchor.constraint(equalTo: image.trailingAnchor, constant: 6),
                text.trailingAnchor.constraint(equalTo: cell.trailingAnchor),
                text.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
            ])
            return cell
        }()
        cell.imageView?.image = GalleryStyle.symbol(sections[row].symbol)
        cell.textField?.stringValue = sections[row].title
        return cell
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard !isUpdating, sections.indices.contains(list.selectedRow) else { return }
        onSelect?(sections[list.selectedRow].id)
    }
}

// MARK: - The examples

private final class GridViewController: NSViewController {
    /// An example of the website may be in two categories.
    private struct Item: Hashable {
        let section: String
        let example: String
    }

    var onOpen: ((GalleryExample) -> Void)?
    /// The category at the top of the page.
    var onCategory: ((String?) -> Void)?

    private var sections: [GallerySection] = []
    private let examples = Dictionary(uniqueKeysWithValues: GalleryExample.all.map { ($0.name, $0) })
    private let grid = NSCollectionView()
    private let scroll = NSScrollView()
    private let nothing = NSTextField(labelWithString: "没有找到相关示例")
    private var source: NSCollectionViewDiffableDataSource<String, Item>!
    /// The category that was clicked stays selected while the page scrolls to it, and at the end of the page, where
    /// it may not reach the top.
    private var target: String?
    private var isAnimating = false
    private var clip: NSClipView { scroll.contentView }

    override func loadView() {
        grid.collectionViewLayout = GridViewController.makeLayout()
        grid.backgroundColors = [.clear]
        grid.isSelectable = false
        grid.register(ExampleItem.self, forItemWithIdentifier: ExampleItem.id)
        grid.register(
            SectionHeader.self, forSupplementaryViewOfKind: NSCollectionView.elementKindSectionHeader,
            withIdentifier: SectionHeader.id)
        source = NSCollectionViewDiffableDataSource(collectionView: grid) { [weak self] grid, indexPath, item in
            let cell = grid.makeItem(withIdentifier: ExampleItem.id, for: indexPath)
            if let self, let card = cell.view as? ExampleCard, let example = self.examples[item.example] {
                card.show(example, symbol: self.sections.first { $0.id == item.section }?.symbol ?? "chart.bar")
                card.onOpen = { [weak self] in self?.onOpen?(example) }
            }
            return cell
        }
        source.supplementaryViewProvider = { [weak self] grid, kind, indexPath in
            let view = grid.makeSupplementaryView(ofKind: kind, withIdentifier: SectionHeader.id, for: indexPath)
            if let self, let header = view as? SectionHeader { header.show(self.sections[indexPath.section]) }
            return view as? (NSView & NSCollectionViewElement)
        }

        scroll.documentView = grid
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        nothing.textColor = .secondaryLabelColor
        nothing.isHidden = true
        let root = ColorView(GalleryStyle.background)
        for child in [scroll, nothing] {
            child.translatesAutoresizingMaskIntoConstraints = false
            root.addSubview(child)
        }
        NSLayoutConstraint.activate([
            scroll.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            scroll.topAnchor.constraint(equalTo: root.topAnchor),
            scroll.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            nothing.centerXAnchor.constraint(equalTo: root.centerXAnchor),
            nothing.centerYAnchor.constraint(equalTo: root.centerYAnchor),
        ])
        view = root
        clip.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(
            self, selector: #selector(didScroll), name: NSView.boundsDidChangeNotification, object: clip)
    }

    func show(_ sections: [GallerySection]) {
        _ = view
        self.sections = sections
        var snapshot = NSDiffableDataSourceSnapshot<String, Item>()
        for section in sections {
            snapshot.appendSections([section.id])
            snapshot.appendItems(section.examples.map { Item(section: section.id, example: $0.name) })
        }
        source.apply(snapshot, animatingDifferences: false)
        nothing.isHidden = !sections.isEmpty
        // The headers show the number of examples.
        for path in grid.indexPathsForVisibleSupplementaryElements(ofKind: NSCollectionView.elementKindSectionHeader)
        where sections.indices.contains(path.section) {
            (grid.supplementaryView(forElementKind: NSCollectionView.elementKindSectionHeader, at: path)
                as? SectionHeader)?.show(sections[path.section])
        }
        target = nil
        markCategory()
    }

    private static func makeLayout() -> NSCollectionViewLayout {
        return NSCollectionViewCompositionalLayout { _, environment in
            let spacing: CGFloat = 20
            let width = environment.container.effectiveContentSize.width - spacing
            let columns = max(2, Int(width / 250))
            let cardWidth = width / CGFloat(columns) - spacing
            let item = NSCollectionLayoutItem(
                layoutSize: .init(widthDimension: .fractionalWidth(1), heightDimension: .fractionalHeight(1)))
            let group = NSCollectionLayoutGroup.horizontal(
                layoutSize: .init(
                    widthDimension: .fractionalWidth(1),
                    heightDimension: .absolute((cardWidth * ExampleCard.aspect + ExampleCard.textHeight).rounded())),
                subitem: item, count: columns)
            group.interItemSpacing = .fixed(spacing)
            let section = NSCollectionLayoutSection(group: group)
            section.interGroupSpacing = spacing
            section.contentInsets = .init(top: 12, leading: spacing, bottom: 28, trailing: spacing)
            section.boundarySupplementaryItems = [
                .init(
                    layoutSize: .init(widthDimension: .fractionalWidth(1), heightDimension: .absolute(44)),
                    elementKind: NSCollectionView.elementKindSectionHeader, alignment: .top)
            ]
            return section
        }
    }

    // MARK: Categories

    private func top(of section: Int) -> CGFloat? {
        return grid.collectionViewLayout?.layoutAttributesForSupplementaryView(
            ofKind: NSCollectionView.elementKindSectionHeader, at: IndexPath(item: 0, section: section))?.frame.minY
    }

    func scroll(to id: String) {
        guard let index = sections.firstIndex(where: { $0.id == id }), let top = top(of: index) else { return }
        let insets = scroll.contentInsets
        let last = max(-insets.top, grid.frame.height + insets.bottom - clip.bounds.height)
        target = id
        isAnimating = true
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.3
            clip.animator().setBoundsOrigin(NSPoint(x: 0, y: min(top - insets.top, last)))
        } completionHandler: { [weak self] in
            // Another category may have been clicked since.
            guard let self, self.target == id else { return }
            self.scroll.reflectScrolledClipView(self.clip)
            self.isAnimating = false
        }
    }

    @objc private func didScroll() {
        if target != nil, isAnimating { return }
        target = nil
        markCategory()
    }

    private func markCategory() {
        let y = clip.bounds.minY + scroll.contentInsets.top + 60
        let current = sections.indices.last { (top(of: $0) ?? .infinity) <= y }
        onCategory?(sections.isEmpty ? nil : sections[current ?? 0].id)
    }
}

private final class SectionHeader: NSView, NSCollectionViewElement {
    static let id = NSUserInterfaceItemIdentifier("header")
    private let title = NSTextField(labelWithString: "")
    private let detail = NSTextField(labelWithString: "")

    override init(frame: NSRect) {
        super.init(frame: frame)
        title.font = .systemFont(ofSize: 18, weight: .semibold)
        detail.font = .systemFont(ofSize: 13)
        detail.textColor = .secondaryLabelColor
        let line = NSBox()
        line.boxType = .separator
        for child in [title, detail, line] {
            child.translatesAutoresizingMaskIntoConstraints = false
            addSubview(child)
        }
        NSLayoutConstraint.activate([
            title.leadingAnchor.constraint(equalTo: leadingAnchor),
            title.bottomAnchor.constraint(equalTo: line.topAnchor, constant: -8),
            detail.leadingAnchor.constraint(equalTo: title.trailingAnchor, constant: 8),
            detail.firstBaselineAnchor.constraint(equalTo: title.firstBaselineAnchor),
            line.leadingAnchor.constraint(equalTo: leadingAnchor),
            line.trailingAnchor.constraint(equalTo: trailingAnchor),
            line.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func show(_ section: GallerySection) {
        title.stringValue = section.title
        detail.stringValue = "\(section.id) · \(section.examples.count)"
    }
}

private final class ExampleItem: NSCollectionViewItem {
    static let id = NSUserInterfaceItemIdentifier("example")
    override func loadView() { view = ExampleCard() }
}

/// The picture of an example and its titles. A click opens it.
private final class ExampleCard: NSView {
    static let aspect: CGFloat = 0.66
    static let textHeight: CGFloat = 56

    var onOpen: (() -> Void)?
    private var name = ""
    /// Cuts the corners of all that is in the card. The card itself has the shadow, which must not be cut.
    private let content = ColorView(GalleryStyle.card)
    private let image = CALayer()
    private let picture = ColorView(.clear)
    private let symbol = NSImageView()
    private let title = NSTextField(labelWithString: "")
    private let subtitle = NSTextField(labelWithString: "")
    private var isHovered = false { didSet { if isHovered != oldValue { updateShadow() } } }
    private var area: NSTrackingArea?

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        content.roundCorners()
        addSubview(content)
        picture.layer?.addSublayer(image)
        image.contentsGravity = .resizeAspect
        symbol.symbolConfiguration = .init(pointSize: 34, weight: .regular)
        symbol.contentTintColor = .quaternaryLabelColor
        title.font = .systemFont(ofSize: 13, weight: .semibold)
        title.textColor = GalleryStyle.title
        subtitle.font = .systemFont(ofSize: 11)
        subtitle.textColor = .secondaryLabelColor
        for label in [title, subtitle] { label.lineBreakMode = .byTruncatingTail }
        for child in [picture, symbol, title, subtitle] as [NSView] { content.addSubview(child) }
        updateShadow()
        setAccessibilityElement(true)
        setAccessibilityRole(.button)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override var isFlipped: Bool { true }

    override func layout() {
        super.layout()
        content.frame = bounds
        let width = bounds.width, imageHeight = bounds.height - Self.textHeight
        picture.frame = NSRect(x: 0, y: 0, width: width, height: imageHeight)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        image.frame = picture.bounds
        image.contentsScale = window?.backingScaleFactor ?? 2
        CATransaction.commit()
        symbol.frame = picture.frame
        title.frame = NSRect(x: 12, y: imageHeight + 9, width: width - 24, height: 18)
        subtitle.frame = NSRect(x: 12, y: imageHeight + 29, width: width - 24, height: 16)
        layer?.shadowPath = CGPath(
            roundedRect: bounds, cornerWidth: GalleryStyle.radius, cornerHeight: GalleryStyle.radius, transform: nil)
    }

    private func updateShadow() {
        let shadow = NSShadow()
        shadow.shadowColor = .black.withAlphaComponent(isHovered ? 0.22 : 0.08)
        shadow.shadowBlurRadius = isHovered ? 14 : 5
        shadow.shadowOffset = NSSize(width: 0, height: isHovered ? -4 : -1)
        self.shadow = shadow
    }

    func show(_ example: GalleryExample, symbol: String) {
        name = example.name
        let titles = example.titles
        title.stringValue = titles.title
        subtitle.stringValue = titles.subtitle
        toolTip = titles.subtitle
        setAccessibilityLabel(titles.title)
        setAccessibilityIdentifier(example.name)
        isHovered = false
        if let known = GalleryThumbnail.cached(name) { return show(known) }
        self.symbol.image = GalleryStyle.symbol(symbol)
        self.symbol.isHidden = false
        setPicture(nil)
        let name = name
        GalleryThumbnail.load(name) { [weak self] picture in
            if self?.name == name { self?.show(picture) }
        }
    }

    private func show(_ thumbnail: GalleryThumbnail) {
        symbol.isHidden = true
        setPicture(thumbnail)
    }

    private func setPicture(_ thumbnail: GalleryThumbnail?) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        image.contents = thumbnail?.image
        CATransaction.commit()
        // The picture need not have the proportions of the card.
        picture.color = thumbnail.flatMap { NSColor(cgColor: $0.edge) } ?? .clear
    }

    // MARK: Mouse

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if area != nil { return }
        let area = NSTrackingArea(
            rect: .zero, options: [.activeInKeyWindow, .mouseEnteredAndExited, .inVisibleRect], owner: self,
            userInfo: nil)
        addTrackingArea(area)
        self.area = area
    }

    override func resetCursorRects() { addCursorRect(bounds, cursor: .pointingHand) }
    override func mouseEntered(with event: NSEvent) { isHovered = true }
    override func mouseExited(with event: NSEvent) { isHovered = false }
    override func mouseDown(with event: NSEvent) { alphaValue = 0.7 }
    override func mouseUp(with event: NSEvent) {
        alphaValue = 1
        if bounds.contains(convert(event.locationInWindow, from: nil)) { onOpen?() }
    }

    override func accessibilityPerformPress() -> Bool {
        onOpen?()
        return onOpen != nil
    }
}
#endif
