'use strict';

const {toy, svg, registerMap} = require('../maps');

// Rendering in several frames. `clock` 1 gives each frame one part, 0.3 four parts, and 0 lets the first frame do everything.

const frames = (n, ms = 16) => Array.from({length: n}, () => ['frame', ms]);
/** The parts one by one: `count` frames after the first one, and one more after which nothing is left to do */
const stream = (count, option, ...steps) => ({
    events: ['rendered'],
    steps: [['clock', 1], ['setOption', option], ...frames(count + 2), ...steps]
});
const linear = {xAxis: {type: 'value', min: 0, max: 40}, yAxis: {type: 'value', min: -10, max: 10}};
const small = {progressive: 10, progressiveThreshold: 30};
const wave = (n, k = 3, scale = 9) => Array.from({length: n}, (_, i) => [i, Math.round(scale * 100 * Math.sin(i / k)) / 100]);
const scatter = (data, option) => ({type: 'scatter', data, symbolSize: 8, ...small, ...option});
const piecewise = {visualMap: {type: 'piecewise', dimension: 1, min: -10, max: 10, splitNumber: 4}};
const continuous = {visualMap: {min: -10, max: 10, dimension: 1, inRange: {color: ['#00f', '#f00'], symbolSize: [4, 20]}}};

/** `[open, close, lowest, highest]` */
const candles = n => Array.from({length: n}, (_, i) => {
    const open = Math.round(50 + 30 * Math.sin(i / 4));
    const close = i % 9 === 0 ? open : open + (i % 3 ? 6 : -7);
    return [open, close, Math.min(open, close) - i % 5, Math.max(open, close) + i % 4];
});
const names = n => Array.from({length: n}, (_, i) => 'n' + i);
const candlestick = (n, option, more) => ({
    xAxis: {data: names(n)}, yAxis: {scale: true}, ...more,
    series: [{type: 'candlestick', data: candles(n), ...small, largeThreshold: 1000, ...option}]
});

const bars = (n, option, more) => ({
    xAxis: {type: 'category', data: names(n)}, yAxis: {}, ...more,
    series: [{type: 'bar', data: wave(n).map(([, y]) => y), large: true, largeThreshold: 20, ...small, ...option}]
});

const cells = Array.from({length: 40}, (_, i) => [i % 8, Math.floor(i / 8), i * 7 % 40]);
const heatmap = (option, more) => ({
    xAxis: {type: 'category', data: names(8)}, yAxis: {type: 'category', data: names(5)}, visualMap: {min: 0, max: 40, show: false}, ...more,
    series: [{type: 'heatmap', data: cells, ...small, ...option}]
});

const routes = (n, coords) => Array.from({length: n}, (_, i) => ({coords: coords(i)}));
const straight = i => [[i, i % 7 - 3], [40 - i, 5 - i % 11]];
const bent = i => [[i, -8], [i + 3, i % 5], ...(i % 2 ? [[i, 8]] : [])];
const lines = (data, option) => ({
    ...linear, series: [{type: 'lines', coordinateSystem: 'cartesian2d', data, lineStyle: {width: 2, opacity: 0.6}, ...small, ...option}]
});

const custom = option => ({
    type: 'custom', data: wave(35),
    renderItem(params, api) {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return {
            type: 'group', x, y,
            children: [
                {type: 'circle', shape: {cx: 0, cy: 0, r: 4 + params.dataIndex % 5}, style: {fill: api.visual('color')}},
                {type: 'text', style: {text: String(params.dataIndex), y: 6}}
            ]
        };
    },
    ...small, ...option
});

