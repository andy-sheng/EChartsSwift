// Ported from echarts/src/component/brush/visualEncoding.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use jsvalue::{obj, Object, Value};
use zrender::core::BoundingRect;

use super::selector::BrushCommonSelectorsForSeries;
use super::{setBrushOption, BrushModelProps};
use crate::component::helper::{BrushAreaRange, BrushDimensionMinMax, BrushTargetManager, BrushType};
use crate::coord::parallel::{parallelOf, ParallelActiveState};
use crate::core::{Api, ExtensionAPI, StageHandler};
use crate::data::SeriesData;
use crate::model::{BrushSelector, GlobalModel};
use crate::util::model::initExtentForUnion;
use crate::util::throttle::{self, ThrottleType, ThrottledFunction};
use crate::visual::visualSolution;

const STATE_LIST: [&str; 2] = ["inBrush", "outOfBrush"];

/// The members that this module adds to a ZRender instance
#[derive(Default)]
struct BrushGlobalDispatcher {
    /// upstream: `zr[DISPATCH_FLAG]`
    __ecInBrushSelectEvent: Cell<bool>,
    /// upstream: `zr[DISPATCH_METHOD]`. `None` is `doDispatch` itself.
    __ecBrushSelect: RefCell<Option<Rc<ThrottledFunction>>>,
    /// The arguments of the last call
    arguments: RefCell<Option<(Weak<dyn ExtensionAPI>, Vec<Value>)>>,
}

pub fn layoutCovers(ecModel: &Rc<GlobalModel>) {
    ecModel.eachComponent("brush", |brushModel, _| {
        let props = brushModel.inner::<BrushModelProps>();
        let brushTargetManager = Rc::new(BrushTargetManager::new(&brushModel.option(), ecModel, None));
        props.brushTargetManager.replace(Some(brushTargetManager.clone()));
        brushTargetManager.setInputRanges(&mut props.areas.borrow_mut(), ecModel);
    });
}

pub fn brushVisualStageHandler() -> StageHandler {
    StageHandler::overall(brushVisual)
}

/// An area of the brush with the selectors for the series
struct BrushSelectableArea {
    area: Object,
    selectors: BrushCommonSelectorsForSeries,
}

