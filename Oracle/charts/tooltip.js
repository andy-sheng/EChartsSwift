'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const series = (type, name, k, option) => ({type, name, data: days.map((_, i) => (i * k) % 7 + 1), ...option});
const two = [series('line', 'first', 3), series('bar', 'second', 5)];
const moves = (option, ...points) => ({
    steps: [['setOption', {animation: false, ...option}], ['frame', 16],
        ...points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ['frame', 16], ['frame', 300]])]
});

module.exports = {
    tooltipItem: moves({...axes, tooltip: {}, series: two}, [163, 250], [163, 251], [30, 30]),
    tooltipItemStyles: moves(
        {
            ...axes,
            tooltip: {formatter: '{a}: {b} = {c}', backgroundColor: '#334', borderColor: 'red', borderWidth: 2,
                padding: [4, 8], textStyle: {color: '#fff', fontSize: 16}},
            series: two
        },
        [163, 250], [30, 30]
    ),
    tooltipItemCallback: moves(
        {...axes, tooltip: {formatter: p => p.marker + p.seriesName + ' @' + p.name + ': ' + p.value}, series: two},
        [163, 250], [300, 320], [30, 30]
    ),
    tooltipAxis: moves({...axes, tooltip: {trigger: 'axis'}, series: two}, [163, 200], [300, 150], [301, 149], [163, 350]),
    tooltipAxisOrder: moves(
        {
            ...axes,
            tooltip: {trigger: 'axis', order: 'valueDesc', valueFormatter: value => '$' + value, axisPointer: {type: 'shadow'}},
            series: [...two, series('line', 'third', 2)]
        },
        [163, 200], [437, 100]
    ),
    tooltipAxisFormatter: moves(
        {...axes, tooltip: {trigger: 'axis', formatter: 'x={b0} first={c0} second={c1}'}, series: two},
        [231, 200], [30, 30]
    ),
    tooltipTimeAxis: moves(
        {
            xAxis: {type: 'time'}, yAxis: {},
            tooltip: {trigger: 'axis', formatter: '{yyyy}-{MM}-{dd}: {c0}'},
            series: [{type: 'line', data: [[Date.UTC(2023, 0, 1), 3], [Date.UTC(2023, 0, 2), 5], [Date.UTC(2023, 0, 3), 4]]}]
        },
        [300, 150]
    ),
    tooltipPositions: {
        steps: [
            ['setOption', {animation: false, ...axes, tooltip: {position: ['50%', 10]}, series: two}], ['frame', 16],
            ['mouse', 'mousemove', 163, 250], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {position: 'top'}}], ['frame', 16],
            ['mouse', 'mousemove', 163, 250], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {position: {right: 5, bottom: 5}}}], ['frame', 16],
            ['mouse', 'mousemove', 300, 320], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {position: (point, params, dom, rect, size) => [point[0] + 10, 20]}}], ['frame', 16],
            ['mouse', 'mousemove', 163, 250], ['frame', 16], ['frame', 300]
        ]
    },
    tooltipConfine: moves({...axes, tooltip: {trigger: 'axis', confine: true}, series: two}, [506, 100], [94, 300]),
    tooltipRichTextMode: moves({...axes, tooltip: {renderMode: 'richText'}, series: two}, [163, 250]),
    tooltipActionsAxis: {
        steps: [
            ['setOption', {animation: false, ...axes, tooltip: {trigger: 'axis'}, series: two}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 2}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'hideTip'}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'showTip', x: 300, y: 150}], ['frame', 16], ['frame', 300]
        ]
    },
    tooltipActionsItem: {
        steps: [
            ['setOption', {animation: false, ...axes, tooltip: {}, series: two}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 1}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'showTip', x: 163, y: 250, tooltip: {content: 'free tooltip'}}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'hideTip'}], ['frame', 16], ['frame', 300]
        ]
    },
    tooltipLegend: {
        steps: [
            ['setOption', {animation: false, ...axes, legend: {left: 0, top: 0, tooltip: {show: true}}, tooltip: {}, series: two}],
            ['frame', 16],
            ['mouse', 'mousemove', 20, 12], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 300, 380], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'showTip', legendIndex: 0, name: 'second'}], ['frame', 16], ['frame', 300]
        ]
    },
    tooltipAlwaysShow: {
        steps: [
            ['setOption', {animation: false, ...axes, tooltip: {trigger: 'axis', alwaysShowContent: true, hideDelay: 200}, series: two}],
            ['frame', 16],
            ['mouse', 'mousemove', 163, 200], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 30, 30], ['frame', 16], ['frame', 300],
            ['resize', 500, 300], ['frame', 16], ['frame', 300]
        ]
    }
};
