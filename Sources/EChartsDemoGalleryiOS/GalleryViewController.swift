// GalleryViewController.swift — all charts on one page, after the examples page of the ECharts website: the
// categories in a column at the left (in a row at the top of a narrow window), a card for each example.
#if canImport(UIKit)
import GalleryCore
import UIKit

enum GalleryStyle {
    static let background = color(0xF3F4FA, 0x000000)
    static let card = color(0xFFFFFF, 0x1C1C1E)
    static let title = color(0x1F2A52, 0xE8EAF2)
    static let accent = color(0xD9365B, 0xFF6B88)

    private static func color(_ light: UInt32, _ dark: UInt32) -> UIColor {
        func color(_ hex: UInt32) -> UIColor {
            return UIColor(
                red: CGFloat(hex >> 16) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255,
                alpha: 1)
        }
        return UIColor { color($0.userInterfaceStyle == .dark ? dark : light) }
    }
}

final class GalleryViewController: UIViewController {
    private struct Item: Hashable {
        let section: String
        let example: String
    }

    private var sections = GallerySection.all
    private var examples: [String: GalleryExample] = [:]
    private let categories = CategoryList()
    private let divider = UIView()
    private lazy var grid = UICollectionView(frame: .zero, collectionViewLayout: makeLayout())
    private var source: UICollectionViewDiffableDataSource<String, Item>!
    private var widths: [NSLayoutConstraint] = []
    private var heights: [NSLayoutConstraint] = []
    /// The category that was tapped stays selected while the page scrolls to it.
    private var target: String?
    private var query = ""
    private let nothing = UILabel()

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { ExampleViewController.prepareScript() }
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        title = "图表示例"
        view.backgroundColor = GalleryStyle.background
        for section in sections { for example in section.examples { examples[example.name] = example } }

        let search = UISearchController(searchResultsController: nil)
        search.searchResultsUpdater = self
        search.obscuresBackgroundDuringPresentation = false
        search.searchBar.placeholder = "搜索 \(examples.count) 个示例"
        navigationItem.searchController = search
        navigationItem.hidesSearchBarWhenScrolling = false
        navigationItem.backButtonTitle = "示例"

        grid.backgroundColor = .clear
        grid.delegate = self
        grid.keyboardDismissMode = .onDrag
        divider.backgroundColor = .separator
        categories.onSelect = { [weak self] in self?.scroll(to: $0) }
        nothing.text = "没有找到相关示例"
        nothing.textColor = .secondaryLabel
        // In the middle of what the keyboard leaves
        let free = UILayoutGuide()
        view.addLayoutGuide(free)
        for child in [grid, categories, divider, nothing] as [UIView] {
            child.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(child)
        }
        let guide = view.safeAreaLayoutGuide
        let line = 1 / UIScreen.main.scale
        // The categories in a column, or in a row.
        widths = [
            categories.widthAnchor.constraint(equalToConstant: 176),
            categories.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            divider.widthAnchor.constraint(equalToConstant: line),
            divider.leadingAnchor.constraint(equalTo: categories.trailingAnchor),
            divider.topAnchor.constraint(equalTo: guide.topAnchor),
            grid.leadingAnchor.constraint(equalTo: divider.trailingAnchor),
            grid.topAnchor.constraint(equalTo: view.topAnchor),
        ]
        heights = [
            categories.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            categories.heightAnchor.constraint(equalToConstant: 48),
            divider.heightAnchor.constraint(equalToConstant: line),
            divider.topAnchor.constraint(equalTo: categories.bottomAnchor),
            divider.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            grid.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            grid.topAnchor.constraint(equalTo: divider.bottomAnchor),
        ]
        NSLayoutConstraint.activate([
            categories.topAnchor.constraint(equalTo: guide.topAnchor),
            categories.leadingAnchor.constraint(equalTo: guide.leadingAnchor),
            divider.trailingAnchor.constraint(equalTo: view.trailingAnchor).withPriority(.defaultLow),
            divider.bottomAnchor.constraint(equalTo: view.bottomAnchor).withPriority(.defaultLow),
            grid.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            grid.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            free.topAnchor.constraint(equalTo: guide.topAnchor),
            free.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
            nothing.centerXAnchor.constraint(equalTo: grid.centerXAnchor),
            nothing.centerYAnchor.constraint(equalTo: free.centerYAnchor),
        ])

