// Ported from echarts/src/component/legend/LegendView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path, ZRText};
use zrender::tool::color::{parse, stringify};
use zrender::El;

use super::scrollableLegendView::ScrollableLegendView;
use super::{getData, getOrient, isSelected};
use crate::component::helper::makeBackground;
use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, setLabelStyle, DefaultText, LabelStatesModels, SetLabelStyleOpt, TextCommonParams};
use crate::model::{ComponentModel, GlobalModel, Model, SeriesModel};
use crate::util::decal::createOrUpdatePatternFromDecal;
use crate::util::graphic::setTooltipConfig;
use crate::util::innerStore::getECData;
use crate::util::layout::{boxLayout, getLayoutRect, getRefContainer, LayoutOrient, Newline};
use crate::util::states::enableHoverEmphasis;
use crate::util::symbol::createSymbol;
use crate::view::{View, ViewHooks};
use crate::visual::tokens;

pub struct LegendIconParams {
    pub itemWidth: f64,
    pub itemHeight: f64,
    /// symbolType is from legend.icon, legend.data.icon, or series visual
    pub icon: Str,
    /// `number | 'inherit'`
    pub iconRotate: Value,
    pub symbolKeepAspect: bool,
    pub itemStyle: Object,
    pub lineStyle: Object,
}

/// upstream: `itemGroup.__legendDataIndex = dataIndex`
pub(super) struct LegendDataIndex(pub usize);

pub struct LegendView {
    pub(super) _contentGroup: El,
    _backgroundEl: RefCell<Option<El>>,
    pub(super) _selectorGroup: El,
    /// If first rendering, `contentGroup.position` is [0, 0], which
    /// does not make sense and may cause unexpected animation if adopted.
    _isFirstRender: Cell<bool>,

    /// What `ScrollableLegendView` adds and overrides
    _scrollable: Option<Rc<ScrollableLegendView>>,
}

impl LegendView {
    pub fn new(isScrollable: bool) -> LegendView {
        let _contentGroup = Group::new();
        LegendView {
            _scrollable: isScrollable.then(|| Rc::new(ScrollableLegendView::new(&_contentGroup))),
            _contentGroup,
            _backgroundEl: RefCell::default(),
            _selectorGroup: Group::new(),
            _isFirstRender: Cell::new(true),
        }
    }

    fn newlineDisabled(&self) -> bool {
        self._scrollable.is_some()
    }
}

impl ViewHooks for LegendView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        this.group.add(&self._contentGroup);
        this.group.add(&self._selectorGroup);

        if let Some(scrollable) = &self._scrollable {
            scrollable.init(&this.group);
        }
    }

    fn render(
        &self, this: &Rc<View>, legendModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value,
    ) {
        let isFirstRender = self._isFirstRender.replace(false);

        self.resetInner(this);

        if !legendModel.getIgnoreParent("show").truthy() {
            return;
        }

        let mut itemAlign = legendModel.get("align");
        let orient = getOrient(legendModel);
        if !itemAlign.truthy() || itemAlign.is("auto") {
            let isRight = legendModel.get("left").is("right") && orient == LayoutOrient::Vertical;
            itemAlign = if isRight { "right" } else { "left" }.into();
        }

        // selector has been normalized to an array in model
        let selector = legendModel.getIgnoreParent("selector");
        let mut selectorPosition = legendModel.getIgnoreParent("selectorPosition");
        if selector.truthy() && (!selectorPosition.truthy() || selectorPosition.is("auto")) {
            selectorPosition = if legendModel.get("orient").is("horizontal") { "end" } else { "start" }.into();
        }

        self.renderInner(&itemAlign, legendModel, ecModel, api, &selector);

        // Perform layout.
        let refContainer = getRefContainer(legendModel, api);
        let positionInfo = legendModel.getBoxLayoutParams();
        let padding = legendModel.get("padding");

        let maxSize = getLayoutRect(&positionInfo, &refContainer, &padding);

        let mainRect = match &self._scrollable {
            Some(scrollable) => {
                scrollable.layoutInner(self, legendModel, &maxSize, isFirstRender, &selector, &selectorPosition)
            }
            None => self.layoutInner(this, legendModel, &maxSize, &selector, &selectorPosition),
        };

        // Place mainGroup, based on the calculated `mainRect`.
        let mut mainInfo = obj! { width: mainRect.width, height: mainRect.height };
        mainInfo.defaults(&positionInfo);
        let layoutRect = getLayoutRect(&mainInfo, &refContainer, &padding);
        this.group.setPosition(layoutRect.x - mainRect.x, layoutRect.y - mainRect.y);
        this.group.markRedraw();

        // Render background after group is layout.
        // FXIME: most itemStyle options does not work in background because inherit is not handled yet.
        let backgroundEl = makeBackground(&mainRect, legendModel);
        this.group.add(&backgroundEl);
        *self._backgroundEl.borrow_mut() = Some(backgroundEl);
    }

    fn remove(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        self._contentGroup.removeAll();
        self._isFirstRender.set(true);
    }
}

