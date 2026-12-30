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
    axisPointerLine: moves(
        {...axes, xAxis: {...axes.xAxis, axisPointer: {show: true}}, series: two},
        [163, 200], [300, 150], [30, 30]
    ),
    axisPointerShadow: moves(
        {...axes, xAxis: {...axes.xAxis, axisPointer: {show: true, type: 'shadow', label: {show: true}}}, series: two},
        [231, 200], [440, 100], [163, 350]
    ),
    axisPointerCross: moves(
        {
            ...axes,
            tooltip: {trigger: 'axis', showContent: false,
                axisPointer: {type: 'cross', label: {precision: 2, backgroundColor: '#283b56'}, crossStyle: {color: '#999', width: 2}}},
            series: two
        },
        [200, 150], [350, 250], [30, 30]
    ),
    axisPointerValueLabel: {
        steps: [
            ['setOption', {animation: false,
                xAxis: {type: 'category', data: days,
                    axisPointer: {show: true, status: 'show', value: 'Thu', label: {show: true, formatter: p => 'at ' + p.value}}},
                yAxis: {type: 'value',
                    axisPointer: {show: true, status: 'show', value: 3.456, label: {show: true, precision: 1, margin: 8},
                        lineStyle: {color: 'green', width: 2}}},
                series: two}],
            ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 300, 150], ['frame', 16], ['frame', 300]
        ]
    },
    axisPointerHandle: {
        steps: [
            ['setOption', {animation: false, ...axes,
                xAxis: {...axes.xAxis, axisPointer: {show: true, value: 'Wed', snap: true, handle: {show: true, margin: 30}, label: {show: true}}},
                series: two}],
            ['frame', 16], ['frame', 300],
            ['mouse', 'mousedown', 231, 370], ['frame', 16],
            ['mouse', 'mousemove', 320, 370], ['frame', 16], ['frame', 100],
            ['mouse', 'mouseup', 320, 370], ['frame', 16], ['frame', 300]
        ]
    },
    axisPointerLink: moves(
        {
            xAxis: [
                {type: 'category', data: days, axisPointer: {show: true, label: {show: true}}},
                {type: 'category', data: days, position: 'top', axisPointer: {show: true, label: {show: true}}}
            ],
            yAxis: {},
            series: [series('line', 'first', 3), {...series('bar', 'second', 5), xAxisIndex: 1}],
            axisPointer: {link: [{xAxisIndex: 'all'}]}
        },
        [163, 200], [369, 120]
    ),
    axisPointerTriggerClick: {
        steps: [
            ['setOption', {animation: false, ...axes, xAxis: {...axes.xAxis, axisPointer: {show: true}},
                axisPointer: {triggerOn: 'click'}, series: two}],
            ['frame', 16],
            ['mouse', 'mousemove', 300, 150], ['frame', 16], ['frame', 100],
            ['mouse', 'click', 163, 200], ['frame', 16], ['frame', 300],
            ['mouse', 'click', 437, 100], ['frame', 16], ['frame', 300]
        ]
    },
    axisPointerUpdateAction: {
        steps: [
            ['setOption', {animation: false, ...axes, xAxis: {...axes.xAxis, axisPointer: {show: true, label: {show: true}}}, series: two}],
            ['frame', 16],
            ['dispatchAction', {type: 'updateAxisPointer', x: 300, y: 150}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'updateAxisPointer', seriesIndex: 0, dataIndex: 5}], ['frame', 16], ['frame', 300]
        ]
    }
};