/// Register the visual encoding if this modules required.
fn brushVisual(ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value) {
    let mut brushSelected: Vec<Value> = Vec::new();
    let mut throttleType = Value::Undefined;
    let mut throttleDelay = Value::Undefined;

    if payload.get("type").is("takeGlobalCursor") {
        ecModel.eachComponent("brush", |brushModel, _| {
            let disabled = obj! { brushType: false }.into();
            setBrushOption(brushModel, if payload.get("key").is("brush") { payload.get("brushOption") } else { &disabled });
        });
    }

    layoutCovers(ecModel);

    ecModel.eachComponent("brush", |brushModel, brushIndex| {
        let props = brushModel.inner::<BrushModelProps>();
        let Some(brushTargetManager) = props.brushTargetManager.borrow().clone() else { return };

        let mut thisBrushSelected: Vec<Value> = Vec::new();

        let brushOption = brushModel.option().clone();
        let brushLink = brushOption.get("brushLink");
        let mut linkedSeriesMap: HashSet<usize> = HashSet::new();
        let mut selectedDataIndexForLink: HashSet<usize> = HashSet::new();
        let mut rangeInfoBySeries: Vec<(usize, Vec<Rc<BrushSelectableArea>>)> = Vec::new();
        let mut hasBrushExists = false;

        if brushIndex == 0 {
            // Only the first throttle setting works.
            throttleType = brushOption.get("throttleType").clone();
            throttleDelay = brushOption.get("throttleDelay").clone();
        }

        // Add boundingRect and selectors to range.
        let areas: Vec<Rc<BrushSelectableArea>> = props
            .areas
            .borrow()
            .iter()
            .filter_map(|area| {
                let brushType = BrushType::parse(area.at("brushType"))?;
                let range = BrushAreaRange::parse(area.at("range"));
                let boundingRect = match brushType {
                    BrushType::Rect => Some(getBoundingRectFromMinMax(range.rect())),
                    BrushType::Polygon => polygonBoundingRect(range.list()),
                    _ => None,
                };
                let selectors = BrushCommonSelectorsForSeries { brushType, range, boundingRect };
                Some(Rc::new(BrushSelectableArea { area: area.clone(), selectors }))
            })
            .collect();

        let visualMappings = visualSolution::createVisualMappings(&brushOption, &STATE_LIST, |mappingOption, _| {
            mappingOption.mappingMethod = "fixed".into();
        });

        for seriesIndex in brushLink.as_array().unwrap_or(&[]) {
            if let Some(seriesIndex) = seriesIndex.as_f64() {
                linkedSeriesMap.insert(seriesIndex as usize);
            }
        }

        let linkOthers = |seriesIndex: usize| brushLink.is("all") || linkedSeriesMap.contains(&seriesIndex);

        // If no supported brush or no brush on the series,
        // all visuals should be in original state.
        let brushed = |rangeInfoList: &[Rc<BrushSelectableArea>]| !rangeInfoList.is_empty();

        // Logic for each series: (If the logic has to be modified one day, do it carefully!)
        //
        // ( brushed ┬ && ┬hasBrushExist ┬ && linkOthers  ) => StepA: ┬record, ┬ StepB: ┬visualByRecord.
        //   !brushed┘    ├hasBrushExist ┤                            └nothing,┘        ├visualByRecord.
        //                └!hasBrushExist┘                                              └nothing.
        // ( !brushed  && ┬hasBrushExist ┬ && linkOthers  ) => StepA:  nothing,  StepB: ┬visualByRecord.
        //                └!hasBrushExist┘                                              └nothing.
        // ( brushed ┬ &&                     !linkOthers ) => StepA:  nothing,  StepB: ┬visualByCheck.
        //   !brushed┘                                                                  └nothing.
        // ( !brushed  &&                     !linkOthers ) => StepA:  nothing,  StepB:  nothing.

        // Step A
        ecModel.eachSeries(|seriesModel, seriesIndex| {
            let mut rangeInfoList: Vec<Rc<BrushSelectableArea>> = Vec::new();

            if seriesModel.subType == "parallel" {
                // upstream: `stepAParallel`
                if let Some(coordSys) = parallelOf(seriesModel) {
                    hasBrushExists = hasBrushExists || coordSys.hasAxisBrushed();

                    if linkOthers(seriesIndex) {
                        let record = |activeState, dataIndex| {
                            if activeState == ParallelActiveState::Active {
                                selectedDataIndexForLink.insert(dataIndex);
                            }
                        };
                        coordSys.eachActiveState(&seriesModel.getData(), record, None, None);
                    }
                }
            } else if let Some(brushSelector) =
                seriesModel.hooks.brushSelector().filter(|_| !brushModelNotControll(&brushOption, seriesIndex))
            {
                // upstream: `stepAOthers`
                for area in &areas {
                    if brushTargetManager.controlSeries(&area.area, seriesModel, ecModel) {
                        rangeInfoList.push(area.clone());
                    }
                    hasBrushExists = hasBrushExists || brushed(&rangeInfoList);
                }

                if linkOthers(seriesIndex) && brushed(&rangeInfoList) {
                    let data = seriesModel.getData();
                    for dataIndex in 0..data.count() {
                        if checkInRange(brushSelector, &rangeInfoList, &data, dataIndex) {
                            selectedDataIndexForLink.insert(dataIndex);
                        }
                    }
                }
            }
            rangeInfoBySeries.push((seriesIndex, rangeInfoList));
        });

        // Step B
        ecModel.eachSeries(|seriesModel, seriesIndex| {
            let rangeInfoList = rangeInfoBySeries.iter().find(|(known, _)| *known == seriesIndex);
            let rangeInfoList = rangeInfoList.map_or(&[][..], |(_, rangeInfoList)| rangeInfoList);

            let data = seriesModel.getData();
            let isLinked = linkOthers(seriesIndex);
            let brushSelector = seriesModel.hooks.brushSelector();
            let selectedDataIndex: RefCell<Vec<Value>> = RefCell::default();
            let getValueState = |dataIndex: &Value| {
                let dataIndex = dataIndex.to_number() as usize;
                let isIn = if isLinked {
                    selectedDataIndexForLink.contains(&dataIndex)
                } else {
                    brushSelector.is_some_and(|brushSelector| checkInRange(brushSelector, rangeInfoList, &data, dataIndex))
                };
                if isIn {
                    selectedDataIndex.borrow_mut().push(data.getRawIndex(dataIndex).into());
                }
                (if isIn { "inBrush" } else { "outOfBrush" }).into()
            };

            // If no supported brush or no brush, all visuals are in original state.
            if if isLinked { hasBrushExists } else { brushed(rangeInfoList) } {
                visualSolution::applyVisual(&STATE_LIST, &visualMappings, &data, &getValueState, None);
            }

            // Every series exists in event params, convenient
            // for user to find series by seriesIndex.
            thisBrushSelected.push(
                obj! {
                    seriesId: seriesModel.id.clone(),
                    seriesIndex: seriesIndex,
                    seriesName: seriesModel.name().clone(),
                    dataIndex: selectedDataIndex.take()
                }
                .into(),
            );
        });

        // Every brush component exists in event params, convenient
        // for user to find by index.
        let selectedAreas: Vec<Value> = props.areas.borrow().iter().map(|area| area.clone().into()).collect();
        brushSelected.push(
            obj! {
                brushId: brushModel.id.clone(),
                brushIndex: brushIndex,
                brushName: brushModel.name().clone(),
                areas: selectedAreas,
                selected: thisBrushSelected
            }
            .into(),
        );
    });

    dispatchAction(api, &throttleType, &throttleDelay, brushSelected, payload);
}

