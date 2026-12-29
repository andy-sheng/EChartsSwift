// Ported from echarts/src/echarts.all.ts — keep in sync with upstream

use crate::{animation, chart, component, coord};

/// Installs all charts and components.
pub fn installAll() {
    // ----------------------------------------------
    // All of the modules that are redistributed.
    // ----------------------------------------------
    crate::extension::install(&[
        chart::line::install,
        chart::bar::install,
        chart::pie::install,
        chart::scatter::install,
        chart::radar::install,
        chart::map::install,
        chart::tree::install,
        chart::treemap::install,
        chart::graph::install,
        chart::chord::install,
        chart::gauge::install,
        chart::funnel::install,
        chart::parallel::install,
        chart::sankey::install,
        chart::boxplot::install,
        chart::candlestick::install,
        chart::effectScatter::install,
        chart::lines::install,
        chart::heatmap::install,
        chart::bar::installPictorialBar::install,
        chart::themeRiver::install,
        chart::sunburst::install,
        chart::custom::install,
    ]);

    crate::extension::install(&[
        component::grid::install,
        component::polar::install,
        component::geo::install,
        component::singleAxis::install,
        component::parallel::install,
        component::calendar::install,
        component::matrix::install,
        component::graphic::install,
        component::toolbox::install,
        component::tooltip::install,
        component::axisPointer::install,
        component::brush::install,
        component::title::install,
        component::timeline::install,
        component::marker::installMarkPoint,
        component::marker::installMarkLine,
        component::marker::installMarkArea,
        component::legend::install,
        component::dataZoom::install,
        component::visualMap::install,
        component::thumbnail::install,
        component::aria::install,
        component::transform::install,
        component::dataset::install::install,
    ]);

    // universal transition
    // chart.setOption({
    //     series: {
    //         universalTransition: { enabled: true }
    //     }
    // })
    crate::extension::install(&[animation::universalTransition::installUniversalTransition]);

    // (`LabelLayout` is one of the builtins, see `extension.rs`.)
    crate::extension::install(&[
        component::axis::installBreak::installAxisBreak,
        coord::cartesian::legacyContainLabel::installLegacyGridContainLabel,
        chart::scatter::installScatterJitter,
    ]);
}