/// The series or the data item that a legend item stands for. One of both is null.
struct ActionTarget {
    seriesName: Value,
    dataName: Value,
    api: Api,
    excludeSeriesId: Rc<Vec<Value>>,
}

impl LegendView {
    fn resetInner(&self, this: &View) {
        self._contentGroup.removeAll();
        if let Some(backgroundEl) = self._backgroundEl.take() {
            this.group.remove(&backgroundEl);
        }
        self._selectorGroup.removeAll();

        if let Some(scrollable) = &self._scrollable {
            scrollable.resetInner();
        }
    }

    fn renderInner(
        &self, itemAlign: &Value, legendModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, selector: &Value,
    ) {
        let contentGroup = &self._contentGroup;
        let mut legendDrawnMap: HashSet<Str> = HashSet::new();
        let selectMode = legendModel.get("selectedMode");
        let triggerEvent = legendModel.get("triggerEvent").truthy();

        let mut excludeSeriesId: Vec<Value> = Vec::new();
        ecModel.eachRawSeries(|seriesModel, _| {
            if !seriesModel.get("legendHoverLink").truthy() {
                excludeSeriesId.push(seriesModel.id.clone().into());
            }
        });
        let excludeSeriesId = Rc::new(excludeSeriesId);

        for (dataIndex, legendItemModel) in getData(legendModel).iter().enumerate() {
            let name = legendItemModel.get("name");

            // Use empty string or \n as a newline string
            if !self.newlineDisabled() && (name.is("") || name.is("\n")) {
                let g = Group::new();
                g.setInner(Rc::new(Newline));
                contentGroup.add(&g);
                continue;
            }

            let key = Str::from(name.to_js_string());
            // Representitive series.
            let seriesModel = ecModel.getSeriesByName(&key).into_iter().next();

            if legendDrawnMap.contains(&key) {
                // Have been drawn
                continue;
            }

            let addItem = |seriesModel: &Rc<SeriesModel>,
                           lineVisualStyle: &Object,
                           style: &Object,
                           legendIcon: &Value,
                           target: [Value; 2]| {
                let itemGroup = self._createItem(
                    seriesModel, &name, dataIndex, legendItemModel, legendModel, itemAlign, lineVisualStyle, style, legendIcon,
                    &selectMode, api,
                );

                let [seriesName, dataName] = target;
                let on = |event: &'static str, seriesName: Value, dispatch: fn(&ActionTarget)| {
                    let target = ActionTarget {
                        seriesName,
                        dataName: dataName.clone(),
                        api: api.clone(),
                        excludeSeriesId: excludeSeriesId.clone(),
                    };
                    itemGroup.events.on(event, move |_| dispatch(&target));
                };
                on("click", seriesName.clone(), dispatchSelectAction);
                on("mouseover", seriesName.clone(), dispatchHighlightAction);
                on("mouseout", seriesName, dispatchDownplayAction);

                if ecModel.ssr.get() {
                    itemGroup.eachChild(|child, _| {
                        let ecData = getECData(child);
                        let mut ecData = ecData.borrow_mut();
                        ecData.seriesIndex = Some(seriesModel.seriesIndex());
                        ecData.dataIndex = Some(dataIndex);
                        ecData.ssrType = Some("legend");
                    });
                }
                if triggerEvent {
                    itemGroup.eachChild(|child, _| packEventData(child, legendModel, seriesModel, dataIndex, &name));
                }
            };

            // Legend to control series.
            if let Some(seriesModel) = seriesModel {
                let data = seriesModel.getData();
                let lineVisualStyle = data.getVisual("legendLineStyle").as_object().cloned().unwrap_or_default();
                let legendIcon = data.getVisual("legendIcon");

                // `data.getVisual('style')` may be the color from the register
                // in series. For example, for line series,
                let style = data.getVisual("style").as_object().cloned().unwrap_or_default();

                let seriesName = if name.is_nullish() { name.clone() } else { seriesModel.name().into() };
                addItem(&seriesModel, &lineVisualStyle, &style, &legendIcon, [seriesName, Value::Null]);

                legendDrawnMap.insert(key.clone());
            } else {
                // Legend to control data. In pie and funnel.
                ecModel.eachRawSeries(|seriesModel, _| {
                    // In case multiple series has same data name
                    if legendDrawnMap.contains(&key) {
                        return;
                    }

                    let provider = seriesModel.series.legendVisualProvider.borrow().clone();
                    if let Some(provider) = provider {
                        // (Upstream compares the names of the data with `===`, so a number is none of them.)
                        if name.as_str().is_none() || !provider.containName(&key) {
                            return;
                        }

                        let idx = provider.indexOfName(&key);

                        let mut style = provider.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default();
                        let legendIcon = provider.getItemVisual(idx, "legendIcon");

                        // Color may be set to transparent in visualMap when data is out of range.
                        // Do not show nothing.
                        if let Some(mut colorArr) = style.at("fill").as_str().and_then(parse).filter(|c| c[3] == 0.0) {
                            colorArr[3] = 0.2;
                            // TODO color is set to 0, 0, 0, 0. Should show correct RGBA
                            style.set("fill", stringify(&colorArr, "rgba"));
                        }

                        // FIXME: consider different series has items with the same name.
                        // Should not specify the series name, consider legend controls
                        // more than one pie series.
                        addItem(seriesModel, &Object::new(), &style, &legendIcon, [Value::Null, name.clone()]);
                        legendDrawnMap.insert(key.clone());
                    }
                });
            }

            if cfg!(debug_assertions) && !legendDrawnMap.contains(&key) {
                zrender::core::platform::log(&format!(
                    "{key} series not exists. Legend data should be same with series name or data name."
                ));
            }
        }

