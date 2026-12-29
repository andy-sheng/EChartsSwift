// Ported from echarts/src/component/axis/ParallelAxisView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::jsMath::min;
use zrender::core::BoundingRect;
use zrender::graphic::Group;
use zrender::El;

use super::{AxisBuilder, AxisBuilderAxisPartMap, AxisBuilderBuildExtraParams, AxisBuilderCfg};
use crate::component::helper::{
    brushHelper, BrushAreaRange, BrushController, BrushControllerEvent, BrushCoverConfig, BrushMountOpt, BrushPanelConfig,
};
use crate::coord::parallel::{getActiveIntervals, getAreaSelectStyle, parallelOf, COMPONENT_TYPE_PARALLEL};
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::graphic::groupTransition;
use crate::util::model::makeQueryConditionKindA;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct ParallelAxisView {
    _brushController: RefCell<Option<Rc<BrushController>>>,
    _axisGroup: RefCell<Option<El>>,
}

impl ViewHooks for ParallelAxisView {
    fn init(&self, this: &Rc<View>, _ecModel: &Rc<GlobalModel>, api: &Api) {
        let brushController = BrushController::new(&api.getZr());
        let (view, api): (Weak<View>, _) = (Rc::downgrade(this), Rc::downgrade(api));
        brushController.events.on("brush", move |eventParam: &BrushControllerEvent| {
            let (Some(axisModel), Some(api)) = (view.upgrade().and_then(|view| view.model()), api.upgrade()) else { return };
            _onBrush(&axisModel, &api, eventParam);
        });
        self._brushController.replace(Some(brushController));
    }

    fn render(
        &self, this: &Rc<View>, axisModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        if fromAxisAreaSelect(axisModel, ecModel, payload) {
            return;
        }

        this.group.removeAll();

        let axisGroup = Group::new();
        let oldAxisGroup = self._axisGroup.replace(Some(axisGroup.clone()));
        this.group.add(&axisGroup);

        if !axisModel.get("show").truthy() {
            return;
        }

        // (Upstream throws an error if there is no such component.)
        let Some(coordSysModel) = getCoordSysModel(axisModel, ecModel) else { return };
        let Some(coordSys) = parallelOf(&coordSysModel) else { return };
        let Some(axis) = axisModel.axis() else { return };

        let areaSelectStyle = getAreaSelectStyle(axisModel);
        let areaWidth = areaSelectStyle.at("width").as_f64();

        let axisLayout = coordSys.getAxisLayout(&axis.dim);

        let builderOpt = AxisBuilderCfg {
            strokeContainThreshold: areaWidth,
            position: axisLayout.position,
            rotation: axisLayout.rotation,
            axisNameAvailableWidth: Some(axisLayout.axisNameAvailableWidth),
            axisLabelShow: Some(axisLayout.axisLabelShow),
            nameTruncateMaxWidth: axisLayout.nameTruncateMaxWidth,
            tickDirection: Some(axisLayout.tickDirection),
            labelDirection: Some(axisLayout.labelDirection),
            ..Default::default()
        };

        let axisBuilder = AxisBuilder::new(axisModel, api, builderOpt, None);

        axisBuilder.build(AxisBuilderAxisPartMap::ALL, AxisBuilderBuildExtraParams::default());

        axisGroup.add(&axisBuilder.group);

        let mount = BrushMountOpt {
            enableGlobalPan: true,
            rotation: axisLayout.rotation,
            x: axisLayout.position[0],
            y: axisLayout.position[1],
            ..Default::default()
        };
        self._refreshBrushController(&mount, &areaSelectStyle, axisModel, &coordSysModel, api);

        groupTransition(oldAxisGroup.as_ref(), Some(&axisGroup), &**axisModel);
    }

    // /**
    //  * @override
    //  */
    // updateVisual(axisModel, ecModel, api, payload) {
    //     this._brushController && this._brushController
    //         .updateCovers(getCoverInfoList(axisModel));
    // }