        let card = UICollectionView.CellRegistration<ExampleCell, Item> { [weak self] cell, _, item in
            guard let example = self?.examples[item.example] else { return }
            cell.show(example, symbol: self?.sections.first { $0.id == item.section }?.symbol ?? "chart.bar")
        }
        source = UICollectionViewDiffableDataSource(collectionView: grid) { grid, indexPath, item in
            grid.dequeueConfiguredReusableCell(using: card, for: indexPath, item: item)
        }
        let header = UICollectionView.SupplementaryRegistration<SectionHeader>(
            elementKind: UICollectionView.elementKindSectionHeader
        ) { [weak self] header, _, indexPath in
            guard let section = self?.sections[indexPath.section] else { return }
            header.show(section)
        }
        source.supplementaryViewProvider = { grid, _, indexPath in
            grid.dequeueConfiguredReusableSupplementary(using: header, for: indexPath)
        }
        reload()
    }

    override func viewWillLayoutSubviews() {
        super.viewWillLayoutSubviews()
        let isWide = view.bounds.width >= 700
        if widths[0].isActive != isWide || !heights[0].isActive == !isWide {
            NSLayoutConstraint.deactivate(isWide ? heights : widths)
            NSLayoutConstraint.activate(isWide ? widths : heights)
            categories.isColumn = isWide
        }
    }

    private func reload() {
        sections = GallerySection.matching(query)
        var snapshot = NSDiffableDataSourceSnapshot<String, Item>()
        for section in sections {
            snapshot.appendSections([section.id])
            snapshot.appendItems(section.examples.map { Item(section: section.id, example: $0.name) })
        }
        source.apply(snapshot, animatingDifferences: false)
        categories.sections = sections
        nothing.isHidden = !sections.isEmpty
        // The headers show the number of examples.
        for case let header as SectionHeader in grid.visibleSupplementaryViews(
            ofKind: UICollectionView.elementKindSectionHeader) {
            if let section = sections.first(where: { $0.id == header.id }) { header.show(section) }
        }
        markCategory()
    }

    private func makeLayout() -> UICollectionViewLayout {
        return UICollectionViewCompositionalLayout { _, environment in
            let spacing: CGFloat = environment.container.effectiveContentSize.width >= 600 ? 20 : 12
            let width = environment.container.effectiveContentSize.width - spacing
            let columns = max(2, Int(width / 236))
            let cardWidth = width / CGFloat(columns) - spacing
            let item = NSCollectionLayoutItem(
                layoutSize: .init(widthDimension: .fractionalWidth(1), heightDimension: .fractionalHeight(1)))
            let group = NSCollectionLayoutGroup.horizontal(
                layoutSize: .init(
                    widthDimension: .fractionalWidth(1),
                    heightDimension: .absolute(cardWidth * ExampleCell.aspect + ExampleCell.textHeight)),
                subitem: item, count: columns)
            group.interItemSpacing = .fixed(spacing)
            let section = NSCollectionLayoutSection(group: group)
            section.interGroupSpacing = spacing
            section.contentInsets = .init(top: 12, leading: spacing, bottom: 28, trailing: spacing)
            section.boundarySupplementaryItems = [
                .init(
                    layoutSize: .init(widthDimension: .fractionalWidth(1), heightDimension: .absolute(44)),
                    elementKind: UICollectionView.elementKindSectionHeader, alignment: .top)
            ]
            return section
        }
    }

    // MARK: Categories

    private func scroll(to id: String) {
        guard let index = sections.firstIndex(where: { $0.id == id }), let layout = grid.collectionViewLayout
            .layoutAttributesForSupplementaryView(
                ofKind: UICollectionView.elementKindSectionHeader, at: IndexPath(item: 0, section: index))
        else { return }
        let insets = grid.adjustedContentInset
        let last = max(-insets.top, grid.contentSize.height + insets.bottom - grid.bounds.height)
        let offset = CGPoint(x: 0, y: min(layout.frame.minY - insets.top, last))
        target = abs(offset.y - grid.contentOffset.y) > 1 ? id : nil
        grid.setContentOffset(offset, animated: true)
        categories.select(id)
    }

    /// Marks the category at the top of the page.
    private func markCategory() {
        guard target == nil else { return }
        let top = grid.contentOffset.y + grid.adjustedContentInset.top + 60
        let current = sections.indices.last { index in
            let header = grid.collectionViewLayout.layoutAttributesForSupplementaryView(
                ofKind: UICollectionView.elementKindSectionHeader, at: IndexPath(item: 0, section: index))
            return header.map { $0.frame.minY <= top } ?? false
        }
        categories.select(sections.isEmpty ? nil : sections[current ?? 0].id)
    }

    // MARK: Examples

    func show(_ example: GalleryExample, animated: Bool) {
        navigationController?.pushViewController(ExampleViewController(example), animated: animated)
    }
}

