// Ported from echarts/src/component/dataZoom/dataZoomProcessor.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::Object;

use crate::core::StageHandler;

use super::dataZoomModel;
use super::helper::{getAlignTo, getAxisMainType, getAxisProxyFromModel, setAxisProxyToModel};
use super::AxisProxy;

pub fn dataZoomProcessor() -> StageHandler {
    StageHandler::overall(|ecModel, api, _payload| {
        // Upstream creates the `AxisProxy`s in `getTargetSeries`, a scheduler hook the Rust scheduler
        // does not have. Creating them at the start of `overallReset` is equivalent: the axis-proxy
        // cache is auto-cleared at each run of "ec prepare" either way.
        ecModel.eachComponent("dataZoom", |dataZoomModel, _| {
            dataZoomModel::eachTargetAxis(dataZoomModel, |axisDim, axisIndex| {
                let axisModel = ecModel.getComponent(&getAxisMainType(axisDim), Some(axisIndex));
                if let Some(axisModel) = axisModel {
                    // Different dataZooms may control the same axis. In that case,
                    // an axisProxy serves both of them.
                    if getAxisProxyFromModel(Some(&axisModel)).is_none() {
                        // Use the first dataZoomModel as the main model of axisProxy.
                        let axisProxy = Rc::new(AxisProxy::new(axisDim.clone(), axisIndex, dataZoomModel, ecModel));
                        setAxisProxyToModel(&axisModel, axisProxy);
                    }
                }
            });
        });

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
}