    fn dispose(&self, _this: &Rc<View>, _ecModel: &Rc<GlobalModel>, _api: &Api) {
        if let Some(brushController) = &*self._brushController.borrow() {
            brushController.dispose();
        }
    }
}

impl ParallelAxisView {
    fn _refreshBrushController(
        &self, mount: &BrushMountOpt, areaSelectStyle: &Object, axisModel: &Rc<ComponentModel>,
        coordSysModel: &Rc<ComponentModel>, api: &Api,
    ) {
        let (Some(brushController), Some(axis)) = (&*self._brushController.borrow(), axisModel.axis()) else { return };
        let areaWidth = areaSelectStyle.at("width").to_number();

        // After filtering, axis may change, select area needs to be update.
        let extent = axis.getExtent();
        let extentLen = extent[1] - extent[0];
        let extra = min(30.0, extentLen.abs() * 0.1); // Arbitrary value.

        // width/height might be negative, which will be
        // normalized in BoundingRect.
        let mut rect = BoundingRect::new(extent[0], -areaWidth / 2.0, extentLen, areaWidth);
        rect.x -= extra;
        rect.width += 2.0 * extra;

        brushController
            .mount(mount)
            .setPanels(vec![BrushPanelConfig {
                panelId: "pl".into(),
                clipPath: Rc::new(brushHelper::makeRectPanelClipPath(&rect)),
                isTargetByCursor: Rc::new(brushHelper::makeRectIsTargetByCursor(&rect, api, coordSysModel)),
                defaultBrushType: None,
                getLinearBrushOtherExtent: Some(Rc::new(brushHelper::makeLinearBrushOtherExtent(&rect, Some(0)))),
            }])
            .enableBrush(Some(&obj! { brushType: "lineX", brushStyle: areaSelectStyle.clone(), removeOnClick: true }))
            .updateCovers(&getCoverInfoList(axisModel));
    }
}

fn _onBrush(axisModel: &Rc<ComponentModel>, api: &Api, eventParam: &BrushControllerEvent) {
    // Do not cache these object, because the mey be changed.
    let Some(axis) = axisModel.axis() else { return };
    let toInterval = |coverInfo: &Object| {
        let range = BrushAreaRange::parse(coverInfo.at("range")).minMax();
        Value::from(BrushAreaRange::MinMax(range.map(|coord| axis.coordToData(coord, true))))
    };
    let intervals: Vec<Value> = eventParam.areas.iter().map(toInterval).collect();

    // If realtime is true, action is not dispatched on drag end, because
    // the drag end emits the same params with the last drag move event,
    // and may have some delay when using touch pad.
    let realtime = axisModel.option().get("realtime").truthy();
    if realtime != eventParam.isEnd || eventParam.removeOnClick {
        api.dispatchAction(
            obj! { type: "axisAreaSelect", parallelAxisId: axisModel.id.clone(), intervals: intervals }.into(),
        );
    }
}

fn fromAxisAreaSelect(axisModel: &Rc<ComponentModel>, ecModel: &GlobalModel, payload: &Value) -> bool {
    payload.get("type").is("axisAreaSelect")
        && ecModel
            .queryComponents(&makeQueryConditionKindA(payload, "parallelAxis", ""))
            .first()
            .is_some_and(|found| Rc::ptr_eq(found, axisModel))
}

fn getCoverInfoList(axisModel: &ComponentModel) -> Vec<BrushCoverConfig> {
    let Some(axis) = axisModel.axis() else { return Vec::new() };
    let toCover = |[from, to]: [Value; 2]| {
        let range = BrushAreaRange::MinMax([axis.dataToCoord(from, true), axis.dataToCoord(to, true)]);
        obj! { brushType: "lineX", panelId: "pl", range: range }
    };
    getActiveIntervals(axisModel).into_iter().map(toCover).collect()
}

fn getCoordSysModel(axisModel: &ComponentModel, ecModel: &GlobalModel) -> Option<Rc<ComponentModel>> {
    let parallelIndex = axisModel.get("parallelIndex").as_f64().map(|index| index as usize);
    ecModel.getComponent(COMPONENT_TYPE_PARALLEL, parallelIndex)
}
