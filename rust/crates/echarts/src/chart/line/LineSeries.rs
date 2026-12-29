// Ported from echarts/src/chart/line/LineSeries.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::graphic::Group;
use zrender::El;

use crate::chart::helper::createSeriesData::{createSeriesData, CreateSeriesDataOpt, UseEncodeDefaulter};
use crate::component::legend::LegendIconParams;
use crate::data::SeriesData;
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, SeriesProps};
use crate::util::symbol::createSymbol;
use crate::visual::tokens;

struct LineSeriesModel;

impl ComponentHooks for LineSeriesModel {
    fn seriesProps(&self) -> SeriesProps {
        SeriesProps { hasSymbolVisual: true, ..SeriesProps::default() }
    }

    fn getInitialData(&self, this: &Rc<ComponentModel>, _: &GlobalModel) -> Option<Rc<SeriesData>> {
        let opt = CreateSeriesDataOpt { useEncodeDefaulter: UseEncodeDefaulter::Yes, ..Default::default() };
        Some(createSeriesData(None, this, opt))
    }

    fn getLegendIcon(&self, this: &ComponentModel, opt: &LegendIconParams) -> Option<El> {
        let group = Group::new();

        let stroke = opt.lineStyle.at("stroke");
        let line = createSymbol("line", 0.0, opt.itemHeight / 2.0, opt.itemWidth, 0.0, stroke, false);
        group.add(&line);
        line.setStyle(&opt.lineStyle);

        let data = this.getData();
        let visualType = data.getVisual("symbol");
        let visualRotate = data.getVisual("symbolRotate");
        let symbolType = visualType.as_str().filter(|visualType| *visualType != "none").unwrap_or("circle");

        // Symbol size is 80% when there is a line
        let size = opt.itemHeight * 0.8;
        let symbol = createSymbol(
            symbolType,
            (opt.itemWidth - size) / 2.0,
            (opt.itemHeight - size) / 2.0,
            size,
            size,
            opt.itemStyle.at("fill"),
            false,
        );
        group.add(&symbol);

        symbol.setStyle(&opt.itemStyle);

        let symbolRotate = if opt.iconRotate.is("inherit") { visualRotate } else { opt.iconRotate.clone().or_falsy(0.0) };
        symbol.attr(&obj! {
            rotation: symbolRotate.to_number() * PI / 180.0,
            originX: opt.itemWidth / 2.0,
            originY: opt.itemHeight / 2.0
        });

        if symbolType.contains("empty") {
            let fill = symbol.styleValue("fill");
            symbol.setStyle(&obj! { stroke: fill, fill: Value::from(tokens::color::neutral00), lineWidth: 2.0 });
        }

        Some(group)
    }
}

pub fn register() {
    registerClass(ComponentClass {
        type_: "series.line".into(),
        dependencies: &["grid", "polar"],
        layoutMode: None,
        defaultOption: include_str!("../../defaults/series.line.json"),
        hooks: || Box::new(LineSeriesModel),
    });
}
