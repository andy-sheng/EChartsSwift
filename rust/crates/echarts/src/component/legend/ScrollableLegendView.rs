// Ported from echarts/src/component/legend/ScrollableLegendView.ts — keep in sync with upstream
//! Separate legend and scrollable legend to reduce package size.

use std::cell::Cell;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Value};
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path, ZRText};
use zrender::El;

use super::getOrient;
use super::legendView::{LegendDataIndex, LegendView};
use crate::animation::basicTransition::updateProps;
use crate::core::Api;
use crate::model::ComponentModel;
use crate::util::graphic::createIcon;
use crate::util::layout::{boxLayout, LayoutOrient};

struct PageInfo {
    contentPosition: [f64; 2],
    pageCount: usize,
    /// `None` when data item not found.
    pageIndex: Option<usize>,
    /// `None` when no previous page.
    pagePrevDataIndex: Option<usize>,
    /// `None` when no next page.
    pageNextDataIndex: Option<usize>,
}

#[derive(Clone, Copy)]
struct ItemInfo {
    /// Start
    s: f64,
    /// End
    e: f64,
    /// Index
    i: usize,
}

/// What a scrollable legend has in addition to `LegendView`
pub(super) struct ScrollableLegendView {
    _contentGroup: El,
    _containerGroup: El,
    /// upstream: `_containerGroup.__rectSize`
    _containerRectSize: Cell<f64>,
    _controllerGroup: El,
    _showController: Cell<bool>,
}

fn position(rect: &BoundingRect) -> [f64; 2] {
    [rect.x, rect.y]
}

fn size(rect: &BoundingRect) -> [f64; 2] {
    [rect.width, rect.height]
}

impl ScrollableLegendView {
    pub fn new(contentGroup: &El) -> ScrollableLegendView {
        ScrollableLegendView {
            _contentGroup: contentGroup.clone(),
            _containerGroup: Group::new(),
            _containerRectSize: Cell::new(f64::NAN),
            _controllerGroup: Group::new(),
            _showController: Cell::new(false),
        }
    }

    pub fn init(&self, group: &El) {
        group.add(&self._containerGroup);
        self._containerGroup.add(&self._contentGroup);

        group.add(&self._controllerGroup);
    }

    pub fn resetInner(&self) {
        self._controllerGroup.removeAll();
        self._containerGroup.removeClipPath();
        self._containerRectSize.set(f64::NAN);
    }

    /// The part of `renderInner` after `super.renderInner`
    pub fn renderController(self: &Rc<Self>, legendModel: &Rc<ComponentModel>, api: &Api) {
        let controllerGroup = &self._controllerGroup;

        // FIXME: support be 'auto' adapt to size number text length,
        // e.g., '3/12345' should not overlap with the control arrow button.
        let pageIconSize = legendModel.getIgnoreParent("pageIconSize");
        let pageIconSizeArr = match pageIconSize.as_array() {
            Some(_) => [0, 1].map(|i| pageIconSize.at(i).to_number()),
            None => [pageIconSize.to_number(); 2],
        };

        let createPageButton = |name: &'static str, iconIdx: usize| {
            let orientName = ["horizontal", "vertical"][getOrient(legendModel).index()];
            let pageIcons = legendModel.getIgnoreParent("pageIcons");
            let icon = createIcon(
                &pageIcons.get(orientName).at(iconIdx).to_js_string(),
                &obj! {},
                Some(BoundingRect {
                    x: -pageIconSizeArr[0] / 2.0,
                    y: -pageIconSizeArr[1] / 2.0,
                    width: pageIconSizeArr[0],
                    height: pageIconSizeArr[1],
                }),
            );
            let Some(icon) = icon else { return };
            // Buttons will be created in each render, so we do not need
            // to worry about avoiding using legendModel kept in scope.
            let (this, legendModel, api): (Weak<Self>, _, _) = (Rc::downgrade(self), legendModel.clone(), api.clone());
            icon.events.on("click", move |_| {
                if let Some(this) = this.upgrade() {
                    this._pageGo(name, &legendModel, &api);
                }
            });
            *icon.name.borrow_mut() = name.into();
            controllerGroup.add(&icon);
        };

        createPageButton("pagePrev", 0);

        let pageTextStyleModel = legendModel.getModel("pageTextStyle");
        let pageText = ZRText::new(obj! {
            // Placeholder to calculate a proper layout.
            text: "xx/xx",
            fill: pageTextStyleModel.getTextColor(false),
            font: pageTextStyleModel.getFont(),
            verticalAlign: "middle",
            align: "center",
        });
        *pageText.name.borrow_mut() = "pageText".into();
        pageText.silent.set(true);
        controllerGroup.add(&pageText);

