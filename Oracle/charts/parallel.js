'use strict';

const levels = ['excellent', 'good', 'light', 'moderate'];
const axes = [
    {dim: 0, name: 'Price'}, {dim: 1, name: 'Net Weight'}, {dim: 2, name: 'Amount'},
    {dim: 3, name: 'Score', type: 'category', data: levels}
];
const rows = [[12.99, 100, 82, 'good'], [9.99, 80, 77, 'excellent'], [20, 120, 60, 'moderate'], [15, 90, 95, 'light']];
const parallel = (data, option) => ({type: 'parallel', data, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const after = (option, ...steps) => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16], ...steps]});
const mouse = (...events) => events.flatMap(event => [['mouse', ...event], ['frame', 16]]);

const many = Array.from({length: 10}, (_, i) => ({dim: i, name: 'Dimension ' + i}));
const manyRows = Array.from({length: 5}, (_, k) => many.map((_, i) => (i * 7 + k * 11) % 23));
const expandable = option => ({
    parallel: {axisExpandable: true, axisExpandCenter: 3, axisExpandCount: 4, axisExpandWidth: 90, ...option},
    parallelAxis: many, series: [parallel(manyRows)]
});

module.exports = {
    parallelBasic: animated({parallelAxis: axes, series: [parallel(rows, {lineStyle: {width: 4}})]}),
    parallelVertical: animated({
        parallel: {layout: 'vertical', left: '10%', right: 60, top: 20, height: '80%'},
        parallelAxis: axes, series: [parallel(rows)]
    }),
    parallelAxisDefault: still({
        parallel: {
            left: '5%', right: '18%', bottom: 100,
            parallelAxisDefault: {
                type: 'value', name: 'AQI', nameLocation: 'end', nameGap: 20, nameTextStyle: {color: '#fff', fontSize: 12},
                axisLine: {lineStyle: {color: '#aaa'}}, axisTick: {lineStyle: {color: '#777'}}, splitLine: {show: false},
                axisLabel: {color: '#f00'}
            }
        },
        parallelAxis: [
            {dim: 0, name: 'Day', inverse: true, max: 31, nameLocation: 'start'}, {dim: 1}, {dim: 2, name: 'PM', min: 0, max: 150, interval: 50},
            {dim: 3, type: 'category', data: levels, boundaryGap: false}
        ],
        series: [parallel(rows, {smooth: true}), parallel([[1, 2, 3, 'light']], {smooth: 0.8, lineStyle: {type: 'dashed', color: 'red'}})]
    }),
    parallelAxisTypes: still({
        parallelAxis: [
            {dim: 0, type: 'log'}, {dim: 1, type: 'time'}, {dim: 2, type: 'category'}, {dim: 3, scale: true, splitNumber: 3},
            {dim: 4, show: false}, {dim: 5, name: 'long name of an axis', nameTruncate: {maxWidth: 40}, axisLabel: {rotate: 30}}
        ],
        series: [parallel([
            [1, '2023-01-01', 'x', 100, 1, 5], [1000, '2023-06-01', 'y', 103, 2, 6], [50, '2023-12-31', 'z', '-', 3, 7],
            [10, null, null, 101, 4, 8], ['-', '2023-03-01', 'y', NaN, 5, 9]
        ])]
    }),
    parallelTwo: still({
        parallel: [{left: 40, right: 40, height: 120}, {left: 40, right: 40, top: 240, height: 120}],
        parallelAxis: [{dim: 2, parallelIndex: 0}, {dim: 0, parallelIndex: 0}, {dim: 1, parallelIndex: 1}, {dim: 0, parallelIndex: 1}, {dim: 3, parallelIndex: 1, type: 'category', data: levels}],
        series: [parallel(rows), parallel(rows, {parallelIndex: 1, name: 'second'})]
    }),
    parallelStyles: still({
        color: ['#c23531', '#2f4554'],
        parallelAxis: axes,
        series: [parallel([
            {value: rows[0], lineStyle: {color: '#0f0', width: 5, opacity: 1}}, rows[1],
            {value: rows[2], lineStyle: {type: 'dotted', shadowBlur: 4, shadowColor: '#000'}, name: 'item'}
        ], {name: 'A', lineStyle: {opacity: 0.8, cap: 'round'}}), parallel([rows[3]], {name: 'B', colorBy: 'data'})]
    }),
    parallelDataset: still({
        dataset: {source: [['product', '2015', '2016', '2017'], ['Matcha', 43.3, 85.8, 93.7], ['Milk', 83.1, 73.4, 55.1], ['Cocoa', 86.4, 65.2, 82.5]]},
        parallelAxis: [{dim: 1}, {dim: 3}, {dim: 0, type: 'category'}, {dim: 2}],
        series: [{type: 'parallel'}]
    }),
    parallelEncode: still({
        parallelAxis: [{dim: 0}, {dim: 1}, {dim: 2}],
        series: [parallel([[1, 2, 3, 4], [5, 6, 7, 8]], {encode: {dim0: 3, dim1: 0, dim2: 1}})]
    }),
    parallelVisualMap: still({
        parallelAxis: axes, visualMap: {show: true, min: 50, max: 100, dimension: 2, inRange: {color: ['#d94e5d', '#eac736', '#50a3ba']}},
        series: [parallel(rows)]
    }),
    parallelUpdate: animated(
        {parallelAxis: axes, series: [parallel(rows)]},
        {series: [{data: [[5, 60, 20, 'light'], ...rows.slice(1), [30, 200, 100, 'good']]}]},
        {series: [{data: rows.slice(0, 2), lineStyle: {width: 6, color: '#f00'}}]},
        {parallelAxis: [{inverse: true}, {max: 300}]},
        {parallel: {layout: 'vertical'}},
        {parallelAxis: [...axes.slice(0, 3), {...axes[3], show: false}, {dim: 4}]},
        {series: [{data: []}]}
    ),
    /** Upstream paints so many lines in chunks, without an animation. */
    parallelProgressive: animated(
        {parallelAxis: [{dim: 0}, {dim: 1}], series: [parallel(Array.from({length: 40}, (_, i) => [i, i * 7 % 40]), {progressive: 10, progressiveThreshold: 30})]},
        {series: [{lineStyle: {width: 3}, data: Array.from({length: 35}, (_, i) => [i * 3 % 35, i])}]},
        {series: [{data: rows}]}
    ),
    parallelLegend: after(
        {legend: {}, parallelAxis: axes, series: [parallel(rows.slice(0, 2), {name: 'A'}), parallel(rows.slice(2), {name: 'B'})]},
        ['dispatchAction', {type: 'legendUnSelect', name: 'B'}], ['frame', 16],
        ['dispatchAction', {type: 'legendSelect', name: 'B'}], ['frame', 16],
        ['resize', 400, 300], ['frame', 16]
    ),
    parallelStates: after(
        {
            parallelAxis: axes, tooltip: {},
            series: [
                parallel(rows.slice(0, 2), {name: 'A', emphasis: {focus: 'self', lineStyle: {width: 6, opacity: 1}}, blur: {lineStyle: {opacity: 0.1}}}),
                parallel(rows.slice(2), {name: 'B', selectedMode: 'single', select: {lineStyle: {color: '#00f'}}})
            ]
        },
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}], ['frame', 400],
        ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 1}], ['frame', 400],
        ['dispatchAction', {type: 'select', seriesIndex: 1, dataIndex: 0}], ['frame', 400],
        ...mouse(['mousemove', 80, 236], ['mousemove', 81, 230], ['mousemove', 150, 200], ['mousemove', 300, 20])
    ),
    /** The lines are painted along the axes, so the pointer finds them there. */
    parallelMouse: after(
        {parallelAxis: axes, tooltip: {}, series: [parallel(rows, {lineStyle: {width: 12}})]},
        ...Array.from({length: 7}, (_, i) => ['mousemove', 82, 100 + 40 * i]).flatMap(event => mouse(event)),
        ...mouse(['mousedown', 82, 178], ['mouseup', 82, 178], ['click', 82, 178])
    ),
    parallelAxisEvents: after(
        {parallelAxis: axes.map(axis => ({...axis, triggerEvent: true, tooltip: {show: true}})), tooltip: {}, series: [parallel(rows)]},
        ...mouse(['mousemove', 80, 45], ['click', 80, 45], ['mousemove', 60, 60], ['click', 520, 45])
    ),
    parallelSelectAction: after(
        {parallelAxis: axes, series: [parallel(rows, {inactiveOpacity: 0.1, activeOpacity: 0.9})]},
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: [[16, 10]]}], ['frame', 16],
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: [[9, 10], [19, 21]]}], ['frame', 16],
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: []}], ['frame', 16]
    ),
    parallelSelectCovers: after(
        {parallelAxis: axes, series: [parallel(rows)]},
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: [[10, 16]]}],
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 3, intervals: [[0, 1]]}], ['frame', 16],
        ['resize', 500, 300], ['frame', 16]
    ),
    parallelBrush: after(
        {parallelAxis: axes.map(axis => ({...axis, areaSelectStyle: {width: 30, color: 'red', opacity: 0.5}})), series: [parallel(rows)]},
        ...mouse(
            ['mousemove', 80, 300], ['mousedown', 80, 300], ['mousemove', 80, 250], ['mousemove', 80, 150], ['mouseup', 80, 150],
            ['mousemove', 80, 200], ['mousedown', 80, 200], ['mousemove', 80, 220], ['mouseup', 80, 220],
            ['mousedown', 80, 100], ['mouseup', 80, 100]
        )
    ),
    parallelBrushNotRealtime: after(
        {parallel: {layout: 'vertical'}, parallelAxis: axes.map(axis => ({...axis, realtime: false})), series: [parallel(rows)]},
        ...mouse(['mousemove', 200, 60], ['mousedown', 200, 60], ['mousemove', 260, 60], ['mousemove', 330, 62]), ['frame', 16],
        ...mouse(['mouseup', 330, 62], ['mousemove', 300, 60], ['mousedown', 300, 60], ['mousemove', 340, 60], ['mouseup', 340, 60]), ['frame', 16],
        ['setOption', {parallelAxis: [{inverse: true}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
    ),
    parallelExpand: {
        steps: [
            ['setOption', expandable()], ['frame', 16], ['frame', 1500],
            // Outside, in the middle of the window, and at both sides, not on an axis, which would be brushed
            ...mouse(['mousedown', 20, 20], ['mouseup', 20, 20], ['mousedown', 300, 200], ['mouseup', 300, 200]),
            ...mouse(['mousedown', 505, 200], ['mouseup', 505, 200]), ['frame', 1500],
            ...mouse(['mousedown', 94, 200], ['mouseup', 94, 200]), ['frame', 1500],
            // Dragged too far
            ...mouse(['mousedown', 505, 200], ['mouseup', 485, 200]), ['frame', 1500]
        ]
    },
    parallelExpandMove: after(
        expandable({axisExpandTriggerOn: 'mousemove', axisExpandRate: 0}),
        ...mouse(['mousemove', 300, 200], ['mousemove', 420, 200], ['mousemove', 440, 200], ['mousemove', 510, 200], ['mousemove', 100, 200], ['mousemove', 100, 10])
    ),
    parallelExpandSlide: after(
        expandable({axisExpandTriggerOn: 'mousemove', axisExpandSlideTriggerArea: [null, 0.2, 0.4], layout: 'vertical', axisExpandWidth: 50}),
        ...mouse(['mousemove', 300, 100]), ['frame', 100], ...mouse(['mousemove', 300, 200]), ['frame', 100], ...mouse(['mousemove', 300, 330])
    ),
    parallelExpandNarrow: after(
        expandable({axisExpandWidth: 200, axisExpandCount: 3}), ...mouse(['mousedown', 400, 200], ['mouseup', 400, 200]),
        ['resize', 1200, 300], ['frame', 16]
    ),
    parallelExpandAction: after(
        expandable(),
        ['dispatchAction', {type: 'parallelAxisExpand', axisExpandWindow: [0, 200]}], ['frame', 16],
        ['dispatchAction', {type: 'parallelAxisExpand', axisExpandWindow: [300, 3000]}], ['frame', 16],
        ['dispatchAction', {type: 'parallelAxisExpand', parallelIndex: 0, axisExpandable: false}], ['frame', 16]
    )
};
