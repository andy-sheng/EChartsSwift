'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const day = 24 * 3600 * 1000;
const start = Date.UTC(2024, 0, 1);
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const interact = (option, ...steps) => ({steps: [['setOption', {animation: false, ...option}], ...frames(16), ...steps]});
const move = (...points) => points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ...frames(16, 300)]);
const scatter = (data, option) => ({type: 'scatter', coordinateSystem: 'singleAxis', data, ...option});
/** [value on the axis, size] */
const values = [[1, 5], [12, 20], [25, 9], [33, 14], [47, 30], [58, 3], [76, 18], [99, 11]];
const sized = {symbolSize: item => item[1]};
const dates = values.map(([value, size]) => [start + value * day, size]);
const box = {left: 40, right: 50, top: 30, height: 120};
const vertical = {orient: 'vertical', position: 'left', left: 80, right: null, width: 150, top: 40, bottom: 50};

module.exports = {
    singleAxes: still(
        {singleAxis: {}, series: [scatter(values, sized)]},
        {singleAxis: {...box, inverse: true}},
        {singleAxis: {inverse: false, position: 'top'}},
        {singleAxis: {min: 20, max: 60}},
        {singleAxis: {show: false}},
        {singleAxis: {show: true, name: 'size', nameLocation: 'middle', nameGap: 30}}
    ),
    singleAxisVertical: still(
        {singleAxis: vertical, series: [scatter(values, sized)]},
        {singleAxis: {inverse: true}},
        {singleAxis: {position: 'right', name: 'height'}},
        {singleAxis: {type: 'category', data: days}, series: [scatter([0, 2, 5])]}
    ),
    singleAxisCategories: still(
        {singleAxis: {...box, type: 'category', data: days}, series: [scatter([['Mon', 4], ['Wed', 20], ['Sun', 12]], sized), scatter([0, 3, 4])]},
        {singleAxis: {boundaryGap: false}},
        {singleAxis: {inverse: true}},
        {singleAxis: {axisTick: {alignWithLabel: true}, boundaryGap: true, splitArea: {show: true}}},
        {singleAxis: {axisLabel: {interval: 1}, splitLine: {interval: 2}}}
    ),
    singleAxisTypes: still(
        {
            singleAxis: [{...box, type: 'time'}, {...box, top: 230, type: 'log'}],
            series: [scatter(dates, sized), scatter(values, {...sized, singleAxisIndex: 1})]
        },
        {singleAxis: [{min: start, max: start + 40 * day}, {logBase: 2}]},
        {singleAxis: [{splitNumber: 2}, {type: 'value', scale: true}]}
    ),
    singleAxisStyles: still(
        {
            singleAxis: {
                ...box, name: 'start', nameLocation: 'start', nameTextStyle: {color: 'red'},
                axisLine: {symbol: ['none', 'arrow'], lineStyle: {color: 'red', width: 3}},
                axisTick: {inside: true, length: 8, lineStyle: {width: 2}},
                minorTick: {show: true, splitNumber: 3, length: 4},
                axisLabel: {margin: 14, color: 'blue', rotate: 30, formatter: '{value} km'},
                splitLine: {lineStyle: {color: ['#aaa', '#ccc', 'green'], width: 3, type: 'solid', opacity: 0.8}},
                splitArea: {show: true, areaStyle: {color: ['#fee', '#eef']}}
            },
            series: [scatter(values)]
        },
        {singleAxis: {position: 'top', axisLabel: {inside: true}, splitLine: {lineStyle: {color: []}}}},
        {singleAxis: {splitLine: {show: false}, splitArea: {areaStyle: {color: '#eee'}}}},
        {singleAxis: {...vertical, axisLabel: {inside: false}, splitLine: {show: true, lineStyle: {color: ['#aaa', 'blue']}}}}
    ),
    singleAxisEmpty: still(
        {singleAxis: {...box}, series: [scatter([])]},
        {singleAxis: {type: 'category', data: []}},
        {singleAxis: {data: days}},
        {series: [scatter([['Tue', 2], ['-', 3], [null, 1]])]}
    ),
    singleAxisAnimation: animated(
        {singleAxis: {...box, splitArea: {show: true}}, series: [scatter(values, sized)]},
        {singleAxis: {max: 200}},
        {singleAxis: {top: 100}, series: [scatter(values.slice(3))]},
        {singleAxis: {min: 30, max: 60, position: 'top'}}
    ),
    singleAxisSeveral: animated(
        {
            singleAxis: days.map((name, i) => ({
                left: 100, type: 'category', boundaryGap: false, data: [...'abcdefghijkl'], top: `${i * 100 / 7 + 5}%`, height: `${100 / 7 - 10}%`,
                axisLabel: {interval: 2}, id: name
            })),
            title: days.map((text, i) => ({textBaseline: 'middle', top: `${(i + 0.5) * 100 / 7}%`, text})),
            series: days.map((name, i) => scatter(
                [...'abcdefghijkl'].map((letter, j) => [j, (i * 7 + j * 5) % 13]),
                {singleAxisId: name, symbolSize: item => item[1] * 2}
            ))
        },
        {singleAxis: [{id: 'Tue', show: false}]}
    ),
    singleAxisResize: {
        steps: [
            ['setOption', {animation: false, singleAxis: {left: '10%', width: '50%', top: 'middle', height: 60}, series: [scatter(values, sized)]}],
            ['frame', 16], ['resize', 500, 250], ['frame', 16], ['resize', 300, 420], ['frame', 16]
        ]
    },
    singleAxisOnMatrix: still({
        matrix: {x: {data: ['A', 'B']}, y: {data: ['a', 'b']}},
        singleAxis: {coordinateSystem: 'matrix', coord: ['B', 'a'], left: 10, right: 10, top: 10, bottom: 30},
        series: [scatter(values)]
    }),
    singleAxisJitter: still(
        {singleAxis: {...box, jitter: 60}, series: [scatter(values), scatter([3, 4, 5, 5, 5, 6, 40, 41, 41])]},
        {singleAxis: {jitterOverlap: false}},
        {singleAxis: {jitterMargin: 10}},
        {singleAxis: {type: 'category', data: days, jitter: 20}, series: [scatter([0, 0, 0, 3, 3, 3, 3]), scatter([1, 1, 1, 1])]},
        {singleAxis: {jitterOverlap: true}}
    ),
    singleAxisJitterVertical: still(
        {singleAxis: {...vertical, jitter: 60}, series: [scatter([3, 4, 5, 5, 5, 6, 40, 41, 41])]},
        {singleAxis: {type: 'category', data: days, jitterOverlap: false}, series: [scatter([0, 0, 0, 3, 3, 3, 3])]}
    ),
    singleAxisTooltip: interact(
        {tooltip: {trigger: 'axis'}, singleAxis: box, series: [scatter(values, {name: 'one'}), scatter([10, 12, 60, 61], {name: 'two'})]},
        ...move([100, 90], [300, 60], [302, 100], [300, 300], [540, 90]), ['mouse', 'mouseout', 700, 90], ...frames(16, 3000)
    ),
    singleAxisTooltipItem: interact(
        {tooltip: {}, singleAxis: box, series: [scatter(values, {name: 'one', symbolSize: 40})]},
        ...move([105, 90], [300, 90], [300, 145])
    ),
    singleAxisPointer: interact(
        {
            axisPointer: {type: 'line', label: {show: true, precision: 1, backgroundColor: 'green'}, lineStyle: {color: 'red', width: 3}},
            singleAxis: {...box, axisPointer: {show: true, snap: false}}, series: [scatter(values)]
        },
        ...move([100, 90], [300, 60]), ['setOption', {singleAxis: {position: 'top', axisPointer: {label: {margin: 20}}}}], ['frame', 16],
        ...move([400, 60], [20, 60])
    ),
    singleAxisPointerShadow: interact(
        {tooltip: {trigger: 'axis', axisPointer: {type: 'shadow'}}, singleAxis: {...box, type: 'category', data: days}, series: [scatter([0, 1, 5])]},
        ...move([60, 90], [300, 60], [470, 100]), ['setOption', {singleAxis: vertical}], ['frame', 16], ...move([100, 100], [130, 300], [200, 330])
    ),
    singleAxisPointerVertical: interact(
        {tooltip: {trigger: 'axis', axisPointer: {type: 'cross'}}, singleAxis: vertical, series: [scatter(values)]},
        ...move([100, 100], [130, 300], [200, 330], [20, 200])
    ),
    singleAxisPointerHandle: interact(
        {
            singleAxis: {...box, axisPointer: {show: true, value: 40, snap: true, handle: {show: true, margin: 30}, label: {show: true}}},
            tooltip: {triggerOn: 'none', trigger: 'axis'}, series: [scatter(values)]
        },
        ['mouse', 'mousemove', 245, 190], ['frame', 16], ['mouse', 'mousedown', 245, 190], ['mouse', 'mousemove', 300, 195], ...frames(16, 100),
        ['mouse', 'mousemove', 420, 190], ...frames(16, 100), ['mouse', 'mousemove', 800, 190], ...frames(16, 100), ['mouse', 'mouseup', 800, 190], ...frames(16, 300),
        ['setOption', {singleAxis: vertical}], ...frames(16, 300)
    ),
    singleAxisPointerAction: interact(
        {tooltip: {trigger: 'axis'}, singleAxis: box, series: [scatter(values)]},
        ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 3}], ...frames(16, 300),
        ['dispatchAction', {type: 'updateAxisPointer', currTrigger: 'mousemove', axesInfo: [{axisDim: 'single', axisIndex: 0, value: 58}]}], ...frames(16, 300),
        ['dispatchAction', {type: 'hideTip'}], ...frames(16, 300)
    ),
    singleAxisDataZoom: interact(
        {singleAxis: box, dataZoom: [{type: 'inside', singleAxisIndex: 0, start: 20, end: 70}, {singleAxisIndex: 0, start: 20, end: 70}], series: [scatter(values, sized)]},
        ['mouse', 'mousewheel', 300, 90, {zrDelta: 1}], ['frame', 16], ['mouse', 'mousewheel', 100, 90, {zrDelta: -1}], ['frame', 16],
        ['mouse', 'mousedown', 300, 90], ['mouse', 'mousemove', 340, 95], ['frame', 16], ['mouse', 'mouseup', 340, 95],
        ['dispatchAction', {type: 'dataZoom', start: 0, end: 50}], ['frame', 16],
        ['setOption', {singleAxis: {inverse: true}}], ['frame', 16],
        ['mouse', 'mousedown', 300, 90], ['mouse', 'mousemove', 340, 95], ['frame', 16], ['mouse', 'mouseup', 340, 95]
    ),
    singleAxisDataZoomVertical: interact(
        {
            singleAxis: vertical, dataZoom: [{type: 'inside', start: 20, end: 70, orient: 'vertical'}, {orient: 'vertical', start: 20, end: 70}],
            series: [scatter(values, sized)]
        },
        ['mouse', 'mousewheel', 150, 150, {zrDelta: 1}], ['frame', 16],
        ['mouse', 'mousedown', 150, 150], ['mouse', 'mousemove', 150, 190], ['frame', 16], ['mouse', 'mouseup', 150, 190]
    ),
    singleAxisSeries: animated({
        singleAxis: {...box, max: 100},
        visualMap: {min: 0, max: 30, dimension: 1},
        series: [
            {type: 'effectScatter', coordinateSystem: 'singleAxis', data: values, symbolSize: 14},
            {type: 'graph', coordinateSystem: 'singleAxis', data: [{name: 'a', value: 5}, {name: 'b', value: 60}], links: [{source: 'a', target: 'b'}], symbolSize: 20}
        ]
    }),
    singleAxisConvert: interact(
        {singleAxis: [box, {...vertical, top: 200}], series: [scatter(values), scatter(values, {singleAxisIndex: 1})]},
        ...[{singleAxisIndex: 0}, {singleAxisIndex: 1}, {seriesIndex: 0}, {seriesIndex: 1}].flatMap(finder => [
            ['convert', 'convertToPixel', finder, 30], ['convert', 'convertToPixel', finder, [30]],
            ['convert', 'convertFromPixel', finder, [200, 230]],
            ['convert', 'containPixel', finder, [200, 100]], ['convert', 'containPixel', finder, [100, 230]], ['convert', 'containPixel', finder, [250, 230]]
        ]), ['frame', 16]
    ),
    singleAxisTheme: {
        steps: [['setOption', {animation: false, singleAxis: box, series: [scatter(values)]}], ['frame', 16], ['setTheme', 'dark'], ['frame', 16]]
    }
};
