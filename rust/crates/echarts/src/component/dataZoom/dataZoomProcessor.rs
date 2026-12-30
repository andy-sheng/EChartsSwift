// Ported from echarts/src/component/dataZoom/dataZoomProcessor.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Object;

use crate::core::{Api, StageHandler};
use crate::model::{GlobalModel, SeriesModel};
use crate::util::model::removeDuplicates;

use super::dataZoomModel;
use super::helper::{getAlignTo, getAxisMainType, getAxisProxyFromModel, setAxisProxyToModel};
use super::AxisProxy;

/// `dataZoomProcessor` will only be performed in needed series. Consider if
/// there is a line series and a pie series, it is better not to update the
/// line series if only pie series is needed to be updated.
fn getTargetSeries(ecModel: &Rc<GlobalModel>, _: &Api) -> Vec<Rc<SeriesModel>> {
    // FIXME: it brings side-effect to `getTargetSeries`.
    let mut proxyList: Vec<Rc<AxisProxy>> = Vec::new();
    ecModel.eachComponent("dataZoom", |dataZoomModel, _| {
        dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
            let axisModel = ecModel.getComponent(&getAxisMainType(axisDim), Some(axisIndex));
            // Different dataZooms may control the same axis. In that case,
            // an axisProxy serves both of them.
            if let (Some(axisModel), None) = (&axisModel, getAxisProxyFromModel(axisModel.as_ref())) {
                // Use the first dataZoomModel as the main model of axisProxy.
                let axisProxy = Rc::new(AxisProxy::new(axisDim.clone(), axisIndex, dataZoomModel, ecModel));
                proxyList.push(axisProxy.clone());
                setAxisProxyToModel(axisModel, axisProxy);
            }
        });
    });

    let mut seriesModelMap: Vec<Rc<SeriesModel>> =
        proxyList.iter().flat_map(|axisProxy| axisProxy.getTargetSeriesModels()).collect();
    removeDuplicates(&mut seriesModelMap, |seriesModel| seriesModel.uid.clone());
    seriesModelMap
}

pub fn dataZoomProcessor() -> StageHandler {
    // Consider appendData, where filter should be performed. Because data process is
    // in block mode currently, it is not need to worry about that the overallProgress
    // execute every frame.
    StageHandler::overall(|ecModel, api, _payload| {
        ecModel.eachComponent("dataZoom", |dataZoomModel, _| {
            // We calculate window and reset axis here but not in model
            // init stage and not after action dispatch handler, because
            // reset should be called after seriesData.restoreData.
            let mut axisProxyNeedAlign: Vec<(Rc<AxisProxy>, Rc<AxisProxy>)> = Vec::new();
            dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
                if let Some(axisProxy) = dataZoomModel::getAxisProxy(dataZoomModel, axisDim, axisIndex) {
                    let alignToAxisProxy = getAlignTo(dataZoomModel, &axisProxy);
                    if let Some(alignToAxisProxy) = alignToAxisProxy {
                        axisProxyNeedAlign.push((axisProxy, alignToAxisProxy));
                    } else {
                        axisProxy.reset(dataZoomModel, None);
                    }
                }
            });
            for (axisProxy, alignToAxisProxy) in axisProxyNeedAlign {
                axisProxy.reset(dataZoomModel, Some(alignToAxisProxy.getWindow().percentInverted));
            }

            // Caution: data zoom filtering is order sensitive when using
            // percent range and no min/max/scale set on axis.
            // For example, we have dataZoom definition:
            // [
            //      {xAxisIndex: 0, start: 30, end: 70},
            //      {yAxisIndex: 0, start: 20, end: 80}
            // ]
            // In this case, [20, 80] of y-dataZoom should be based on data
            // that have filtered by x-dataZoom using range of [30, 70],
            // but should not be based on full raw data. Thus sliding
            // x-dataZoom will change both ranges of xAxis and yAxis,
            // while sliding y-dataZoom will only change the range of yAxis.
            // So we should filter x-axis after reset x-axis immediately,
            // and then reset y-axis and filter y-axis.
            dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
                if let Some(axisProxy) = dataZoomModel::getAxisProxy(dataZoomModel, axisDim, axisIndex) {
                    axisProxy.filterData(dataZoomModel, api);
                }
            });
        });

        ecModel.eachComponent("dataZoom", |dataZoomModel, _| {
            // Fullfill all of the range props so that user
            // is able to get them from chart.getOption().
            let axisProxy = dataZoomModel::findRepresentativeAxisProxy(dataZoomModel, None);
            if let Some(axisProxy) = axisProxy {
                let window = axisProxy.getWindow();
                let mut opt = Object::new();
                opt.set("start", window.percent[0]);
                opt.set("end", window.percent[1]);
                opt.set("startValue", window.value[0]);
                opt.set("endValue", window.value[1]);
                dataZoomModel::setCalculatedRange(dataZoomModel, &opt);
            }
        });
    })
    .dirtyOnOverallProgress()
    .getTargetSeries(getTargetSeries)
}
