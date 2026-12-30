// Ported from echarts/src/component/geo/GeoView.ts — keep in sync with upstream

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use jsvalue::{obj, Value};
use zrender::element::ElementEvent;
use zrender::El;

use crate::component::helper::MapDraw;
use crate::coord::geo::geo_model;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel};
use crate::util::event::findEventDispatcher;
use crate::util::innerStore::getECData;
use crate::view::{View, ViewHooks};

#[derive(Default)]
pub struct GeoView {
    _mapDraw: RefCell<Option<Rc<MapDraw>>>,
    /// The group of `_mapDraw` has the listener `_handleRegionClick`.
    _hasClickHandler: Cell<bool>,

    _model: Rc<RefCell<Weak<ComponentModel>>>,
}

impl ViewHooks for GeoView {
    fn focusBlurEnabled(&self) -> bool {
        true
    }

    fn render(
        &self, this: &Rc<View>, geoModel: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, payload: &Value,
    ) {
        self._model.replace(Rc::downgrade(geoModel));

        if !geoModel.get("show").truthy() {
            if let Some(mapDraw) = self._mapDraw.take() {
                mapDraw.remove();
            }
            return;
        }

        let known = self._mapDraw.borrow().clone();
        let mapDraw = known.unwrap_or_else(|| {
            let mapDraw = MapDraw::new(api);
            self._mapDraw.replace(Some(mapDraw.clone()));
            self._hasClickHandler.set(false);
            mapDraw
        });
        mapDraw.draw(geoModel, ecModel, api, payload);
        // (`on` does nothing in upstream if the handler has been added before.)
        if !self._hasClickHandler.replace(true) {
            let (model, api) = (self._model.clone(), Rc::downgrade(api));
            mapDraw.group.events.on("click", move |e| {
                if let (Some(geoModel), Some(api)) = (model.borrow().upgrade(), api.upgrade()) {
                    _handleRegionClick(e, &geoModel, &api);
                }
            });
        }
        mapDraw.group.silent.set(geoModel.get("silent").truthy());
        this.group.add(&mapDraw.group);
        self.updateSelectStatus(geoModel, api);
    }

    /// @implements RoamHostView['__updateOnOwnRoam']
    fn __updateOnOwnRoam(&self, _this: &Rc<View>, _payload: &Value, model: &Rc<ComponentModel>, _api: &Api) {
        if let Some(mapDraw) = &*self._mapDraw.borrow() {
            mapDraw.__updateOnOwnRoam(model);
        }
    }

    fn callMethod(
        &self, _this: &Rc<View>, method: &str, model: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api,
        _payload: &Value,
    ) {
        if method == "updateSelectStatus" {
            self.updateSelectStatus(model, api);
        }
    }

    fn findHighDownDispatchers(&self, _this: &Rc<View>, name: &str) -> Option<Vec<El>> {
        let mapDraw = self._mapDraw.borrow().clone();
        let found = mapDraw.zip(self._model.borrow().upgrade());
        Some(found.map_or(Vec::new(), |(mapDraw, geoModel)| mapDraw.findHighDownDispatchers(name, &geoModel)))
    }

    fn dispose(&self, _: &Rc<View>, _: &Rc<GlobalModel>, _: &Api) {
        if let Some(mapDraw) = &*self._mapDraw.borrow() {
            mapDraw.remove();
        }
    }
}

fn _handleRegionClick(e: &ElementEvent, geoModel: &ComponentModel, api: &Api) {
    let hasEventData = |current: &El| getECData(current).borrow().eventData.is_some();
    let dispatcher = findEventDispatcher(e.target.as_ref(), hasEventData, true);

    let eventData = dispatcher.and_then(|dispatcher| getECData(&dispatcher).borrow().eventData.clone());
    if let Some(eventData) = eventData {
        api.dispatchAction(
            obj! {
                type: "geoToggleSelect",
                geoId: geoModel.id.clone(),
                name: eventData.at("name").clone(),
            }
            .into(),
        );
    }
}

impl GeoView {
    fn updateSelectStatus(&self, geoModel: &ComponentModel, api: &Api) {
        let Some(mapDraw) = self._mapDraw.borrow().clone() else { return };
        mapDraw.group.traverse(&mut |node| {
            let eventData = getECData(node).borrow().eventData.clone();
            let Some(eventData) = eventData else { return false };
            if geo_model::isSelected(geoModel, &eventData.at("name").to_js_string()) {
                api.enterSelect(node);
            } else {
                api.leaveSelect(node);
            }
            // No need to traverse children.
            true
        });
    }
}
