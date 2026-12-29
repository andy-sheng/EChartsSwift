// Ported from echarts/src/component/toolbox/feature/DataZoom.ts — keep in sync with upstream

// TODO depends on DataZoom and Brush
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jsvalue::{obj, Object, Str, Value};
use zrender::core::BoundingRect;

use crate::component::dataZoom::{dataZoomModel, history};
use crate::component::helper::sliderMove::{sliderMove, SliderHandleIndex};
use crate::component::helper::{
    BrushAreaRange, BrushController, BrushControllerEvent, BrushMountOpt, BrushTargetBuilderKey, BrushTargetInfo,
    BrushTargetManager, BrushType,
};
use crate::component::toolbox::featureManager::{ToolboxFeature, ToolboxFeatureHooks, ToolboxFeatureModel};
use crate::coord::CoordinateSystem;
use crate::core::Api;
use crate::model::internalComponentCreator::registerInternalOptionCreator;
use crate::model::{ComponentModel, GlobalModel, Model};
use crate::util::model::{makeInternalComponentId, parseFinder};
use crate::util::number::{getAcceptableTickPrecision, round};
use crate::visual::tokens;

/// upstream: `makeInternalComponentId(…)` of it is `DATA_ZOOM_ID_BASE`
const DATA_ZOOM_ID_BASE: &str = "toolbox-dataZoom_";

#[derive(Default)]
pub struct DataZoomFeature {
    _brushController: RefCell<Option<Rc<BrushController>>>,

    _isZoomActive: Cell<bool>,
}

impl ToolboxFeatureHooks for DataZoomFeature {
    fn render(
        &self, this: &Rc<ToolboxFeature>, featureModel: &Rc<ToolboxFeatureModel>, ecModel: &Rc<GlobalModel>, api: &Api,
        payload: &Value,
    ) {
        if self._brushController.borrow().is_none() {
            let brushController = BrushController::new(&api.getZr());
            let (feature, controller) = (Rc::downgrade(this), Rc::downgrade(&brushController));
            brushController.events.on("brush", move |eventParam: &BrushControllerEvent| {
                if let (Some(this), Some(brushController)) = (feature.upgrade(), controller.upgrade()) {
                    _onBrush(&this, &brushController, eventParam);
                }
            });
            brushController.mount(&BrushMountOpt::default());
            self._brushController.replace(Some(brushController));
        }
        self.updateZoomBtnStatus(featureModel, ecModel, payload, api);
        updateBackBtnStatus(featureModel, ecModel);
    }

    fn onclick(&self, this: &Rc<ToolboxFeature>, _ecModel: &Rc<GlobalModel>, _api: &Api, type_: &Str) {
        let (Some(ecModel), Some(api)) = (this.ecModel(), this.api()) else { return };
        // upstream: `handlers`
        match &**type_ {
            "zoom" => {
                let nextActive = !self._isZoomActive.get();

                api.dispatchAction(
                    obj! { type: "takeGlobalCursor", key: "dataZoomSelect", dataZoomSelectActive: nextActive }.into(),
                );
            }
            "back" => _dispatchZoomAction(this, &history::pop(&ecModel)),
            _ => {}
        }
    }

    fn dispose(&self, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(brushController) = &*self._brushController.borrow() {
            brushController.dispose();
        }
    }
}

fn _onBrush(this: &Rc<ToolboxFeature>, brushController: &BrushController, eventParam: &BrushControllerEvent) {
    let mut areas = eventParam.areas.clone();
    if !eventParam.isEnd || areas.is_empty() {
        return;
    }
    let (Some(ecModel), Some(featureModel)) = (this.ecModel(), this.model()) else { return };
    let mut snapshot = history::DataZoomStoreSnapshot::new();

    brushController.updateCovers(&[]); // remove cover

    let finder = makeAxisFinder(&featureModel);
    let brushTargetManager = BrushTargetManager::new(&finder.into(), &ecModel, Some(&[BrushTargetBuilderKey::Grid]));
    brushTargetManager.matchOutputRanges(&mut areas, &ecModel, |area, coordRange, coordSys| {
        if coordSys.type_() != "cartesian2d" {
            return;
        }

        let Some(coordSysRect) = coordSys.master().and_then(|master| master.getRect()) else { return };

        let mut setBatch = |dimName: &str, minMax: [f64; 2]| {
            setBatch(&mut snapshot, &ecModel, dimName, coordSys, &coordSysRect, minMax);
        };
        match (BrushType::parse(area.at("brushType")), coordRange) {
            (Some(BrushType::Rect), coordRange) => {
                let [x, y] = coordRange.rect();
                setBatch("x", x);
                setBatch("y", y);
            }
            (Some(BrushType::LineX), BrushAreaRange::MinMax(minMax)) => setBatch("x", *minMax),
            (Some(BrushType::LineY), BrushAreaRange::MinMax(minMax)) => setBatch("y", *minMax),
            _ => {}
        }
    });

    history::push(&ecModel, snapshot.clone());

    _dispatchZoomAction(this, &snapshot);
}