extension GalleryViewController: UICollectionViewDelegate, UISearchResultsUpdating {
    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        collectionView.deselectItem(at: indexPath, animated: true)
        show(sections[indexPath.section].examples[indexPath.item], animated: true)
    }

    func scrollViewDidScroll(_ scrollView: UIScrollView) { markCategory() }
    func scrollViewDidEndScrollingAnimation(_ scrollView: UIScrollView) { target = nil }
    func scrollViewWillBeginDragging(_ scrollView: UIScrollView) { target = nil }

    func updateSearchResults(for search: UISearchController) {
        // It is also called when the search starts and ends.
        guard let text = search.searchBar.text, text != query else { return }
        query = text
        target = nil
        reload()
        grid.layoutIfNeeded()
        grid.setContentOffset(CGPoint(x: 0, y: -grid.adjustedContentInset.top), animated: false)
    }
}

private extension NSLayoutConstraint {
    func withPriority(_ priority: UILayoutPriority) -> NSLayoutConstraint {
        self.priority = priority
        return self
    }
}

// MARK: - The categories

private final class CategoryList: UIView, UICollectionViewDataSource, UICollectionViewDelegate {
    var onSelect: ((String) -> Void)?
    var sections: [GallerySection] = [] {
        didSet { if oldValue.map(\.id) != sections.map(\.id) { list.reloadData() } }
    }
    var isColumn = false {
        didSet {
            list.setCollectionViewLayout(isColumn ? column : row, animated: false)
            list.reloadData()
        }
    }
    private var selected: String?
    private let row: UICollectionViewFlowLayout = {
        let layout = UICollectionViewFlowLayout()
        layout.scrollDirection = .horizontal
        layout.estimatedItemSize = UICollectionViewFlowLayout.automaticSize
        layout.minimumInteritemSpacing = 4
        layout.sectionInset = UIEdgeInsets(top: 6, left: 8, bottom: 6, right: 8)
        return layout
    }()
    private let column: UICollectionViewLayout = {
        var configuration = UICollectionLayoutListConfiguration(appearance: .plain)
        configuration.showsSeparators = false
        configuration.backgroundColor = .clear
        return UICollectionViewCompositionalLayout.list(using: configuration)
    }()
    private lazy var list = UICollectionView(frame: bounds, collectionViewLayout: row)

    override init(frame: CGRect) {
        super.init(frame: frame)
        list.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        list.backgroundColor = .clear
        list.showsHorizontalScrollIndicator = false
        list.showsVerticalScrollIndicator = false
        list.dataSource = self
        list.delegate = self
        list.register(Cell.self, forCellWithReuseIdentifier: "cell")
        addSubview(list)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func select(_ id: String?) {
        guard id != selected else { return }
        selected = id
        for path in list.indexPathsForVisibleItems { (list.cellForItem(at: path) as? Cell)?.isMarked = isMarked(path) }
        guard let id, let index = sections.firstIndex(where: { $0.id == id }), window != nil else { return }
        list.scrollToItem(
            at: IndexPath(item: index, section: 0), at: isColumn ? .centeredVertically : .centeredHorizontally,
            animated: true)
    }

    private func isMarked(_ path: IndexPath) -> Bool { sections[path.item].id == selected }

    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int {
        return sections.count
    }

    func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
        let cell = collectionView.dequeueReusableCell(withReuseIdentifier: "cell", for: indexPath) as! Cell
        cell.show(sections[indexPath.item])
        cell.isMarked = isMarked(indexPath)
        return cell
    }

    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        onSelect?(sections[indexPath.item].id)
    }

    private final class Cell: UICollectionViewCell {
        private let icon = UIImageView()
        private let label = UILabel()
        /// The cell keeps its size when it is marked.
        private lazy var width = label.widthAnchor.constraint(greaterThanOrEqualToConstant: 0)
        private static let markedFont = UIFont.systemFont(ofSize: 14, weight: .semibold)
        var isMarked = false {
            didSet {
                let color = isMarked ? GalleryStyle.accent : UIColor.secondaryLabel
                icon.tintColor = color
                label.textColor = isMarked ? color : .label
                label.font = isMarked ? Cell.markedFont : .systemFont(ofSize: 14)
                contentView.backgroundColor = isMarked ? GalleryStyle.accent.withAlphaComponent(0.1) : .clear
                accessibilityTraits = isMarked ? [.button, .selected] : .button
            }
        }

        override init(frame: CGRect) {
            super.init(frame: frame)
            contentView.layer.cornerRadius = 8
            icon.contentMode = .scaleAspectFit
            icon.preferredSymbolConfiguration = .init(pointSize: 13)
            let stack = UIStackView(arrangedSubviews: [icon, label])
            stack.spacing = 8
            stack.alignment = .center
            stack.translatesAutoresizingMaskIntoConstraints = false
            contentView.addSubview(stack)
            NSLayoutConstraint.activate([
                icon.widthAnchor.constraint(equalToConstant: 20),
                width,
                stack.heightAnchor.constraint(equalToConstant: 36),
                stack.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 10),
                stack.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -10),
                stack.topAnchor.constraint(equalTo: contentView.topAnchor),
                stack.bottomAnchor.constraint(equalTo: contentView.bottomAnchor),
            ])
            isAccessibilityElement = true
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

        func show(_ section: GallerySection) {
            icon.image = UIImage(systemName: section.symbol) ?? UIImage(systemName: "chart.bar")
            label.text = section.title
            width.constant = (section.title as NSString).size(withAttributes: [.font: Cell.markedFont]).width.rounded(.up)
            accessibilityLabel = section.title
        }
    }
}

