'use strict';

// `appendData`: more data for a chart that shows, or still paints, the data before. `clock` 1 gives each frame one part.

const frames = (n, ms = 16) => Array.from({length: n}, () => ['frame', ms]);
const wave = (start, end, k = 3) => Array.from({length: end - start}, (_, i) => [start + i, Math.round(900 * Math.sin((start + i) / k)) / 100]);
const flat = list => new Float32Array(list.flat());
const linear = {xAxis: {type: 'value', min: 0, max: 60}, yAxis: {type: 'value', min: -10, max: 10}};
const small = {progressive: 10, progressiveThreshold: 30};
const names = (start, end) => Array.from({length: end - start}, (_, i) => 'n' + (start + i));
const append = (data, seriesIndex = 0) => ['appendData', {seriesIndex, data}];
const start = (option, count = 2) => [['clock', 1], ['setOption', option], ...frames(count)];
const stream = (option, ...steps) => ({events: ['rendered'], steps: [...start(option), ...steps]});

const scatter = (data, option) => ({type: 'scatter', data, symbolSize: 8, ...small, ...option});
const chart = (series, more) => ({...linear, ...more, series: [series]});
/** Appends twice after the first data was painted, and twice more in the middle of it. */
const four = data => [append(data(12, 24)), ...frames(3), append(data(24, 36)), ...frames(4),
    append(data(36, 44)), ['frame', 16], append(data(44, 58)), ...frames(4)];

const candles = (from, to) => Array.from({length: to - from}, (_, n) => {
    const i = from + n;
    const open = Math.round(50 + 30 * Math.sin(i / 4));
    const close = i % 9 === 0 ? open : open + (i % 3 ? 6 : -7);
    return [i, open, close, Math.min(open, close) - i % 5, Math.max(open, close) + i % 4];
});
const straight = (from, to) => Array.from({length: to - from}, (_, n) => ({coords: [[from + n, (from + n) % 7 - 3], [60 - from - n, 5 - (from + n) % 11]]}));
const bent = (from, to) => Array.from({length: to - from}, (_, n) => ({coords: [[from + n, -8], [from + n + 3, n % 5], [from + n, 8]].slice(0, 2 + n % 2)}));
/** `dimensions` is what the development build of ECharts asks for if the data is typed. */
const typed = {dimensions: ['value']};
const flatLines = lines => (from, to) => flat(lines(from, to).map(({coords}) => [coords.length, ...coords.flat()]));
const lines = (data, option) => chart({type: 'lines', coordinateSystem: 'cartesian2d', data, lineStyle: {width: 2}, ...small, ...option}, {animation: false});
const cells = (from, to) => Array.from({length: to - from}, (_, i) => [(from + i) % 10, Math.floor((from + i) / 10), (from + i) * 7 % 40]);
const category = {xAxis: {data: names(0, 60)}, yAxis: {min: -10, max: 10}};
const large = {large: true, largeThreshold: 20};
const continuous = {visualMap: {min: -10, max: 10, dimension: 1, inRange: {color: ['#00f', '#f00'], symbolSize: [4, 20]}}};
const piecewise = {visualMap: {type: 'piecewise', dimension: 1, min: -10, max: 10, splitNumber: 4}};

/* ECharts throws for appended data of a boxplot, a funnel, a gauge and of a parallel series without progressive rendering,
 * see `aSeriesWithoutIncrementalLayoutWaitsForTheNextUpdate` in `rust/crates/echarts/tests/appendData.rs`. */