fn setBatch(
    snapshot: &mut history::DataZoomStoreSnapshot, ecModel: &Rc<GlobalModel>, dimName: &str,
    coordSys: &Rc<dyn CoordinateSystem>, coordSysRect: &BoundingRect, mut minMax: [f64; 2],
) {
    let Some(axis) = coordSys.getAxis(dimName) else { return };
    let axisModel = axis.model();
    let Some(dataZoomModel) = findDataZoom(dimName, &axisModel, ecModel) else { return };

    // Restrict range.
    let Some(axisProxy) = dataZoomModel::findRepresentativeAxisProxy(&dataZoomModel, Some(&axisModel)) else { return };
    let minMaxSpan = axisProxy.getMinMaxSpan();
    let scaleExtent = axis.scale.getExtent();
    if minMaxSpan.minValueSpan.is_some() || minMaxSpan.maxValueSpan.is_some() {
        sliderMove(
            0.0,
            &mut minMax,
            scaleExtent,
            SliderHandleIndex::Handle(0),
            minMaxSpan.minValueSpan,
            minMaxSpan.maxValueSpan,
        );
    }

    // Round for displayable.
    let size = if dimName == "x" { coordSysRect.width } else { coordSysRect.height };
    let precision = getAcceptableTickPrecision(scaleExtent, size, Some(0.5));
    let rounded = |value: f64| if precision.is_finite() { round(value, precision) } else { value };

    snapshot.set(
        dataZoomModel.id.clone(),
        obj! { dataZoomId: dataZoomModel.id.clone(), startValue: rounded(minMax[0]), endValue: rounded(minMax[1]) },
    );
}

fn findDataZoom(dimName: &str, axisModel: &ComponentModel, ecModel: &GlobalModel) -> Option<Rc<ComponentModel>> {
    let mut found = None;
    ecModel.eachComponent("dataZoom", |dzModel, _| {
        if dzModel.subType == "select"
            && dataZoomModel::getAxisModel(dzModel, dimName, axisModel.componentIndex).is_some()
        {
            found = Some(dzModel.clone());
        }
    });
    found
}

fn _dispatchZoomAction(this: &ToolboxFeature, snapshot: &history::DataZoomStoreSnapshot) {
    // Convert from hash map to array.
    let batch: Vec<Value> = snapshot.iter().map(|(_, batchItem)| batchItem.clone()).collect();

    if let Some(api) = this.api().filter(|_| !batch.is_empty()) {
        api.dispatchAction(obj! { type: "dataZoom", from: this.uid.clone(), batch: batch }.into());
    }
}

impl DataZoomFeature {
    pub fn getDefaultOption(ecModel: &GlobalModel) -> Object {
        obj! {
            show: true,
            filterMode: "filter",
            // Icon group
            icon: obj! {
                zoom: "M0,13.5h26.9 M13.5,26.9V0 M32.1,13.5H58V58H13.5 V32.1",
                back: "M22,1.4L9.9,13.5l12.3,12.3 M10.3,13.5H54.9v44.6 H10.3v-26"
            },
            // `zoom`, `back`
            title: ecModel.getLocaleModel().get(["toolbox", "dataZoom", "title"]),
            brushStyle: obj! {
                borderWidth: 0,
                color: tokens::color::backgroundTint
            }
        }
    }