        if selector.truthy() {
            self._createSelector(selector, legendModel, api);
        }

        if let Some(scrollable) = &self._scrollable {
            scrollable.renderController(legendModel, api);
        }
    }

    fn _createSelector(&self, selector: &Value, legendModel: &Rc<ComponentModel>, api: &Api) {
        for selectorItem in selector.as_array().into_iter().flatten() {
            let type_ = if selectorItem.get("type").is("all") { "legendAllSelect" } else { "legendInverseSelect" };

            let labelText = ZRText::new(obj! { x: 0.0, y: 0.0, align: "center", verticalAlign: "middle" });
            let (api, legendId) = (api.clone(), legendModel.id.clone());
            labelText.events.on("click", move |_| {
                api.dispatchAction(obj! { type: type_, legendId: legendId.clone() }.into());
            });

            self._selectorGroup.add(&labelText);

            let labelModel = legendModel.getModel("selectorLabel");
            let emphasisLabelModel = legendModel.getModel(["emphasis", "selectorLabel"]);

            setLabelStyle(
                &labelText,
                &LabelStatesModels { normal: labelModel, emphasis: Some(emphasisLabelModel), blur: None, select: None },
                &SetLabelStyleOpt { defaultText: DefaultText::Text(selectorItem.get("title").clone()), ..Default::default() },
                None,
            );
            enableHoverEmphasis(&labelText, &Value::Undefined, &Value::Undefined);
        }
    }

    fn _createItem(
        &self, seriesModel: &Rc<SeriesModel>, name: &Value, dataIndex: usize, legendItemModel: &Model,
        legendModel: &Rc<ComponentModel>, itemAlign: &Value, lineVisualStyle: &Object, itemVisualStyle: &Object,
        legendIcon: &Value, selectMode: &Value, api: &Api,
    ) -> El {
        let drawType = seriesModel.hooks.seriesProps().visualDrawType.as_str();
        let itemWidth = legendModel.get("itemWidth").to_number();
        let itemHeight = legendModel.get("itemHeight").to_number();
        let isSelected = isSelected(legendModel, name);

        let iconRotate = legendItemModel.get("symbolRotate");
        let symbolKeepAspect = legendItemModel.get("symbolKeepAspect").truthy();

        let legendIconType = legendItemModel.get("icon");
        let legendIcon: Str = legendIconType.clone().or_falsy(legendIcon.clone()).or_falsy("roundRect").to_js_string().into();

        let (itemStyle, lineStyle) =
            getLegendStyle(&legendIcon, legendItemModel, lineVisualStyle, itemVisualStyle, drawType, isSelected, api);

        let itemGroup = Group::new();

        let textStyleModel = legendItemModel.getModel("textStyle");

        let mut params = LegendIconParams {
            itemWidth,
            itemHeight,
            icon: legendIcon,
            iconRotate: iconRotate.clone(),
            itemStyle,
            lineStyle,
            symbolKeepAspect,
        };
        // Series has specific way to define legend icon
        let specific = (!legendIconType.truthy() || legendIconType.is("inherit"))
            .then(|| seriesModel.hooks.getLegendIcon(seriesModel, &params))
            .flatten();
        let icon = specific.unwrap_or_else(|| {
            // Use default legend icon policy for most series
            let data = seriesModel.getData();
            params.iconRotate = if legendIconType.is("inherit") && data.getVisual("symbol").truthy() {
                if iconRotate.is("inherit") { data.getVisual("symbolRotate") } else { iconRotate }
            } else {
                // No rotation for no icon
                0.0.into()
            };
            getDefaultLegendIcon(&params)
        });
        itemGroup.add(&icon);

        let textX = if itemAlign.is("left") { itemWidth + 5.0 } else { -5.0 };

        let formatter = legendModel.get("formatter");
        let content = match &formatter {
            Value::Str(formatter) if !formatter.is_empty() => {
                let name = if name.is_nullish() { "".into() } else { name.to_js_string() };
                Str::from(formatter.replacen("{name}", &name, 1)).into()
            }
            Value::Func(formatter) => (formatter.0)(std::slice::from_ref(name)),
            _ => name.clone(),
        };

        let textColor =
            if isSelected { textStyleModel.getTextColor(false) } else { legendItemModel.get("inactiveColor") };

        let specified = obj! {
            text: content,
            x: textX,
            y: itemHeight / 2.0,
            fill: textColor.clone(),
            align: itemAlign.clone(),
            verticalAlign: "middle",
        };
        let common = TextCommonParams { inheritColor: textColor, ..Default::default() };
        itemGroup.add(&ZRText::new(createTextStyle(&textStyleModel, Some(&specified), &common, false, false)));

        // Add a invisible rect to increase the area of mouse hover
        let BoundingRect { x, y, width, height } = itemGroup.getBoundingRect();
        let hitRect = Path::new(RectShape { x, y, width, height, ..Default::default() });
        // Cannot use 'invisible' because SVG SSR will miss the node
        hitRect.setStyleValue("fill", "transparent");

        let tooltipModel = legendItemModel.getModel("tooltip");
        if tooltipModel.get("show").truthy() {
            setTooltipConfig(&hitRect, legendModel, &name.to_js_string().into(), &tooltipModel.option(), None);
        }
        itemGroup.add(&hitRect);

        itemGroup.eachChild(|child, _| child.silent.set(true));

        hitRect.silent.set(!selectMode.truthy());

        self._contentGroup.add(&itemGroup);

        enableHoverEmphasis(&itemGroup, &Value::Undefined, &Value::Undefined);

        itemGroup.setInner(Rc::new(LegendDataIndex(dataIndex)));

        itemGroup
    }

    fn layoutInner(
        &self, this: &View, legendModel: &ComponentModel, maxSize: &BoundingRect, selector: &Value, selectorPosition: &Value,
    ) -> BoundingRect {
        let contentGroup = &self._contentGroup;
        let selectorGroup = &self._selectorGroup;

        // Place items in contentGroup.
        let itemGap = legendModel.get("itemGap").to_number();
        boxLayout(getOrient(legendModel), contentGroup, itemGap, maxSize.width, maxSize.height);

        let contentRect = contentGroup.getBoundingRect();
        let mut contentPos = [-contentRect.x, -contentRect.y];

        selectorGroup.markRedraw();
        contentGroup.markRedraw();

        if selector.truthy() {
            // Place buttons in selectorGroup
            // Buttons in selectorGroup always layout horizontally
            let selectorItemGap = legendModel.getIgnoreParent("selectorItemGap").to_number();
            boxLayout(LayoutOrient::Horizontal, selectorGroup, selectorItemGap, f64::INFINITY, f64::INFINITY);

            let selectorRect = selectorGroup.getBoundingRect();
            let mut selectorPos = [-selectorRect.x, -selectorRect.y];
            let selectorButtonGap = legendModel.getIgnoreParent("selectorButtonGap").to_number();

            // The dimension along the orient and the other one
            let along = getOrient(legendModel).index();
            let across = 1 - along;
            let contentSize = [contentRect.width, contentRect.height];
            let selectorSize = [selectorRect.width, selectorRect.height];

            if selectorPosition.is("end") {
                selectorPos[along] += contentSize[along] + selectorButtonGap;
            } else {
                contentPos[along] += selectorSize[along] + selectorButtonGap;
            }

            // Always align selector to content as 'middle'
            selectorPos[across] += contentSize[across] / 2.0 - selectorSize[across] / 2.0;
            selectorGroup.setPosition(selectorPos[0], selectorPos[1]);
            contentGroup.setPosition(contentPos[0], contentPos[1]);

            let mut mainPos = [0.0; 2];
            let mut mainSize = [0.0; 2];
            mainSize[along] = contentSize[along] + selectorButtonGap + selectorSize[along];
            mainSize[across] = contentSize[across].max(selectorSize[across]);
            mainPos[across] = ([selectorRect.x, selectorRect.y][across] + selectorPos[across]).min(0.0);
            BoundingRect { x: mainPos[0], y: mainPos[1], width: mainSize[0], height: mainSize[1] }
        } else {
            contentGroup.setPosition(contentPos[0], contentPos[1]);
            this.group.getBoundingRect()
        }
    }
}