/** In the area of the map `toy` */
const places = n => Array.from({length: n}, (_, i) => [100 + i * 7 % 21, 18 + i * 5 % 17, 5 + i]);
const roads = n => places(n).map(([x, y], i) => ({coords: [[x, y], [120 - i % 9, 20 + i % 13], ...(i % 2 ? [[110, 30]] : [])]}));
/** The parts, then a zoom and a move */
const onGeo = (count, series, geo, more) => {
    const {events, steps} = stream(count, {geo: {map: 'toy', roam: true, ...geo}, ...more, series: [series]},
        ['dispatchAction', {type: 'geoRoam', componentType: 'geo', geoIndex: 0, zoom: 1.5, originX: 200, originY: 150}], ...frames(count + 2),
        ['dispatchAction', {type: 'geoRoam', componentType: 'geo', geoIndex: 0, dx: 20, dy: -30}], ['frame', 16], ['frame', 16]);
    return {events, steps: [registerMap('toy', toy), registerMap('svg', {svg}), ...steps]};
};

module.exports = {
    scatterParts: stream(3, {...linear, series: [scatter(wave(35))]}),
    /** Four parts in one frame, and the rest in the next one */
    scatterFourParts: {
        events: ['rendered'],
        steps: [['clock', 0.3], ['setOption', {...linear, series: [scatter(wave(35), {progressive: 5})]}], ...frames(4)]
    },
    scatterOneFrame: {
        events: ['rendered'],
        steps: [['setOption', {...linear, series: [scatter(wave(35), {progressive: 5})]}], ...frames(3)]
    },
    scatterBelow: stream(1, {...linear, series: [scatter(wave(29))]}),
    scatterAtThreshold: stream(3, {...linear, series: [scatter(wave(30))]}),
    scatterOff: stream(1, {...linear, series: [scatter(wave(35), {progressive: 0})]}),
    scatterFalse: stream(1, {...linear, series: [scatter(wave(35), {progressive: false})]}),
    scatterGlobal: stream(3, {
        ...linear, progressive: 12, progressiveThreshold: 20,
        series: [{type: 'scatter', data: wave(35)}, {type: 'scatter', data: wave(15, 4)}]
    }),
    scatterLabels: stream(3, {
        ...linear,
        series: [scatter(wave(35), {label: {show: true, position: 'top'}, itemStyle: {opacity: 0.5, borderColor: '#000', borderWidth: 1}})]
    }),
    scatterItems: stream(3, {
        ...linear,
        series: [scatter(wave(35).map((value, i) => (
            i % 4 ? value : i % 8 ? {value, symbol: 'rect', itemStyle: {color: 'red'}, label: {show: true}} : [value[0], '-']
        )))]
    }),
    scatterClip: stream(3, {xAxis: {min: 5, max: 25}, yAxis: {}, series: [scatter(wave(35))]}),
    scatterPiecewise: stream(3, {...linear, ...piecewise, series: [scatter(wave(35))]},
        ['dispatchAction', {type: 'selectDataRange', selected: {1: false}}], ...frames(5)),
    scatterContinuous: stream(3, {...linear, ...continuous, series: [scatter(wave(35))]},
        ['dispatchAction', {type: 'selectDataRange', selected: [-5, 5]}], ...frames(2),
        ['dispatchAction', {type: 'selectDataRange', selected: [0, 5]}], ...frames(5)),
    scatterTwoSeries: stream(5, {
        ...linear, legend: {},
        series: [scatter(wave(35), {name: 'a'}), scatter(wave(39, 5), {name: 'b', progressive: 8}), scatter(wave(12, 2), {name: 'c'})]
    }),
    scatterPolar: stream(3, {polar: {}, angleAxis: {max: 40}, radiusAxis: {min: -10, max: 10},
        series: [scatter(wave(35), {coordinateSystem: 'polar'})]}),
    scatterSingleAxis: stream(3, {singleAxis: {min: 0, max: 40}, series: [scatter(wave(35), {coordinateSystem: 'singleAxis'})]}),
    scatterStacked: stream(3, {...bars(35, {stack: 'a', progressive: 0}), series: [
        {type: 'bar', stack: 'a', data: wave(35).map(([, y]) => Math.abs(y))},
        scatter(wave(35, 4).map(([, y]) => Math.abs(y)), {stack: 'a'})
    ]}),
    scatterJitter: stream(3, {
        xAxis: {type: 'category', data: ['a', 'b'], jitter: 40}, yAxis: {},
        series: [scatter(wave(35).map(([x, y]) => [x % 2, y]))]
    }),
    /** The number of the elements decides whether they are painted in parts. */
    scatterAcrossThreshold: stream(3, {...linear, series: [scatter(wave(35))]},
        ['setOption', {series: [{data: wave(20)}]}], ...frames(3), ['frame', 1000],
        ['setOption', {series: [{data: wave(38, 5)}]}], ...frames(6),
        ['setOption', {series: [{data: wave(10)}]}], ...frames(2), ['frame', 1000]),
    scatterUpdateWhileRunning: {
        events: ['rendered'],
        steps: [
            ['clock', 1], ['setOption', {...linear, series: [scatter(wave(39))]}], ...frames(2),
            ['setOption', {series: [{data: wave(36, 5), symbolSize: 12}]}], ...frames(2),
            ['setOption', {series: [{itemStyle: {color: 'green'}}]}], ['frame', 16],
            ['setOption', {series: [{data: wave(33, 7)}]}, {lazyUpdate: true}], ...frames(6)
        ]
    },
    scatterResizeWhileRunning: {
        events: ['rendered'],
        steps: [
            ['clock', 1], ['setOption', {...linear, series: [scatter(wave(39))]}], ...frames(2),
            ['resize', 400, 300], ...frames(6), ['setTheme', 'dark'], ...frames(2), ['resize', 500, 300], ...frames(6)
        ]
    },
    scatterActionsWhileRunning: {
        events: ['rendered'],
        steps: [
            ['clock', 1],
            ['setOption', {...linear, legend: {}, tooltip: {}, series: [
                scatter(wave(39), {name: 'a', selectedMode: 'multiple', emphasis: {itemStyle: {color: 'red'}}, select: {itemStyle: {color: 'blue'}}}),
                scatter(wave(36, 5), {name: 'b', progressive: 7})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 3}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: [4, 25]}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0}], ['frame', 16],
            ['dispatchAction', {type: 'legendUnSelect', name: 'a'}], ...frames(3),
            ['dispatchAction', {type: 'legendSelect', name: 'a'}], ...frames(2),
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ...frames(8)
        ]
    },
    scatterDispose: {
        events: ['rendered'],
        steps: [
            ['clock', 1], ['setOption', {...linear, series: [scatter(wave(39)), scatter(wave(35, 5))]}], ...frames(2),
            ['setOption', {series: [scatter(wave(36, 2))]}, {replaceMerge: 'series'}], ...frames(6),
            ['setOption', {...linear, series: [{type: 'line', data: wave(20)}]}, true], ...frames(2), ['frame', 1000]
        ]
    },
    scatterHover: stream(3,
        {...linear, animation: false, tooltip: {}, series: [scatter(wave(35), {symbolSize: 20, emphasis: {scale: 1.5, itemStyle: {color: 'red'}}})]},
        ['mouse', 'mousemove', 102, 200], ['frame', 16], ['mouse', 'mousemove', 300, 217], ['frame', 16], ['frame', 300],
        ['mouse', 'click', 300, 217], ['frame', 16], ['mouse', 'mousemove', 300, 390], ['frame', 16]),
    scatterZoom: stream(3, {...linear, dataZoom: [{type: 'inside'}], series: [scatter(wave(39))]},
        ['dispatchAction', {type: 'dataZoom', start: 10, end: 95}], ...frames(2),
        ['dispatchAction', {type: 'dataZoom', start: 0, end: 95}], ...frames(5),
        ['dispatchAction', {type: 'dataZoom', start: 50, end: 95}], ...frames(3)),
    scatterZoomEmpty: stream(3, {...linear, dataZoom: [{type: 'slider', filterMode: 'empty', start: 20}], series: [scatter(wave(39))]}),
    scatterToolbox: stream(3, {...linear, dataZoom: [{type: 'inside'}], toolbox: {feature: {dataZoom: {}, restore: {}}}, series: [scatter(wave(39))]},
        ['dispatchAction', {type: 'dataZoom', start: 30, end: 100}], ...frames(3), ['dispatchAction', {type: 'restore'}], ...frames(6)),
    scatterMarkers: stream(3, {...linear, series: [scatter(wave(35), {
        markPoint: {data: [{type: 'max'}]}, markLine: {data: [{type: 'average'}]}
    })]}),

    largeScatter: stream(3, {...linear, series: [scatter(wave(35), {large: true, largeThreshold: 20})]}),
    largeScatterAlways: stream(1, {...linear, series: [scatter(wave(35), {large: true, largeThreshold: 20, progressive: 0})]}),
    largeScatterSmallSymbols: stream(3, {...linear, series: [scatter(wave(35), {large: true, largeThreshold: 20, symbolSize: 3,
        itemStyle: {shadowBlur: 3, shadowColor: 'red'}})]}),
    largeScatterSymbols: stream(3, {...linear, series: [scatter(wave(35), {large: true, largeThreshold: 20, symbol: 'triangle',
        symbolSize: [6, 12], itemStyle: {color: 'rgba(200, 0, 0, 0.4)', borderColor: '#000'}})]}),
    largeScatterSingleAxis: stream(3, {singleAxis: {min: 0, max: 40},
        series: [scatter(wave(35), {coordinateSystem: 'singleAxis', large: true, largeThreshold: 20})]}),
    /** Elements with 1e4 points and more get no more of them. Nearly all points are outside. */
    largeScatterElements: stream(4, {...linear, series: [scatter(new Float32Array(Array.from({length: 52000}, (_, i) => (
        i % 3000 < 2 ? (i % 2 ? 2 : i / 2000) : -20))), {large: true, dimensions: ['x', 'y'], progressive: 7000, progressiveThreshold: 100})]}),
    largeScatterUpdate: stream(3, {...linear, series: [scatter(wave(35), {large: true, largeThreshold: 20})]},
        ['setOption', {series: [{data: wave(39, 5)}]}], ...frames(3), ['setOption', {series: [{symbolSize: 14}]}], ...frames(6),
        ['setOption', {series: [{largeThreshold: 1000}]}], ...frames(6),
        ['setOption', {series: [{data: wave(12), largeThreshold: 10}]}], ...frames(3)),
    largeScatterHover: stream(3,
        {...linear, animation: false, tooltip: {}, series: [scatter(wave(35), {large: true, largeThreshold: 20, symbolSize: 20})]},
        ['mouse', 'mousemove', 102, 200], ['frame', 16], ['mouse', 'mousemove', 300, 217], ['frame', 16],
        ['mouse', 'click', 300, 217], ['frame', 16], ['mouse', 'mousemove', 300, 390], ['frame', 16]),
    /** The second element starts at 10500. */
    largeScatterHoverSecond: stream(4,
        {...linear, animation: false, tooltip: {}, series: [scatter(new Float32Array(Array.from({length: 26000}, (_, i) => (
            i === 25000 ? 20 : i === 25001 ? 0 : -20))), {large: true, dimensions: ['x', 'y'], symbolSize: 20, progressive: 3500, progressiveThreshold: 100})]},
        ['mouse', 'mousemove', 300, 200], ['frame', 16], ['mouse', 'click', 300, 200], ['frame', 16]),
    largeScatterVisualMap: stream(3, {...linear, ...piecewise, series: [scatter(wave(35), {large: true, largeThreshold: 20})]}),

    /** No view of its own for the parts: everything waits for the whole data. */
    effectScatter: stream(2, {...linear, series: [{type: 'effectScatter', data: wave(35), ...small}]}),
    lineIsNotProgressive: stream(2, {...linear, series: [{type: 'line', data: wave(35), ...small, showSymbol: true}, scatter(wave(35, 5))]}),
    boxplot: stream(2, {xAxis: {data: names(35)}, yAxis: {},
        series: [{type: 'boxplot', data: Array.from({length: 35}, (_, i) => [i, i + 2, i + 5, i + 7, i + 9]), ...small}]}),

    barParts: stream(3, bars(35)),
    /** Only the large mode has parts. */
    barNotLarge: stream(3, bars(35, {large: false})),
    barNotProgressive: stream(1, bars(35, {progressive: 0})),
    barHorizontal: stream(3, bars(35, {showBackground: true, backgroundStyle: {color: '#eee'}},
        {xAxis: {}, yAxis: {type: 'category', data: names(35)}})),
    barSeveral: stream(3, {
        ...bars(35), legend: {},
        series: [
            {type: 'bar', name: 'a', data: wave(35).map(([, y]) => y), large: true, largeThreshold: 20, ...small},
            {type: 'bar', name: 'b', data: wave(35, 5).map(([, y]) => y), large: true, largeThreshold: 20, ...small, progressive: 20},
            {type: 'bar', name: 'c', data: wave(35, 2).map(([, y]) => y), progressive: 0}
        ]
    }, ['dispatchAction', {type: 'legendUnSelect', name: 'a'}], ...frames(5)),
    barUpdate: stream(3, bars(35), ['setOption', bars(20)], ...frames(3), ['frame', 1000], ['setOption', bars(38, {barWidth: 5})], ...frames(5),
        ['setOption', bars(38, {clip: false, itemStyle: {color: 'red'}})], ...frames(6)),
    barHover: stream(3, bars(35, {}, {animation: false, tooltip: {}}),
        ['mouse', 'mousemove', 130, 170], ['frame', 16], ['mouse', 'mousemove', 420, 210], ['frame', 16],
        ['mouse', 'mousedown', 420, 210], ['mouse', 'mouseup', 420, 210], ['mouse', 'click', 420, 210], ['frame', 16]),
    barEmpty: stream(3, bars(35, {data: wave(35).map(([x, y]) => (x % 6 ? y : '-'))})),
    barZoom: stream(3, bars(39, {}, {dataZoom: [{start: 10, end: 100}]}),
        ['dispatchAction', {type: 'dataZoom', start: 0, end: 90}], ...frames(6)),
    barTime: stream(3, {xAxis: {type: 'time'}, yAxis: {}, useUTC: true,
        series: [{type: 'bar', large: true, largeThreshold: 20, data: wave(35).map(([x, y]) => [Date.UTC(2024, 0, 1 + x), y]), ...small}]}),

    candlestickParts: stream(4, candlestick(35)),
    candlestickMod: stream(4, candlestick(35, {progressive: 6})),
    candlestickSequential: stream(4, candlestick(35, {progressiveChunkMode: 'sequential'})),
    candlestickLarge: stream(4, candlestick(35, {large: true, largeThreshold: 20})),
    candlestickLargeSequential: stream(4, candlestick(35, {large: true, largeThreshold: 20, progressiveChunkMode: 'sequential'})),
    candlestickLargeAlways: stream(1, candlestick(35, {large: true, largeThreshold: 20, progressive: 0})),
    candlestickUpdate: stream(4, candlestick(35), ['setOption', candlestick(38, {itemStyle: {color: 'red'}})], ...frames(2),
        ['setOption', candlestick(33)], ...frames(6), ['setOption', candlestick(33, {largeThreshold: 20})], ...frames(6),
        ['setOption', candlestick(10)], ...frames(3), ['frame', 1000]),
    candlestickZoom: stream(4, candlestick(39, {}, {dataZoom: [{start: 10, end: 100}]}),
        ['dispatchAction', {type: 'dataZoom', start: 0, end: 90}], ...frames(6)),
    candlestickVisualMap: stream(4, candlestick(35, {}, {visualMap: {type: 'piecewise', dimension: 2, min: 0, max: 100}})),
    candlestickHover: stream(4, candlestick(35, {}, {animation: false, tooltip: {}}),
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
        ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 5}], ['frame', 16]),

    heatmapParts: stream(4, heatmap()),
    heatmapLabels: stream(4, heatmap({label: {show: true}, itemStyle: {borderRadius: 4}})),
    heatmapCalendar: stream(4, {
        calendar: {range: '2024-01'}, visualMap: {min: 0, max: 40},
        series: [{type: 'heatmap', coordinateSystem: 'calendar', progressive: 7, progressiveThreshold: 20,
            data: Array.from({length: 31}, (_, i) => ['2024-01-' + String(i + 1).padStart(2, '0'), i % 5 ? i : null])}]
    }),
    heatmapMatrix: stream(4, {
        matrix: {x: {data: names(8)}, y: {data: names(5)}}, visualMap: {min: 0, max: 40},
        series: [{type: 'heatmap', coordinateSystem: 'matrix', data: cells.map(([x, y, v]) => ['n' + x, 'n' + y, v]), ...small}]
    }),
    heatmapBlend: stream(4, heatmap({blendMode: 'lighter'})),
    heatmapStates: stream(4, heatmap({emphasis: {itemStyle: {color: 'red'}}, select: {itemStyle: {borderColor: '#000', borderWidth: 2}}, selectedMode: 'single'},
        {animation: false, tooltip: {}}),
        ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 12}], ['frame', 16],
        ['mouse', 'mousemove', 200, 200], ['frame', 16], ['mouse', 'mousemove', 400, 100], ['frame', 16], ['mouse', 'mousemove', 5, 5], ['frame', 16]),
    heatmapVisualMap: stream(4, heatmap({}, {visualMap: {type: 'piecewise', min: 0, max: 40, splitNumber: 4}}),
        ['dispatchAction', {type: 'selectDataRange', selected: {2: false}}], ...frames(6)),

    /** An element with an animation counts as an effect, which cannot be incremental. */
    linesAnimated: stream(3, lines(routes(35, straight))),
    linesParts: stream(3, {...lines(routes(35, straight)), animation: false}),
    linesCurved: stream(3, lines(routes(35, straight), {animation: false, lineStyle: {curveness: 0.3}, symbol: ['none', 'arrow'],
        symbolSize: 8, label: {show: true}})),
    linesPolyline: stream(3, lines(routes(35, bent), {polyline: true})),
    linesEffect: stream(3, lines(routes(35, straight), {animation: false, effect: {show: true, symbolSize: 6}, zlevel: 1})),
    linesEffectPolyline: stream(3, lines(routes(35, bent), {polyline: true, effect: {show: true, trailLength: 0.3}, zlevel: 1})),
    linesLarge: stream(3, lines(routes(35, straight), {large: true, largeThreshold: 20})),
    linesLargeCurved: stream(3, lines(routes(35, straight), {large: true, largeThreshold: 20, lineStyle: {curveness: 0.2}})),
    linesLargePolyline: stream(3, lines(routes(35, bent), {large: true, largeThreshold: 20, polyline: true})),
    linesLargeAlways: stream(1, lines(routes(35, straight), {large: true, largeThreshold: 20, progressive: 0})),
    linesLargeHover: stream(3, {...lines(routes(35, i => [[i, -9], [i, 9]]), {large: true, largeThreshold: 20, lineStyle: {width: 8}}), animation: false, tooltip: {}},
        ['mouse', 'mousemove', 180, 200], ['frame', 16], ['mouse', 'mousemove', 300, 200], ['frame', 16], ['mouse', 'mousemove', 5, 5], ['frame', 16]),
    linesHover: stream(3, {...lines(routes(35, i => [[i, -9], [i, 9]]), {lineStyle: {width: 8}}), animation: false, tooltip: {}},
        ['mouse', 'mousemove', 180, 200], ['frame', 16], ['mouse', 'mousemove', 300, 200], ['frame', 16], ['mouse', 'mousemove', 5, 5], ['frame', 16]),
    linesUpdate: stream(3, lines(routes(35, straight)), ['setOption', lines(routes(38, i => [[i, 0], [i, 5]]))], ...frames(2),
        ['setOption', lines(routes(38, bent), {polyline: true})], ...frames(6),
        ['setOption', lines(routes(12, bent), {polyline: true})], ...frames(3), ['frame', 1000]),

    parallelParts: stream(3, {parallelAxis: [{dim: 0}, {dim: 1, min: -10, max: 10}],
        series: [{type: 'parallel', data: wave(35), ...small, lineStyle: {width: 2}, smooth: 0.2}]}),
    parallelBrushed: stream(3, {parallelAxis: [{dim: 0}, {dim: 1, min: -10, max: 10}],
        series: [{type: 'parallel', data: wave(35), ...small}]},
        ['dispatchAction', {type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: [[5, 25]]}], ...frames(6)),

    customParts: stream(3, {...linear, series: [custom()]}),
    customUpdate: stream(3, {...linear, series: [custom()]}, ['setOption', {series: [{data: wave(38, 5)}]}], ...frames(2),
        ['setOption', {series: [{data: wave(8, 5)}]}], ...frames(2), ['frame', 1000], ['setOption', {series: [{data: wave(33, 5), clip: true}]}], ...frames(6)),
    customHover: stream(3, {...linear, animation: false, tooltip: {}, series: [custom({emphasis: {focus: 'self'}})]},
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
        ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 5}], ['frame', 16]),

    /** More elements than `hoverLayerThreshold` change only their style in the hover layer. */
    hoverLayer: stream(1, {...linear, animation: false, hoverLayerThreshold: 10,
        series: [{type: 'scatter', data: wave(12), symbolSize: 20, emphasis: {scale: 2, itemStyle: {color: 'red', borderWidth: 3}}}]},
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
        ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
        ['setOption', {hoverLayerThreshold: 1000}], ['frame', 16],
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 5}], ['frame', 16]),

    geoScatter: onGeo(3, scatter(places(35), {coordinateSystem: 'geo'})),
    geoScatterLabels: onGeo(3, scatter(places(35), {coordinateSystem: 'geo', label: {show: true}, symbolSize: ([, , size]) => size})),
    geoScatterLarge: onGeo(3, scatter(places(35), {coordinateSystem: 'geo', large: true, largeThreshold: 20})),
    geoScatterSVG: onGeo(3, scatter(places(35).map(([x, y]) => [(x - 100) * 8, (y - 20) * 8]), {coordinateSystem: 'geo'}), {map: 'svg'}),
    geoLines: onGeo(3, lines(roads(35), {coordinateSystem: 'geo', animation: false}).series[0]),
    geoLinesPolyline: onGeo(3, lines(roads(35), {coordinateSystem: 'geo', animation: false, polyline: true}).series[0]),
    geoLinesLarge: onGeo(3, lines(roads(35), {coordinateSystem: 'geo', large: true, largeThreshold: 20}).series[0]),
    geoHeatmap: onGeo(3, {type: 'heatmap', coordinateSystem: 'geo', data: places(35), ...small, pointSize: 10}, {}, {visualMap: {min: 0, max: 40, show: false}}),
    geoCustom: onGeo(3, custom({coordinateSystem: 'geo', data: places(35)})),
    /** The transform changes while the parts are painted. */
    geoRoamWhileRunning: {
        events: ['rendered'],
        steps: [
            registerMap('toy', toy), ['clock', 1],
            ['setOption', {geo: {map: 'toy', roam: true}, series: [
                scatter(places(39), {coordinateSystem: 'geo'}), lines(roads(39), {coordinateSystem: 'geo', animation: false, progressive: 7}).series[0]
            ]}], ...frames(2),
            ['dispatchAction', {type: 'geoRoam', componentType: 'geo', geoIndex: 0, zoom: 1.5, originX: 200, originY: 150}], ...frames(2),
            ['dispatchAction', {type: 'geoRoam', componentType: 'geo', geoIndex: 0, dx: 20, dy: -30}], ...frames(8),
            ['mouse', 'mousewheel', 300, 200, {zrDelta: 1}], ...frames(8)
        ]
    }
};
