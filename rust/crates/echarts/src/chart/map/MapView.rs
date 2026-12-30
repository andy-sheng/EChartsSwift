// Ported from echarts/src/chart/map/MapView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::shape::CircleShape;
use zrender::graphic::Path;

use super::{getHostGeoModel, getMainMapSeries, mapSeriesNeedsDrawMap, mapSeriesState};
use crate::component::helper::MapDraw;
use crate::core::Api;
use crate::label::labelStyle::{getLabelStatesModels, setLabelStyle, DefaultText, SetLabelStyleOpt};
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::states::{setStatesFlag, Z2_EMPHASIS_LIFT};
use crate::util::types::getECElement;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct MapView {
    _mapDraw: RefCell<Option<Rc<MapDraw>>>,
}

impl ViewHooks for MapView {
    fn render(
        &self, this: &Rc<View>, mapModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        // Not render if it is an toggleSelect action from self
        if payload.get("type").is("mapToggleSelect") && payload.get("from").is(&this.uid) {
            return;
        }

        let group = &this.group;
        group.removeAll();

        if getHostGeoModel(mapModel).is_some() {
            return;
        }

        let isRoam = payload.get("type").is("geoRoam");
        let mapDraw = self._mapDraw.borrow().clone();
        if let Some(mapDraw) = mapDraw.as_ref().filter(|_| isRoam) {
            mapDraw.resetForLabelLayout();
        }

        // Not update map if it is an roam action from self
        if !(isRoam && payload.get("componentType").is("series") && payload.get("seriesId").is(&mapModel.id)) {
            if mapSeriesNeedsDrawMap(mapModel) {
                let mapDraw = mapDraw.unwrap_or_else(|| MapDraw::new(api));
                self._mapDraw.replace(Some(mapDraw.clone()));
                group.add(&mapDraw.group);

                mapDraw.draw(mapModel, ecModel, api, payload);
            } else {
                self._clearMapDraw();
            }
        } else if let Some(mapDraw) = mapDraw {
            group.add(&mapDraw.group);
        }

        if mapModel.get("showLegendSymbol").truthy() && ecModel.getComponent("legend", None).is_some() {
            self._renderSymbols(this, mapModel);
        }
    }

    /// @implements RoamHostView['__updateOnOwnRoam']
    fn __updateOnOwnRoam(&self, _this: &Rc<View>, _payload: &Value, model: &Rc<ComponentModel>, _api: &Api) {
        if let Some(mapDraw) = self._mapDraw.borrow().as_ref().filter(|_| mapSeriesNeedsDrawMap(model)) {
            mapDraw.__updateOnOwnRoam(model);
        }
    }

    fn remove(&self, this: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self._clearMapDraw();
        this.group.removeAll();
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        self._clearMapDraw();
    }
}

impl MapView {
    fn _clearMapDraw(&self) {
        if let Some(mapDraw) = self._mapDraw.take() {
            mapDraw.remove();
        }
    }

    fn _renderSymbols(&self, this: &View, mapModel: &Rc<SeriesModel>) {
        let state = mapSeriesState(mapModel);
        let Some(originalData) = state.originalData.borrow().clone() else { return };
        let group = &this.group;

        originalData.each(&[originalData.mapDimension("value").unwrap_or_default()], |value, originalDataIndex| {
            if value[0].is_nan() {
                return;
            }

            let layout = originalData.getItemLayout(originalDataIndex);

            let point = layout.get("point");
            if !point.truthy() {
                // Not exists in map
                return;
            }

            let offset = layout.get("offset").to_number();

            let circle = Path::new(CircleShape {
                cx: point.at(0).to_number() + offset * 9.0,
                cy: point.at(1).to_number(),
                r: 3.0,
            });
            circle.setStyle(&obj! {
                // Because the special of map draw.
                // Which needs statistic of multiple series and draw on one map.
                // And each series also need a symbol with legend color
                //
                // Layout and visual are put one the different data
                // TODO
                fill: mapModel.getData().getVisual("style").get("fill").clone(),
            });
            circle.silent.set(true);
            // Do not overlap the first series, on which labels are displayed.
            circle.z2.set(8.0 + if offset == 0.0 { Z2_EMPHASIS_LIFT + 1.0 } else { 0.0 });

            // Only the series that has the first value on the same region is in charge of rendering the label.
            // But consider the case:
            // series: [
            //     {id: 'X', type: 'map', map: 'm', {data: [{name: 'A', value: 11}, {name: 'B', {value: 22}]},
            //     {id: 'Y', type: 'map', map: 'm', {data: [{name: 'A', value: 21}, {name: 'C', {value: 33}]}
            // ]
            // The offset `0` of item `A` is at series `X`, but of item `C` is at series `Y`.
            // For backward compatibility, we follow the rule that render label `A` by the
            // settings on series `X` but render label `C` by the settings on series `Y`.
            let mainMapSeries = state.group().and_then(|group| getMainMapSeries(&group).cloned());
            if let Some(mainMapSeries) = mainMapSeries.filter(|_| offset == 0.0) {
                // `mapModel.seriesGroup.f` must not be empty here.
                let fullData = mainMapSeries.getData();
                let name = originalData.getName(originalDataIndex);

                let fullIndex = fullData.indexOfName(&name);

                let itemModel = originalData.getItemModel(originalDataIndex);
                let labelModel = itemModel.getModel("label");

                let regionGroup = fullIndex.and_then(|fullIndex| fullData.getItemGraphicEl(fullIndex));

                // `getFormattedLabel` needs to use `getData` inside. Here
                // `mapModel.getData()` is shallow cloned from `mainSeries.getData()`.
                // FIXME
                // If this is not the `mainSeries`, the item model (like label formatter)
                // set on original data item will never get. But it has been working
                // like that from the beginning, and this scenario is rarely encountered.
                // So it won't be fixed until we have to.

                let weakModel = Rc::downgrade(mapModel);
                setLabelStyle(
                    &circle,
                    &getLabelStatesModels(&itemModel, "label"),
                    &SetLabelStyleOpt {
                        labelFetcher: Some(Rc::new(move |_, state, _| match (weakModel.upgrade(), fullIndex) {
                            (Some(mapModel), Some(fullIndex)) => {
                                mapModel.getFormattedLabel(fullIndex, state, Default::default())
                            }
                            _ => Value::Undefined,
                        })),
                        defaultText: DefaultText::Text(name.into()),
                        ..Default::default()
                    },
                    None,
                );
                getECElement(&circle).disableLabelAnimation.set(true);
                if !labelModel.get("position").truthy() {
                    circle.setTextConfig(&obj! { position: "bottom" });
                }

                if let Some(regionGroup) = regionGroup {
                    let circle = circle.clone();
                    let onHoverStateChange = move |_: &zrender::El, toState: &'static str| setStatesFlag(&circle, toState);
                    getECElement(&regionGroup).onHoverStateChange.replace(Some(Rc::new(onHoverStateChange)));
                }
            }

            group.add(&circle);
        });
    }
}