fn packEventData(el: &El, legendModel: &ComponentModel, seriesModel: &SeriesModel, dataIndex: usize, name: &Value) {
    let eventData = obj! {
        componentType: "legend",
        componentIndex: legendModel.componentIndex,
        dataIndex: dataIndex,
        value: name.clone(),
        seriesIndex: seriesModel.seriesIndex(),
    };
    getECData(el).borrow_mut().eventData = Some(eventData);
}

/// @return `itemStyle` and `lineStyle`
fn getLegendStyle(
    iconType: &str, legendItemModel: &Model, lineVisualStyle: &Object, itemVisualStyle: &Object, drawType: &str,
    isSelected: bool, api: &Api,
) -> (Object, Object) {
    let hasLineWidth = |visualStyle: &Object| visualStyle.at("lineWidth").to_number() > 0.0;

    // Use series style if is inherit;
    // elsewise, use legend style
    let handleCommonProps = |style: &mut Object, visualStyle: &Object| {
        // If lineStyle.width is 'auto', it is set to be 2 if series has border
        if style.at("lineWidth").is("auto") {
            style.set("lineWidth", if hasLineWidth(visualStyle) { 2.0 } else { 0.0 });
        }

        let inherited: Vec<Str> = style.iter().filter(|(_, v)| v.is("inherit")).map(|(k, _)| k.clone()).collect();
        for propName in inherited {
            let value = visualStyle.at(&propName).clone();
            style.set(propName, value);
        }
    };

    // itemStyle
    let itemStyleModel = legendItemModel.getModel("itemStyle");
    let mut itemStyle = itemStyleModel.getItemStyle(&[], None);
    let iconBrushType = if iconType.starts_with("empty") { "fill" } else { "stroke" };
    let decalStyle = itemStyleModel.getShallow("decal");
    let decal = if !decalStyle.truthy() || decalStyle.is("inherit") {
        itemVisualStyle.at("decal").clone()
    } else {
        createOrUpdatePatternFromDecal(&decalStyle, api)
    };
    itemStyle.set("decal", decal);

    if itemStyle.at("fill").is("inherit") {
        // Series with visualDrawType as 'stroke' should have
        // series stroke as legend fill
        itemStyle.set("fill", itemVisualStyle.at(drawType).clone());
    }
    if itemStyle.at("stroke").is("inherit") {
        // icon type with "emptyXXX" should use fill color
        // in visual style
        itemStyle.set("stroke", itemVisualStyle.at(iconBrushType).clone());
    }
    if itemStyle.at("opacity").is("inherit") {
        // Use lineStyle.opacity if drawType is stroke
        let visualStyle = if drawType == "fill" { itemVisualStyle } else { lineVisualStyle };
        itemStyle.set("opacity", visualStyle.at("opacity").clone());
    }
    handleCommonProps(&mut itemStyle, itemVisualStyle);

    // lineStyle
    let legendLineModel = legendItemModel.getModel("lineStyle");
    let mut lineStyle = legendLineModel.getLineStyle(&[]);
    handleCommonProps(&mut lineStyle, lineVisualStyle);

    // Fix auto color to real color
    let fixAutoColor = |style: &mut Object, key: &'static str| {
        if style.at(key).is("auto") {
            style.set(key, itemVisualStyle.at("fill").clone());
        }
    };
    fixAutoColor(&mut itemStyle, "fill");
    fixAutoColor(&mut itemStyle, "stroke");
    fixAutoColor(&mut lineStyle, "stroke");

    if !isSelected {
        let borderWidth = legendItemModel.get("inactiveBorderWidth");
        // Since stroke is set to be inactiveBorderColor, it may occur that
        // there is no border in series but border in legend, so we need to
        // use border only when series has border if is set to be auto
        let visualHasBorder = itemStyle.at(iconBrushType).truthy();
        if borderWidth.is("auto") {
            itemStyle.set("lineWidth", if hasLineWidth(itemVisualStyle) && visualHasBorder { 2.0 } else { 0.0 });
        }
        itemStyle.set("fill", legendItemModel.get("inactiveColor"));
        itemStyle.set("stroke", legendItemModel.get("inactiveBorderColor"));
        lineStyle.set("stroke", legendLineModel.get("inactiveColor"));
        lineStyle.set("lineWidth", legendLineModel.get("inactiveWidth"));
    }
    (itemStyle, lineStyle)
}