fn dispatchAction(api: &Api, throttleType: &Value, throttleDelay: &Value, brushSelected: Vec<Value>, payload: &Value) {
    // This event will not be triggered when `setOption`, otherwise dead lock may
    // triggered when do `setOption` in event listener, which we do not find
    // satisfactory way to solve yet. Some considered resolutions:
    // (a) Diff with previous selected data ant only trigger event when changed.
    // But store previous data and diff precisely (i.e., not only by dataIndex, but
    // also detect value changes in selected data) might bring complexity or fragility.
    // (b) Use special param like `silent` to suppress event triggering.
    // But such kind of volatile param may be weird in `setOption`.
    if !payload.truthy() {
        return;
    }

    // FIXME: [INCONSISTENCY_OF_BRUSH_SELECTED_EVENT_IN_UPDATE_TRANSFORM]
    // If any series declared in ec option does not support `updateTransform`, `updateTransform` will
    // dirty the pipeline (see `echarts.ts`), thereby `reset` of `brush/visualEncoding.ts` being called,
    // and then 'brushselected' event is triggered here.
    // If all series declared in ec option support `updateTransform` and return no 'update', the pipeline
    // will not be dirty, consequently `reset` is not called and 'brushselected' event is not triggered.
    // This inconsistency is unreasonable and error-prone.
    // Theoretically, 'brushselected' should always be triggered, since the "brush covers" may stay at its
    // original place even when roaming (depending on settings). But we should not use `dirtyOnOverallProgress`
    // in this visual task, otherwise all pipelines will be blocked and progressive rendering is broken.
    // Therefore, the mechanism of `updateTranform` and `updateVisual` needs to review and refactor.

    let zr = api.getZr();
    let dispatcher = zr.inner::<BrushGlobalDispatcher>();
    if dispatcher.__ecInBrushSelectEvent.get() {
        return;
    }

    let origin = {
        let dispatcher = Rc::downgrade(&dispatcher);
        move || {
            if let Some(dispatcher) = dispatcher.upgrade() {
                doDispatch(&dispatcher);
            }
        }
    };
    let (rate, throttleType) = match throttleType.as_str() {
        Some("debounce") => (throttleDelay.as_f64(), ThrottleType::Debounce),
        throttleType => (throttleType.and(throttleDelay.as_f64()), ThrottleType::FixRate),
    };
    let existing = dispatcher.__ecBrushSelect.take();
    let fn_ = throttle::createOrUpdate(existing.as_ref(), Rc::new(origin.clone()), rate, throttleType);
    dispatcher.__ecBrushSelect.replace(fn_.clone());

    dispatcher.arguments.replace(Some((Rc::downgrade(api), brushSelected)));
    match fn_ {
        Some(fn_) => fn_.call(),
        None => origin(),
    }
}

fn doDispatch(dispatcher: &BrushGlobalDispatcher) {
    let Some((api, brushSelected)) = dispatcher.arguments.take() else { return };
    let Some(api) = api.upgrade().filter(|api| !api.isDisposed()) else { return };
    dispatcher.__ecInBrushSelectEvent.set(true);
    api.dispatchAction(obj! { type: "brushSelect", batch: brushSelected }.into());
    dispatcher.__ecInBrushSelectEvent.set(false);
}

fn checkInRange(
    brushSelector: BrushSelector, rangeInfoList: &[Rc<BrushSelectableArea>], data: &SeriesData, dataIndex: usize,
) -> bool {
    rangeInfoList.iter().any(|area| brushSelector(dataIndex, data, &area.selectors))
}

fn brushModelNotControll(brushOption: &Value, seriesIndex: usize) -> bool {
    let seriesIndices = brushOption.get("seriesIndex");
    let isThis = |index: &Value| index.as_f64() == Some(seriesIndex as f64);
    !seriesIndices.is_nullish()
        && !seriesIndices.is("all")
        && !match seriesIndices.as_array() {
            Some(seriesIndices) => seriesIndices.iter().any(isThis),
            None => isThis(seriesIndices),
        }
}

fn polygonBoundingRect(range: &[BrushDimensionMinMax]) -> Option<BoundingRect> {
    let mut minMax = [initExtentForUnion(), initExtentForUnion()];

    for rg in range {
        for (minMax, rg) in minMax.iter_mut().zip(rg) {
            if *rg < minMax[0] {
                minMax[0] = *rg;
            }
            if *rg > minMax[1] {
                minMax[1] = *rg;
            }
        }
    }

    (!range.is_empty()).then(|| getBoundingRectFromMinMax(minMax))
}

fn getBoundingRectFromMinMax(minMax: [BrushDimensionMinMax; 2]) -> BoundingRect {
    BoundingRect::new(minMax[0][0], minMax[1][0], minMax[0][1] - minMax[0][0], minMax[1][1] - minMax[1][0])
}
