// Ported from echarts/src/chart/helper/Polyline.ts — keep in sync with upstream
//! A polyline is a group with one path in it. In upstream it is a subclass of `Group`, here `Polyline` has the methods and
//! gets the group as `this`.

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::shape::PolylineShape;
use zrender::graphic::{Group, Path};
use zrender::El;

use super::line::pointsOfLayout;
use super::{LineDrawSeriesScope, LineLike};
use crate::animation::basicTransition::updateProps;
use crate::data::SeriesData;
use crate::util::states::toggleHoverEmphasis;

pub struct Polyline;

impl Polyline {
    pub fn new(lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) -> El {
        let this = Group::new();
        Polyline::_createPolyline(&this, lineData, idx, seriesScope);
        this
    }

    fn _createPolyline(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        // let seriesModel = lineData.hostModel;
        let points = pointsOfLayout(&lineData.getItemLayout(idx));

        let line = Path::new(PolylineShape { points: Some(points), ..PolylineShape::default() });

        this.add(&line);

        Polyline::_updateCommonStl(this, lineData, idx, seriesScope);
    }

    pub fn updateData(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        let Some(seriesModel) = lineData.hostModel.upgrade() else { return };

        let line = Polyline::path(this);
        updateProps(&line, &obj! { shape: obj! { points: lineData.getItemLayout(idx) } }, &seriesModel, idx);

        Polyline::_updateCommonStl(this, lineData, idx, seriesScope);
    }

    fn path(this: &El) -> El {
        this.childAt(0).expect("a polyline has a path")
    }

    fn _updateCommonStl(this: &El, lineData: &Rc<SeriesData>, idx: usize, seriesScope: Option<&LineDrawSeriesScope>) {
        let line = Polyline::path(this);

        line.useStyle(lineData.getItemVisual(idx, "style").as_object().cloned().unwrap_or_default());
        line.setStyleValue("fill", Value::Null);
        line.setStyleValue("strokeNoScale", true);

        let update = |emphasisLineStyle, focus: &Value, blurScope: &Value, emphasisDisabled| {
            line.ensureState("emphasis", |lineEmphasisState| lineEmphasisState.set("style", emphasisLineStyle));

            toggleHoverEmphasis(this, focus, blurScope, emphasisDisabled);
        };
        match seriesScope {
            Some(scope) if !lineData.hasItemOption.get() => {
                update(scope.emphasisLineStyle.clone(), &scope.focus, &scope.blurScope, scope.emphasisDisabled);
            }
            _ => {
                let emphasisModel = lineData.getItemModel(idx).getModel("emphasis");
                update(
                    emphasisModel.getModel("lineStyle").getLineStyle(&[]),
                    &emphasisModel.get("focus"),
                    &emphasisModel.get("blurScope"),
                    emphasisModel.get("disabled").truthy(),
                );
            }
        }
    }

    pub fn updateLayout(this: &El, lineData: &SeriesData, idx: usize) {
        let polyline = Polyline::path(this);
        polyline.stopAnimation(None, false);
        polyline.setShapeValue("points", lineData.getItemLayout(idx));
    }
}

impl LineLike for Polyline {
    fn new(&self, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) -> El {
        Polyline::new(data, idx, scope)
    }
    fn updateData(&self, this: &El, data: &Rc<SeriesData>, idx: usize, scope: Option<&LineDrawSeriesScope>) {
        Polyline::updateData(this, data, idx, scope);
    }
    fn updateLayout(&self, this: &El, data: &Rc<SeriesData>, idx: usize) {
        Polyline::updateLayout(this, data, idx);
    }
}