fn getDefaultLegendIcon(opt: &LegendIconParams) -> El {
    let symboType: &str = if opt.icon.is_empty() { "roundRect" } else { &opt.icon };
    let icon = createSymbol(
        symboType, 0.0, 0.0, opt.itemWidth, opt.itemHeight, opt.itemStyle.at("fill"), opt.symbolKeepAspect,
    );

    icon.setStyle(&opt.itemStyle);

    {
        let mut tf = icon.tfMut();
        tf.rotation = opt.iconRotate.clone().or_falsy(0.0).to_number() * std::f64::consts::PI / 180.0;
        tf.originX = opt.itemWidth / 2.0;
        tf.originY = opt.itemHeight / 2.0;
    }

    if symboType.contains("empty") {
        icon.setStyleValue("stroke", icon.styleValue("fill"));
        icon.setStyleValue("fill", tokens::color::neutral00);
        icon.setStyleValue("lineWidth", 2.0);
    }

    icon
}

fn dispatchSelectAction(target: &ActionTarget) {
    // downplay before unselect
    dispatchDownplayAction(target);
    let name = target.seriesName.clone().or(target.dataName.clone());
    target.api.dispatchAction(obj! { type: "legendToggleSelect", name: name }.into());
    // highlight after select
    // TODO highlight immediately may cause animation loss.
    dispatchHighlightAction(target);
}

fn dispatchHighDown(target: &ActionTarget, type_: &'static str) {
    if !target.api.usingTHL() {
        let payload = obj! {
            type: type_,
            seriesName: target.seriesName.clone(),
            name: target.dataName.clone(),
            excludeSeriesId: Value::Array(target.excludeSeriesId.clone()),
        };
        target.api.dispatchAction(payload.into());
    }
}

fn dispatchHighlightAction(target: &ActionTarget) {
    dispatchHighDown(target, "highlight");
}

fn dispatchDownplayAction(target: &ActionTarget) {
    dispatchHighDown(target, "downplay");
}