module.exports = {
    scatter: stream(chart(scatter(wave(0, 12))), ...four(wave)),
    /** Above the threshold from the start on */
    scatterProgressive: stream(chart(scatter(wave(0, 35))), append(wave(35, 45)), ...frames(3), append(wave(45, 58)), ...frames(4)),
    /** Many parts in one frame */
    scatterOneFrame: {
        events: ['rendered'],
        steps: [['setOption', chart(scatter(wave(0, 35)))], ...frames(2), append(wave(35, 45)), ...frames(2), append(wave(45, 58)), ...frames(2)]
    },
    scatterNotProgressive: stream(chart(scatter(wave(0, 12), {progressive: 0})), ...four(wave)),
    scatterEmpty: stream(chart(scatter([])), ...four(wave)),
    scatterNoData: stream(chart(scatter(undefined)), ...four(wave)),
    /** The chart is not updated before the next frame. */
    scatterAtOnce: {
        events: ['rendered'],
        steps: [['clock', 1], ['setOption', chart(scatter(wave(0, 5)))], append(wave(5, 40)), append(wave(40, 50)), ...frames(7)]
    },
    scatterTyped: stream(chart(scatter(flat(wave(0, 12)), {dimensions: ['x', 'y']})), ...four((a, b) => flat(wave(a, b)))),
    scatterTypedEmpty: stream(chart(scatter(new Float64Array(), {dimensions: ['x', 'y']})), ...four((a, b) => flat(wave(a, b)))),
    /** A list of numbers makes one point of each of them, if the first data was a list of points. */
    scatterTypedToList: stream(chart(scatter(wave(0, 12)), {xAxis: {data: names(0, 60)}}), append(new Float32Array([1, 2, 3])), ...frames(3)),
    scatterItems: stream(chart(scatter(wave(0, 12), {label: {show: true, formatter: '{b}'}})),
        append(wave(12, 20).map((value, i) => ({value, name: 'item' + i, id: i % 2 ? 'id' + i : undefined, itemStyle: {color: 'red'}, symbol: 'rect'}))),
        ...frames(3), append(wave(20, 25)), ...frames(3),
        ['setOption', {series: [{itemStyle: {opacity: 0.5}}]}], ...frames(3), ['frame', 1000]),
    /** Items with an option in the progressive mode, where the data before had none */
    scatterItemsProgressive: stream(chart(scatter(wave(0, 35))),
        append(wave(35, 40).map(value => ({value, itemStyle: {color: 'red'}, symbolSize: 20}))), ...frames(3),
        append(wave(40, 45).map(value => ({value, label: {show: true}}))), ...frames(3)),
    scatterNames: stream(chart(scatter(wave(0, 12).map((value, i) => ({value, name: 'a' + i % 5})), {label: {show: true, formatter: '{b}'}})),
        append(wave(12, 20).map((value, i) => ({value, name: 'a' + i}))), ...frames(3),
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'a6'}], ['frame', 16],
        ['setOption', {series: [{data: wave(2, 20).map((value, i) => ({value, name: 'a' + i % 9}))}]}], ...frames(2), ['frame', 500], ['frame', 1000]),
    /** What was appended stays when the option of the series changes, unless it is typed. */
    scatterMerge: stream(chart(scatter(wave(0, 12))), append(wave(12, 24)), ...frames(3),
        ['setOption', {series: [{itemStyle: {color: 'red'}}]}], ...frames(3), append(wave(24, 40)), ...frames(4),
        ['setOption', {title: {text: 'title'}}], ...frames(6), ['setOption', {series: [{symbolSize: 12}]}], ...frames(6),
        ['setOption', {series: [{data: wave(5, 15, 5)}]}], ...frames(2), append(wave(15, 20, 5)), ...frames(3), ['frame', 1000]),
    scatterTypedMerge: stream(chart(scatter(flat(wave(0, 12)), {dimensions: ['x', 'y']})), append(flat(wave(12, 24))), ...frames(3),
        ['setOption', {title: {text: 'title'}}], ...frames(3), ['setOption', {series: [{itemStyle: {color: 'red'}}]}], ...frames(3),
        append(flat(wave(24, 30))), ...frames(3), ['frame', 1000]),
    scatterUpdateWhileRunning: stream(chart(scatter(wave(0, 39))), append(wave(39, 50)), ['frame', 16],
        ['setOption', {series: [{itemStyle: {color: 'red'}}]}], append(wave(50, 58)), ...frames(3), ['resize', 400, 300], ...frames(8)),
    scatterCategories: stream(chart(scatter(wave(0, 12).map(([x, y]) => ['n' + x, y])), category),
        ...four((a, b) => wave(a, b).map(([x, y]) => ['n' + x, y]))),
    /** The appended names are new for the axis, whose extent does not change. */
    scatterNewCategories: stream(chart(scatter(wave(0, 12).map(([x, y]) => ['n' + x, y])), {xAxis: {type: 'category'}, yAxis: {}}),
        append([['n3', 5], ['new', 6], ['other', -20]]), ...frames(3), ['setOption', {title: {text: 'title'}}], ...frames(2), ['frame', 1000]),
    scatterValueExtent: stream(chart(scatter(wave(0, 12)), {xAxis: {}, yAxis: {}}), append(wave(12, 24)), ...frames(3), append([[100, 100]]), ...frames(2),
        ['resize', 500, 300], ...frames(3)),
    scatterTime: stream(chart(scatter([['2024-01-01', 1], ['2024-01-05', 2]]), {xAxis: {type: 'time', min: '2024-01-01', max: '2024-01-20'}, useUTC: true}),
        append([['2024-01-10', 5], [new Date(Date.UTC(2024, 0, 12)), -5]]), ...frames(3)),
    scatterEncode: stream(chart(scatter(wave(0, 12).map(([x, y]) => [y, 'name' + x, x]), {
        dimensions: ['value', 'label', 'position'], encode: {x: 'position', y: 'value', itemName: 'label'}, label: {show: true, formatter: '{b}'}
    })), ...four((a, b) => wave(a, b).map(([x, y]) => [y, 'name' + x, x]))),
    scatterItemId: stream(chart(scatter(wave(0, 12).map(([x, y]) => [x, y, 'id' + x]), {encode: {x: 0, y: 1, itemId: 2}})),
        append(wave(12, 20).map(([x, y]) => [x, y, 'id' + x])), ...frames(3),
        ['setOption', {series: [{data: wave(6, 20, 5).map(([x, y]) => [x, y, 'id' + x])}]}], ['frame', 16], ['frame', 100], ['frame', 1000]),
    scatterContinuous: stream(chart(scatter(wave(0, 12)), continuous), ...four(wave), ['dispatchAction', {type: 'selectDataRange', selected: [0, 5]}], ...frames(8)),
    scatterPiecewise: stream(chart(scatter(wave(0, 35)), piecewise), append(wave(35, 45)), ...frames(3),
        ['dispatchAction', {type: 'selectDataRange', selected: {1: false}}], ...frames(6), append(wave(45, 58)), ...frames(5)),
    scatterZoom: stream(chart(scatter(wave(0, 12)), {dataZoom: [{type: 'inside', start: 0, end: 60}]}), ...four(wave),
        ['dispatchAction', {type: 'dataZoom', start: 10, end: 90}], ...frames(8)),
    scatterZoomEmpty: stream(chart(scatter(wave(0, 35)), {dataZoom: [{type: 'slider', filterMode: 'empty', start: 20}]}), append(wave(35, 50)), ...frames(5)),
    scatterZoomNames: stream(chart(scatter(wave(0, 12).map((value, i) => ({value, name: 'a' + i})), {label: {show: true, formatter: '{b}'}}),
        {dataZoom: [{type: 'inside', start: 5, end: 30}]}), append(wave(12, 20).map(value => ({value, name: 'b' + value[0], itemStyle: {color: 'red'}}))), ...frames(3)),
    scatterStates: stream(chart(scatter(wave(0, 12), {selectedMode: 'multiple', emphasis: {itemStyle: {color: 'red'}}, select: {itemStyle: {color: 'blue'}}}),
        {animation: false, tooltip: {}}), append(wave(12, 24)), ...frames(3), ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: [3, 20]}], ['frame', 16],
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 15}], ['frame', 16], append(wave(24, 28)), ...frames(3),
        ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 26}], ['frame', 16], ['dispatchAction', {type: 'downplay', seriesIndex: 0}], ['frame', 16]),
    scatterTwoSeries: stream({...linear, legend: {}, series: [scatter(wave(0, 12), {name: 'a'}), scatter(wave(0, 35, 5), {name: 'b'})]},
        append(wave(12, 24)), append(wave(35, 40, 5), 1), ...frames(4), ['dispatchAction', {type: 'legendUnSelect', name: 'a'}], ['frame', 16],
        append(wave(24, 30)), ...frames(4), ['dispatchAction', {type: 'legendSelect', name: 'a'}], ...frames(5)),
    scatterMarkers: stream(chart(scatter(wave(0, 12), {markPoint: {data: [{type: 'max'}]}, markLine: {data: [{type: 'average'}]}})),
        append([[20, 9.5], [30, 9.8]]), ...frames(3), ['setOption', {title: {text: 'title'}}], ...frames(2), ['frame', 1000]),
    scatterPolar: stream({polar: {}, angleAxis: {max: 60}, radiusAxis: {min: -10, max: 10}, series: [scatter(wave(0, 12), {coordinateSystem: 'polar'})]}, ...four(wave)),
    scatterAria: stream(chart(scatter(wave(0, 5)), {aria: {show: true}}), append(wave(5, 8)), ...frames(3), ['setOption', {title: {text: 'title'}}], ...frames(2)),
    scatterDispose: stream(chart(scatter(wave(0, 35))), append(wave(35, 50)), ['setOption', chart(scatter(wave(0, 5))), true], ...frames(3), append(wave(5, 9)), ...frames(3)),

    largeScatter: stream(chart(scatter(wave(0, 12), large)), ...four(wave)),
    largeScatterTyped: stream(chart(scatter(flat(wave(0, 35)), {...large, dimensions: ['x', 'y']}), {animation: false, tooltip: {}}),
        append(flat(wave(35, 45))), ...frames(3), append(flat(wave(45, 58))), ...frames(4), ['mouse', 'mousemove', 460, 200], ['frame', 16]),
    largeScatterVisualMap: stream(chart(scatter(wave(0, 35), large), piecewise), append(wave(35, 45)), ...frames(3)),

    line: stream(chart({type: 'line', data: wave(0, 12), showSymbol: true}), ...four(wave)),
    lineCategories: stream(chart({type: 'line', data: wave(0, 12).map(([, y]) => y), areaStyle: {}, label: {show: true}}, category),
        ...four((a, b) => wave(a, b).map(([, y]) => y)), ['frame', 1000]),
    lineSampled: stream(chart({type: 'line', data: wave(0, 100), sampling: 'lttb', showSymbol: false}, {xAxis: {min: 0, max: 2000}}),
        append(wave(100, 2000, 50)), ...frames(2), ['frame', 1000]),
    lineStacked: stream({...category, yAxis: {min: -20, max: 20}, series: [
        {type: 'line', stack: 'a', data: wave(0, 12).map(([, y]) => Math.abs(y))}, {type: 'line', stack: 'a', data: wave(0, 12, 5).map(([, y]) => Math.abs(y))}
    ]}, append(wave(12, 20).map(([, y]) => Math.abs(y))), ...frames(3), append(wave(12, 24, 5).map(([, y]) => Math.abs(y)), 1), ...frames(3), ['frame', 1000]),

    bar: stream(chart({type: 'bar', data: wave(0, 12).map(([, y]) => y)}, category), ...four((a, b) => wave(a, b).map(([, y]) => y)), ['frame', 1000]),
    barStacked: stream({...category, yAxis: {min: 0, max: 20}, series: [
        {type: 'bar', stack: 'a', data: wave(0, 12).map(([, y]) => Math.abs(y))}, {type: 'bar', stack: 'a', data: wave(0, 12, 5).map(([, y]) => Math.abs(y))}
    ]}, append(wave(12, 20).map(([, y]) => Math.abs(y))), ...frames(3), append(wave(12, 24, 5).map(([, y]) => Math.abs(y)), 1), ...frames(3), ['frame', 1000]),
    barLarge: stream(chart({type: 'bar', data: wave(0, 35).map(([, y]) => y), ...large, ...small}, category), append(wave(35, 45).map(([, y]) => y)), ...frames(3),
        append(wave(45, 58).map(([, y]) => y)), ...frames(4)),

    candlestick: stream(chart({type: 'candlestick', data: candles(0, 12), ...small, encode: {x: 0, y: [1, 2, 3, 4]}}, {xAxis: {data: names(0, 60)}, yAxis: {min: 0, max: 100}}),
        ...four(candles)),
    /** The first data gets the numbers of the categories, appended data has to have them. */
    candlestickOrdinal: stream(chart({type: 'candlestick', data: candles(0, 12).map(item => item.slice(1)), ...small}, {xAxis: {data: names(0, 60)}, yAxis: {min: 0, max: 100}}),
        append(candles(12, 24)), ...frames(3), ['setOption', {title: {text: 'title'}}], ...frames(3), ['setOption', {series: [{barWidth: 4}]}], ...frames(2), ['frame', 1000]),
    candlestickLarge: stream(chart({type: 'candlestick', data: candles(0, 35), ...small, ...large, encode: {x: 0, y: [1, 2, 3, 4]}}, {xAxis: {data: names(0, 60)}, yAxis: {min: 0, max: 100}}),
        append(candles(35, 45)), ...frames(3), append(candles(45, 58)), ...frames(4)),
    candlestickMod: stream(chart({type: 'candlestick', data: candles(0, 35), ...small, progressiveChunkMode: 'mod', encode: {x: 0, y: [1, 2, 3, 4]}},
        {xAxis: {data: names(0, 60)}, yAxis: {min: 0, max: 100}}), append(candles(35, 45)), ...frames(3), append(candles(45, 58)), ...frames(4)),

    heatmap: stream(chart({type: 'heatmap', data: cells(0, 12), ...small}, {xAxis: {data: names(0, 10)}, yAxis: {data: names(0, 6)}, visualMap: {min: 0, max: 40, show: false}}),
        ...four(cells)),
    lines: stream(lines(straight(0, 12)), ...four(straight)),
    linesArrays: stream(lines(straight(0, 12).map(({coords}) => coords)), ...four((a, b) => straight(a, b).map(({coords}) => coords))),
    linesPolyline: stream(lines(bent(0, 12), {polyline: true}), ...four(bent)),
    linesAnimated: stream({...lines(straight(0, 12)), animation: true}, append(straight(12, 24)), ...frames(3), ['frame', 1000]),
    linesFlat: stream(lines(flatLines(straight)(0, 12), typed), ...four(flatLines(straight))),
    linesFlatPolyline: stream(lines(flatLines(bent)(0, 12), {polyline: true, ...typed}), ...four(flatLines(bent))),
    linesFlatLarge: stream(lines(flatLines(bent)(0, 35), {polyline: true, ...large, ...typed}), append(flatLines(bent)(35, 45)), ...frames(3),
        append(flatLines(bent)(45, 58)), ...frames(4), ['setOption', {title: {text: 'title'}}], ...frames(8)),
    /** The usual way of the examples: the first data comes later. */
    linesFlatEmpty: stream(lines([], {polyline: true, ...large}), append(flatLines(bent)(0, 12)), ...frames(3), append(flatLines(bent)(12, 40)), ...frames(5)),
    linesFlatList: stream(lines(Array.from(flatLines(straight)(0, 12)), typed), append(Array.from(flatLines(straight)(12, 24))), ...frames(3)),
    linesEffect: stream(lines(straight(0, 12), {effect: {show: true, symbolSize: 6}, zlevel: 1}), append(straight(12, 40)), ...frames(3)),
    effectScatter: stream(chart({type: 'effectScatter', data: wave(0, 12)}, {animation: false}), append(wave(12, 20)), ...frames(3)),
    pie: stream({animation: false, series: [{type: 'pie', data: [{name: 'a', value: 1}, {name: 'b', value: 2}]}]},
        append([{name: 'c', value: 3}, {name: 'a', value: 1}]), ...frames(3)),
    custom: stream(chart({type: 'custom', data: wave(0, 12), ...small, renderItem(params, api) {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return {type: 'circle', shape: {cx: x, cy: y, r: 4 + params.dataIndex % 5}, style: {fill: api.visual('color')}};
    }}), ...four(wave)),

    datasetRows: stream({...linear, dataset: {source: [['x', 'y', 'z'], ...wave(0, 12).map(([x, y]) => [x, y, y / 2])]},
        series: [scatter(undefined), scatter(undefined, {encode: {y: 'z'}})]},
        append(wave(12, 20).map(([x, y]) => [x, y, y / 2])), ...frames(3), ['setOption', {series: [{symbolSize: 12}, {dimensions: ['x', 'y', 'z']}]}], ...frames(3), ['frame', 1000]),
    datasetObjects: stream({...linear, dataset: {source: wave(0, 12).map(([x, y]) => ({x, y}))}, series: [scatter(undefined)]},
        append(wave(12, 20).map(([x, y]) => ({x, y}))), ...frames(3), ['setOption', {title: {text: 'title'}}], ...frames(3), ['frame', 1000]),
    datasetColumns: stream({...linear, dataset: {source: {x: [1, 2, 3], y: [4, 5, 6]}}, series: [scatter(undefined)]},
        append({x: [10, 12], y: [-3, -4]}), ...frames(3), append({x: [13], y: [5], other: [1]}), ...frames(3)),
    /** A series with an own source and one with the source of the dataset */
    datasetShared: stream({...linear, dataset: [{source: wave(0, 12)}],
        series: [scatter(undefined, {dimensions: ['x', 'y']}), scatter(undefined, {symbol: 'rect', symbolSize: 3})]},
        append(wave(12, 20)), ...frames(3), ['setOption', {series: [{}, {symbolSize: 12}]}], ...frames(3), ['frame', 1000],
        append(wave(20, 25), 1), ...frames(3), ['setOption', {series: [{symbolSize: 12}]}], ...frames(3), ['frame', 1000])
};
