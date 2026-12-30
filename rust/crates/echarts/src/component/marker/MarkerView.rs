// Ported from echarts/src/component/marker/MarkerView.ts — keep in sync with upstream

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Str, Value};
use zrender::El;

use super::getMarkerModelFromSeries;
use crate::core::Api;
use crate::model::{ComponentModel, GlobalModel, SeriesModel};
use crate::util::graphic::{retrieveZInfo, traverseUpdateZ};
use crate::util::states::{enterBlur, leaveBlur};
use crate::view::{View, ViewHooks};

pub trait MarkerDraw: Default {
    fn group(&self) -> &El;
}

/// What the three views do differently. upstream: the subclasses of `MarkerView`
pub trait MarkerKind: 'static {
    /// markPoint, markLine or markArea
    const type_: &'static str;

    type Draw: MarkerDraw;

    fn updateSeriesTransform(draw: &Self::Draw, seriesModel: &Rc<SeriesModel>, markerModel: &Rc<ComponentModel>, api: &Api);

    fn renderSeries(draw: &Self::Draw, seriesModel: &Rc<SeriesModel>, markerModel: &Rc<ComponentModel>, api: &Api);
}

struct MarkerGroup<Draw> {
    seriesId: Str,
    draw: Rc<Draw>,
    keep: bool,
}

pub struct MarkerView<Kind: MarkerKind> {
    /// Markline grouped by series
    markerGroupMap: RefCell<Vec<MarkerGroup<Kind::Draw>>>,
}

impl<Kind: MarkerKind> Default for MarkerView<Kind> {
    fn default() -> Self {
        MarkerView { markerGroupMap: RefCell::default() }
    }
}

impl<Kind: MarkerKind> MarkerView<Kind> {
    fn drawOf(&self, seriesModel: &SeriesModel) -> Option<Rc<Kind::Draw>> {
        let markerGroupMap = self.markerGroupMap.borrow();
        markerGroupMap.iter().find(|item| item.seriesId == seriesModel.id).map(|item| item.draw.clone())
    }

    /// The draw of the series, which is created if there is none, and is marked to be kept.
    /// upstream: `markKeep`
    fn keepDrawOf(&self, seriesModel: &SeriesModel) -> Rc<Kind::Draw> {
        let mut markerGroupMap = self.markerGroupMap.borrow_mut();
        let index = markerGroupMap.iter().position(|item| item.seriesId == seriesModel.id).unwrap_or_else(|| {
            markerGroupMap.push(MarkerGroup { seriesId: seriesModel.id.clone(), draw: Rc::default(), keep: true });
            markerGroupMap.len() - 1
        });
        markerGroupMap[index].keep = true;
        markerGroupMap[index].draw.clone()
    }
}

impl<Kind: MarkerKind> ViewHooks for MarkerView<Kind> {
    fn render(&self, this: &Rc<View>, _: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value) {
        self.markerGroupMap.borrow_mut().iter_mut().for_each(|item| item.keep = false);

        ecModel.eachSeries(|seriesModel, _| {
            if let Some(markerModel) = getMarkerModelFromSeries(seriesModel, Kind::type_) {
                let draw = self.keepDrawOf(seriesModel);
                Kind::renderSeries(&draw, seriesModel, &markerModel, api);
                this.group.add(draw.group());
                let silent = markerModel.get("silent").truthy() || seriesModel.get("silent").truthy();
                draw.group().silent.set(silent);
            }
        });

        for item in self.markerGroupMap.borrow().iter().filter(|item| !item.keep) {
            this.group.remove(item.draw.group());
        }

        // upstream: `updateZ`
        ecModel.eachSeries(|seriesModel, _| {
            let markerModel = getMarkerModelFromSeries(seriesModel, Kind::type_);
            if let (Some(markerModel), Some(markerDraw)) = (markerModel, self.drawOf(seriesModel)) {
                let [z, zlevel] = retrieveZInfo(&markerModel);
                traverseUpdateZ(markerDraw.group(), z, zlevel);
            }
        });
    }

    fn updateTransform(
        &self, _: &Rc<View>, _: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>, api: &Api, _: &Value,
    ) -> Option<bool> {
        ecModel.eachSeries(|seriesModel, _| {
            let markerModel = getMarkerModelFromSeries(seriesModel, Kind::type_);
            if let (Some(markerModel), Some(draw)) = (markerModel, self.drawOf(seriesModel)) {
                Kind::updateSeriesTransform(&draw, seriesModel, &markerModel, api);
            }
        });
        None
    }

    fn toggleBlurSeries(&self, _: &Rc<View>, seriesModelList: &[Rc<SeriesModel>], isBlur: bool, _: &Rc<GlobalModel>) {
        for seriesModel in seriesModelList {
            // (There is no data before the first rendering.)
            let markerModel = getMarkerModelFromSeries(seriesModel, Kind::type_);
            if let Some(markerModel) = markerModel.filter(|markerModel| markerModel.hasData()) {
                markerModel.getData().eachItemGraphicEl(|el, _| if isBlur { enterBlur(el) } else { leaveBlur(el) });
            }
        }
    }
}