    fn updateZoomBtnStatus(
        &self, featureModel: &ToolboxFeatureModel, ecModel: &Rc<GlobalModel>, payload: &Value, api: &Api,
    ) {
        let mut zoomActive = self._isZoomActive.get();

        if payload.get("type").is("takeGlobalCursor") {
            zoomActive = payload.get("key").is("dataZoomSelect") && payload.get("dataZoomSelectActive").truthy();
        }

        self._isZoomActive.set(zoomActive);

        featureModel.setIconStatus("zoom", if zoomActive { "emphasis" } else { "normal" });

        let finder = makeAxisFinder(featureModel);
        let brushTargetManager = BrushTargetManager::new(&finder.into(), ecModel, Some(&[BrushTargetBuilderKey::Grid]));

        let getDefaultBrushType = |targetInfo: &BrushTargetInfo| match (targetInfo.xAxisDeclared, targetInfo.yAxisDeclared) {
            (true, false) => BrushType::LineX,
            (false, true) => BrushType::LineY,
            _ => BrushType::Rect,
        };
        let panels = brushTargetManager.makePanelOpts(api, Some(&getDefaultBrushType));

        let brushOption = (zoomActive && !panels.is_empty()).then(|| {
            obj! {
                brushType: "auto",
                brushStyle: featureModel.getModel("brushStyle").getItemStyle(&[], None)
            }
        });
        if let Some(brushController) = &*self._brushController.borrow() {
            brushController.setPanels(panels).enableBrush(brushOption.as_ref());
        }
    }
}

fn makeAxisFinder(dzFeatureModel: &Model) -> Object {
    let mut setting = obj! {
        xAxisIndex: dzFeatureModel.getIgnoreParent("xAxisIndex"),
        yAxisIndex: dzFeatureModel.getIgnoreParent("yAxisIndex"),
        xAxisId: dzFeatureModel.getIgnoreParent("xAxisId"),
        yAxisId: dzFeatureModel.getIgnoreParent("yAxisId")
    };

    // If both `xAxisIndex` `xAxisId` not set, it means 'all'.
    // If both `yAxisIndex` `yAxisId` not set, it means 'all'.
    // Some old cases set like this below to close yAxis control but leave xAxis control:
    // `{ feature: { dataZoom: { yAxisIndex: false } }`.
    if setting.at("xAxisIndex").is_nullish() && setting.at("xAxisId").is_nullish() {
        setting.set("xAxisIndex", "all");
    }
    if setting.at("yAxisIndex").is_nullish() && setting.at("yAxisId").is_nullish() {
        setting.set("yAxisIndex", "all");
    }

    setting
}

fn updateBackBtnStatus(featureModel: &ToolboxFeatureModel, ecModel: &GlobalModel) {
    featureModel.setIconStatus("back", if history::count(ecModel) > 1 { "emphasis" } else { "normal" });
}

pub fn installDataZoom() {
    registerInternalOptionCreator("dataZoom", |ecModel| {
        let featureDataZoomPath = ["feature", "dataZoom"];
        let toolboxModel = ecModel.getComponent("toolbox", Some(0))?;
        if toolboxModel.get(featureDataZoomPath).is_nullish() {
            return None;
        }
        let dzFeatureModel = toolboxModel.getModel(featureDataZoomPath);
        let mut dzOptions: Vec<Value> = Vec::new();

        let finder = makeAxisFinder(&dzFeatureModel);
        let finderResult = parseFinder(ecModel, &finder.into(), Default::default());

        for (axisMainType, axisIndexPropName) in [("xAxis", "xAxisIndex"), ("yAxis", "yAxisIndex")] {
            for axisModel in finderResult.models(axisMainType) {
                let axisIndex = axisModel.componentIndex;
                let mut newOpt = obj! {
                    type: "select",
                    // Default to be filter
                    filterMode: dzFeatureModel.getIgnoreParent("filterMode").or_falsy("filter"),
                    // Id for merge mapping.
                    id: makeInternalComponentId(&format!("{DATA_ZOOM_ID_BASE}{axisMainType}{axisIndex}"))
                };
                newOpt.set("$fromToolbox", true);
                newOpt.set(axisIndexPropName, axisIndex);

                dzOptions.push(newOpt.into());
            }
        }

        Some(dzOptions)
    });
}