// MARK: - Cells

private final class SectionHeader: UICollectionReusableView {
    private(set) var id = ""
    private let label = UILabel()
    private let line = UIView()

    override init(frame: CGRect) {
        super.init(frame: frame)
        line.backgroundColor = .separator
        for child in [label, line] {
            child.translatesAutoresizingMaskIntoConstraints = false
            addSubview(child)
        }
        NSLayoutConstraint.activate([
            label.leadingAnchor.constraint(equalTo: leadingAnchor),
            label.trailingAnchor.constraint(lessThanOrEqualTo: trailingAnchor),
            label.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -8),
            line.leadingAnchor.constraint(equalTo: leadingAnchor),
            line.trailingAnchor.constraint(equalTo: trailingAnchor),
            line.bottomAnchor.constraint(equalTo: bottomAnchor),
            line.heightAnchor.constraint(equalToConstant: 0.5),
        ])
        accessibilityTraits = .header
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func show(_ section: GallerySection) {
        id = section.id
        let text = NSMutableAttributedString(
            string: section.title, attributes: [.font: UIFont.systemFont(ofSize: 20, weight: .semibold)])
        text.append(NSAttributedString(
            string: "  \(section.id) · \(section.examples.count)",
            attributes: [.font: UIFont.systemFont(ofSize: 14), .foregroundColor: UIColor.secondaryLabel]))
        label.attributedText = text
    }
}

private final class ExampleCell: UICollectionViewCell {
    static let aspect: CGFloat = 0.72
    static let textHeight: CGFloat = 56

    private let image = UIImageView()
    private let title = UILabel()
    private let subtitle = UILabel()
    private var name = ""

    override init(frame: CGRect) {
        super.init(frame: frame)
        contentView.backgroundColor = GalleryStyle.card
        contentView.layer.cornerRadius = 8
        contentView.layer.masksToBounds = true
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowOpacity = 0.06
        layer.shadowRadius = 6
        layer.shadowOffset = CGSize(width: 0, height: 2)
        image.tintColor = .quaternaryLabel
        image.clipsToBounds = true
        title.font = .systemFont(ofSize: 14, weight: .semibold)
        title.textColor = GalleryStyle.title
        subtitle.font = .systemFont(ofSize: 12)
        subtitle.textColor = .secondaryLabel
        for child in [image, title, subtitle] as [UIView] { contentView.addSubview(child) }
        isAccessibilityElement = true
        accessibilityTraits = .button
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    override var isHighlighted: Bool {
        didSet { contentView.alpha = isHighlighted ? 0.6 : 1 }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        let width = bounds.width, imageHeight = bounds.height - Self.textHeight
        image.frame = CGRect(x: 0, y: 0, width: width, height: imageHeight)
        title.frame = CGRect(x: 12, y: imageHeight + 9, width: width - 24, height: 19)
        subtitle.frame = CGRect(x: 12, y: imageHeight + 29, width: width - 24, height: 17)
        layer.shadowPath = UIBezierPath(roundedRect: bounds, cornerRadius: 8).cgPath
    }

    func show(_ example: GalleryExample, symbol: String) {
        name = example.name
        (title.text, subtitle.text) = example.titles
        accessibilityLabel = example.titles.title
        accessibilityIdentifier = example.name
        let name = name
        if let known = GalleryThumbnail.cached(name) { return show(known) }
        image.contentMode = .center
        image.backgroundColor = .clear
        image.image = UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: 34))
        GalleryThumbnail.load(name) { [weak self] picture in
            if self?.name == name { self?.show(picture) }
        }
    }

    private func show(_ picture: GalleryThumbnail) {
        image.contentMode = .scaleAspectFit
        image.image = UIImage(cgImage: picture.image)
        // The picture need not have the proportions of the card.
        image.backgroundColor = UIColor(cgColor: picture.edge)
    }
}
#endif