        createPageButton("pageNext", 1);
    }

    pub fn layoutInner(
        &self, view: &LegendView, legendModel: &Rc<ComponentModel>, maxSize: &BoundingRect, isFirstRender: bool,
        selector: &Value, selectorPosition: &Value,
    ) -> BoundingRect {
        let selectorGroup = &view._selectorGroup;

        // The dimension along the orient and the other one
        let along = getOrient(legendModel).index();
        let across = 1 - along;

        if selector.truthy() {
            // Buttons in selectorGroup always layout horizontally
            let selectorItemGap = legendModel.getIgnoreParent("selectorItemGap").to_number();
            boxLayout(LayoutOrient::Horizontal, selectorGroup, selectorItemGap, f64::INFINITY, f64::INFINITY);
        }

        let selectorButtonGap = legendModel.getIgnoreParent("selectorButtonGap").to_number();
        let selectorRect = selectorGroup.getBoundingRect();
        let mut selectorPos = position(&selectorRect).map(|v| -v);
        let selectorSize = size(&selectorRect);

        let mut processMaxSize = size(maxSize);
        if selector.truthy() {
            processMaxSize[along] -= selectorSize[along] + selectorButtonGap;
        }

        let (mut mainPos, mut mainSize) =
            self._layoutContentAndController(legendModel, isFirstRender, processMaxSize, along, across);

        if selector.truthy() {
            if selectorPosition.is("end") {
                selectorPos[along] += mainSize[along] + selectorButtonGap;
            } else {
                let offset = selectorSize[along] + selectorButtonGap;
                selectorPos[along] -= offset;
                mainPos[along] -= offset;
            }
            mainSize[along] += selectorSize[along] + selectorButtonGap;

            selectorPos[across] += mainPos[across] + mainSize[across] / 2.0 - selectorSize[across] / 2.0;
            mainSize[across] = mainSize[across].max(selectorSize[across]);
            mainPos[across] = mainPos[across].min(position(&selectorRect)[across] + selectorPos[across]);

            selectorGroup.setPosition(selectorPos[0], selectorPos[1]);
            selectorGroup.markRedraw();
        }

        BoundingRect { x: mainPos[0], y: mainPos[1], width: mainSize[0], height: mainSize[1] }
    }

    /// @return The position and the size of the main rect
    fn _layoutContentAndController(
        &self, legendModel: &Rc<ComponentModel>, isFirstRender: bool, maxSize: [f64; 2], along: usize, across: usize,
    ) -> ([f64; 2], [f64; 2]) {
        let contentGroup = &self._contentGroup;
        let containerGroup = &self._containerGroup;
        let controllerGroup = &self._controllerGroup;
        let gap = |name: &str| legendModel.getIgnoreParent(name);

        // Place items in contentGroup.
        let mut maxBox = [f64::INFINITY; 2];
        maxBox[across] = maxSize[across];
        // upstream passes `!orientIdx ? null : maxSize.width, orientIdx ? null : maxSize.height`
        boxLayout(getOrient(legendModel), contentGroup, legendModel.get("itemGap").to_number(), maxBox[0], maxBox[1]);

        // Buttons in controller are layout always horizontally.
        let pageButtonItemGap = gap("pageButtonItemGap").to_number();
        boxLayout(LayoutOrient::Horizontal, controllerGroup, pageButtonItemGap, f64::INFINITY, f64::INFINITY);

        let contentRect = contentGroup.getBoundingRect();
        let controllerRect = controllerGroup.getBoundingRect();
        let (contentSize, controllerSize) = (size(&contentRect), size(&controllerRect));
        let showController = contentSize[along] > maxSize[along];
        self._showController.set(showController);

        // In case that the inner elements of contentGroup layout do not based on [0, 0]
        let mut contentPos = position(&contentRect).map(|v| -v);
        // Remain contentPos when scroll animation perfroming.
        // If first rendering, `contentGroup.position` is [0, 0], which
        // does not make sense and may cause unexepcted animation if adopted.
        if !isFirstRender {
            let tf = contentGroup.tf();
            contentPos[along] = [tf.x, tf.y][along];
        }

        // Layout container group based on 0.
        let mut containerPos = [0.0; 2];
        let mut controllerPos = position(&controllerRect).map(|v| -v);
        let pageButtonGap = gap("pageButtonGap").or(gap("itemGap")).to_number();

        // Place containerGroup and controllerGroup and contentGroup.
        if showController {
            // controller is on the right / bottom.
            if gap("pageButtonPosition").is("end") {
                controllerPos[along] += maxSize[along] - controllerSize[along];
            }
            // controller is on the left / top.
            else {
                containerPos[along] += controllerSize[along] + pageButtonGap;
            }
        }

        // Always align controller to content as 'middle'.
        controllerPos[across] += contentSize[across] / 2.0 - controllerSize[across] / 2.0;

        for (group, pos) in [(contentGroup, contentPos), (containerGroup, containerPos), (controllerGroup, controllerPos)] {
            group.setPosition(pos[0], pos[1]);
        }

        // Calculate `mainRect` and set `clipPath`.
        // mainRect should not be calculated by `this.group.getBoundingRect()`
        // for sake of the overflow.
        let mut mainPos = [0.0; 2];
        let mut mainSize = [0.0; 2];

        // Consider content may be overflow (should be clipped).
        mainSize[along] = if showController { maxSize[along] } else { contentSize[along] };
        mainSize[across] = contentSize[across].max(controllerSize[across]);

        // `containerRect[yx] + containerPos[1 - orientIdx]` is 0.
        mainPos[across] = (position(&controllerRect)[across] + controllerPos[across]).min(0.0);

        self._containerRectSize.set(maxSize[along]);
        if showController {
            let mut clipSize = [0.0; 2];
            clipSize[along] = (maxSize[along] - controllerSize[along] - pageButtonGap).max(0.0);
            clipSize[across] = mainSize[across];
            containerGroup.setClipPath(&Path::new(RectShape {
                width: clipSize[0],
                height: clipSize[1],
                ..Default::default()
            }));
            // Consider content may be larger than container, container rect
            // can not be obtained from `containerGroup.getBoundingRect()`.
            self._containerRectSize.set(clipSize[along]);
        } else {
            // Do not remove or ignore controller. Keep them set as placeholders.
            controllerGroup.eachChild(|child, _| {
                child.attr(&obj! { invisible: true, silent: true });
            });
        }

        // Content translate animation.
        let pageInfo = self._getPageInfo(legendModel);
        if pageInfo.pageIndex.is_some() {
            let props = obj! { x: pageInfo.contentPosition[0], y: pageInfo.contentPosition[1] };
            // When switch from "show controller" to "not show controller", view should be
            // updated immediately without animation, otherwise causes weird effect.
            if showController {
                updateProps(contentGroup, &props, &**legendModel, None);
            } else {
                contentGroup.stopAnimation(None, false);
                contentGroup.attr(&props);
            }
        }

        self._updatePageInfoView(legendModel, &pageInfo);

        (mainPos, mainSize)
    }

    fn _pageGo(&self, to: &str, legendModel: &ComponentModel, api: &Api) {
        let pageInfo = self._getPageInfo(legendModel);
        let scrollDataIndex =
            if to == "pagePrev" { pageInfo.pagePrevDataIndex } else { pageInfo.pageNextDataIndex };

        if let Some(scrollDataIndex) = scrollDataIndex {
            let payload =
                obj! { type: "legendScroll", scrollDataIndex: scrollDataIndex, legendId: legendModel.id.clone() };
            api.dispatchAction(payload.into());
        }
    }

    fn _updatePageInfoView(&self, legendModel: &ComponentModel, pageInfo: &PageInfo) {
        let controllerGroup = &self._controllerGroup;

        for (name, dataIndex) in
            [("pagePrev", pageInfo.pagePrevDataIndex), ("pageNext", pageInfo.pageNextDataIndex)]
        {
            let canJump = dataIndex.is_some();
            if let Some(icon) = controllerGroup.childOfName(name) {
                let color = if canJump { "pageIconColor" } else { "pageIconInactiveColor" };
                icon.setStyleValue("fill", legendModel.getIgnoreParent(color));
                *icon.cursor.borrow_mut() = if canJump { "pointer" } else { "default" }.into();
            }
        }

        let pageText = controllerGroup.childOfName("pageText");
        let pageFormatter = legendModel.get("pageFormatter");
        let current = pageInfo.pageIndex.map_or(0, |pageIndex| pageIndex + 1);
        let total = pageInfo.pageCount;

        if let Some(pageText) = pageText.filter(|_| pageFormatter.truthy()) {
            let text = match &pageFormatter {
                Value::Func(pageFormatter) => (pageFormatter.0)(&[obj! { current: current, total: total }.into()]),
                _ => pageFormatter
                    .to_js_string()
                    .replacen("{current}", &current.to_string(), 1)
                    .replacen("{total}", &total.to_string(), 1)
                    .into(),
            };
            pageText.setStyleValue("text", text);
        }
    }

    fn _getPageInfo(&self, legendModel: &ComponentModel) -> PageInfo {
        let scrollDataIndex = legendModel.getIgnoreParent("scrollDataIndex");
        let contentGroup = &self._contentGroup;
        let containerRectSize = self._containerRectSize.get();
        let along = getOrient(legendModel).index();

        let children = contentGroup.children();
        let targetItemIndex = self._findTargetItemIndex(&scrollDataIndex);
        let itemCount = children.len();
        let pCount = usize::from(itemCount != 0);

        let tf = contentGroup.tf();
        let mut result = PageInfo {
            contentPosition: [tf.x, tf.y],
            pageCount: pCount,
            // upstream: `pCount - 1`
            pageIndex: (pCount > 0).then_some(0),
            pagePrevDataIndex: None,
            pageNextDataIndex: None,
        };

        let getItemInfo = |index: usize| {
            let el = children.get(index)?;
            let itemRect = el.getBoundingRect();
            let start = position(&itemRect)[along] + [el.tf().x, el.tf().y][along];
            Some(ItemInfo {
                s: start,
                e: start + size(&itemRect)[along],
                i: el.tryInner::<LegendDataIndex>().map_or(0, |index| index.0),
            })
        };

        let intersect =
            |itemInfo: &ItemInfo, winStart: f64| itemInfo.e >= winStart && itemInfo.s <= winStart + containerRectSize;

        let Some((targetItemIndex, targetItemInfo)) = targetItemIndex.and_then(|i| Some((i, getItemInfo(i)?))) else {
            return result;
        };

        result.contentPosition[along] = -targetItemInfo.s;

        // Strategy:
        // (1) Always align based on the left/top most item.
        // (2) It is user-friendly that the last item shown in the
        // current window is shown at the begining of next window.
        // Otherwise if half of the last item is cut by the window,
        // it will have no chance to display entirely.
        // (3) Consider that item size probably be different, we
        // have calculate pageIndex by size rather than item index,
        // and we can not get page index directly by division.
        // (4) The window is to narrow to contain more than
        // one item, we should make sure that the page can be fliped.

        let mut winStartItemInfo = targetItemInfo;
        let mut winEndItemInfo = targetItemInfo;
        for i in targetItemIndex + 1..=itemCount {
            let currItemInfo = getItemInfo(i);
            let startsPage = match &currItemInfo {
                // Half of the last item is out of the window.
                None => winEndItemInfo.e > winStartItemInfo.s + containerRectSize,
                // If the current item does not intersect with the window, the new page
                // can be started at the current item or the last item.
                Some(currItemInfo) => !intersect(currItemInfo, winStartItemInfo.s),
            };
            if startsPage {
                let next = if winEndItemInfo.i > winStartItemInfo.i {
                    Some(winEndItemInfo)
                } else {
                    // e.g., when page size is smaller than item size.
                    currItemInfo
                };
                if let Some(next) = next {
                    winStartItemInfo = next;
                    result.pageNextDataIndex.get_or_insert(next.i);
                    result.pageCount += 1;
                }
            }
            // Only the last round has no item.
            winEndItemInfo = currItemInfo.unwrap_or(winEndItemInfo);
        }

        let mut winStartItemInfo = targetItemInfo;
        let mut winEndItemInfo = targetItemInfo;
        for i in (0..=targetItemIndex).rev() {
            // `None` in the last round, which is the index -1
            let currItemInfo = i.checked_sub(1).and_then(getItemInfo);
            // If the the end item does not intersect with the window started
            // from the current item, a page can be settled.
            let isOutside = currItemInfo.as_ref().is_none_or(|curr| !intersect(&winEndItemInfo, curr.s));
            // e.g., when page size is smaller than item size.
            if isOutside && winStartItemInfo.i < winEndItemInfo.i {
                winEndItemInfo = winStartItemInfo;
                result.pagePrevDataIndex.get_or_insert(winStartItemInfo.i);
                result.pageCount += 1;
                result.pageIndex = result.pageIndex.map(|pageIndex| pageIndex + 1);
            }
            winStartItemInfo = currItemInfo.unwrap_or(winStartItemInfo);
        }

        result
    }

    fn _findTargetItemIndex(&self, targetDataIndex: &Value) -> Option<usize> {
        if !self._showController.get() {
            return Some(0);
        }

        let mut index = None;
        let mut defaultIndex = None;

        self._contentGroup.eachChild(|child, idx| {
            let legendDataIdx = child.tryInner::<LegendDataIndex>().map(|index| index.0);
            // FIXME
            // If the given targetDataIndex (from model) is illegal,
            // we use defaultIndex. But the index on the legend model and
            // action payload is still illegal. That case will not be
            // changed until some scenario requires.
            if defaultIndex.is_none() && legendDataIdx.is_some() {
                defaultIndex = Some(idx);
            }
            if legendDataIdx.is_some_and(|i| targetDataIndex.as_f64() == Some(i as f64)) {
                index = Some(idx);
            }
        });

        index.or(defaultIndex)
    }
}
