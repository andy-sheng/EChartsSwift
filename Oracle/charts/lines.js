'use strict';

const value = {type: 'value', min: 0, max: 100};
const basic = {xAxis: value, yAxis: value};
const lines = (data, option) => ({type: 'lines', coordinateSystem: 'cartesian2d', data, ...option});
const frames = (...times) => times.map(ms => ['frame', ms]);

const four = [
    {coords: [[10, 10], [50, 80]], value: 12},
    {coords: [[60, 20], [90, 20]], value: 7, name: 'flat'},
    {coords: [[80, 90], [20, 60]], fromName: 'A', toName: 'B'},
    [[30, 30], [30, 70]]
];
const zigzag = [
    {coords: [[10, 10], [30, 60], [50, 20], [90, 80]], value: 3},
    {coords: [[10, 90], [60, 90], [60, 50]]},
    {coords: [[20, 20], [20, 20]]}
];

const positions = [
    'start', 'middle', 'end', 'insideStart', 'insideStartTop', 'insideStartBottom', 'insideMiddle', 'insideMiddleTop',
    'insideMiddleBottom', 'insideEnd', 'insideEndTop', 'insideEndBottom'
];

module.exports = {
    linesBasic: {
        steps: [
            ['setOption', {...basic, series: [lines(four)]}],
            ...frames(16, 150, 310, 700),
            ['setOption', {series: [{data: [
                {coords: [[20, 10], [50, 60]], value: 20},
                {coords: [[60, 20], [90, 50]], name: 'flat', lineStyle: {curveness: 0.3, color: '#f00', width: 4}}
            ]}]}],
            ...frames(16, 100, 400),
            ['setOption', {series: [{data: four}]}],
            ...frames(16, 100, 400)
        ]
    },
    linesSymbols: {
        steps: [
            ['setOption', {...basic, series: [
                lines(four, {
                    symbol: ['circle', 'arrow'], symbolSize: [8, [10, 16]],
                    lineStyle: {width: 2, opacity: 0.8, curveness: 0.2, type: 'dashed', color: '#5470c6'},
                    emphasis: {lineStyle: {color: '#f80', opacity: 1, width: 5}},
                    blur: {lineStyle: {opacity: 0.1}},
                    select: {lineStyle: {color: '#0a0'}}
                }),
                lines([
                    {coords: [[5, 50], [15, 95]], symbol: 'emptyRect', symbolSize: 14, emphasis: {lineStyle: {color: '#00f'}}},
                    {coords: [[70, 60], [95, 70]], symbol: ['none', 'pin'], symbolSize: [4, 20]}
                ], {symbol: 'none'})
            ]}],
            ...frames(16, 300, 1000),
            ['setOption', {series: [{symbol: ['none', 'triangle']}, {data: [
                {coords: [[5, 50], [15, 95]], symbol: 'diamond'},
                {coords: [[70, 60], [95, 70]]}
            ]}]}],
            ...frames(16, 500)
        ]
    },
    linesLabels: {
        steps: [
            ['setOption', {animation: false, ...basic, series: positions.map((position, i) => lines([
                {coords: [[5 + i * 7, 10], [15 + i * 7, 40]], value: i + 0.123456789012},
                {coords: [[15 + i * 7, 90], [5 + i * 7, 60]], name: 'back'}
            ], {label: {show: true, position, distance: i % 2 ? [4, 8] : 5}, lineStyle: {curveness: i % 3 ? 0 : 0.4}}))}],
            ['frame', 16]
        ]
    },
    linesLabelOptions: {
        steps: [
            ['setOption', {...basic, series: [
                // Without a distance the label is nowhere.
                lines(four, {label: {show: true}}),
                lines(four, {
                    label: {show: true, position: 'middle', distance: 0, formatter: '{b}: {c}', align: 'right',
                        verticalAlign: 'top', color: 'inherit', fontSize: 16},
                    emphasis: {label: {formatter: p => 'E' + p.dataIndex, fontWeight: 'bold'}}
                }),
                lines([
                    {coords: [[0, 5], [100, 5]], label: {show: true, position: 'start', distance: 3, formatter: 'one'}},
                    {coords: [[0, 95], [100, 95]]}
                ])
            ]}],
            ...frames(16, 400, 800),
            ['dispatchAction', {type: 'highlight', seriesIndex: 1, dataIndex: 1}],
            ...frames(16, 400)
        ]
    },
    linesPolyline: {
        steps: [
            ['setOption', {...basic, series: [lines(zigzag, {polyline: true, lineStyle: {width: 3}})]}],
            ...frames(16, 400),
            ['setOption', {series: [{
                data: [
                    {coords: [[20, 10], [40, 60], [60, 20], [95, 70]]},
                    {coords: [[10, 80], [60, 80]], lineStyle: {color: '#c23531'}, emphasis: {lineStyle: {width: 9}}}
                ],
                emphasis: {focus: 'self', lineStyle: {color: '#000'}}
            }]}],
            ...frames(16, 100, 500),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}],
            ...frames(16, 400)
        ]
    },
    linesEffect: {
        steps: [
            ['setOption', {...basic, series: [lines(four, {
                effect: {show: true, period: 2, trailLength: 0.4, symbolSize: 5, color: '#fff', shadowBlur: 10},
                lineStyle: {curveness: 0.2, width: 1}
            })]}],
            ...frames(16, 300, 500, 700, 900, 1100),
            // The same effect goes on, another period starts where it is.
            ['setOption', {series: [{effect: {symbolSize: [3, 9]}}]}],
            ...frames(16, 300),
            ['setOption', {series: [{effect: {period: 5}}]}],
            ...frames(16, 300, 2000),
            ['setOption', {series: [{effect: {symbol: 'arrow', trailLength: 0}}]}],
            ...frames(16, 300),
            ['setOption', {series: [{effect: {show: false}}]}],
            ...frames(16, 300)
        ]
    },
    linesEffectOnce: {
        steps: [
            ['setOption', {...basic, series: [
                lines(four, {effect: {show: true, period: 1, loop: false, delay: i => i * 200}}),
                lines(four.slice(0, 2), {effect: {show: true, period: 1, delay: 100, roundTrip: true, symbol: 'rect',
                    symbolSize: [2, 6], trailLength: 0.7}})
            ]}],
            ...frames(16, 200, 200, 400, 300, 300, 300, 300, 300, 300),
            ['setOption', {series: [{data: four.slice(0, 3)}]}],
            ...frames(16, 300)
        ]
    },
    linesEffectSpeed: {
        steps: [
            ['setOption', {...basic, series: [
                lines(four.slice(0, 3), {effect: {show: true, constantSpeed: 100, symbol: 'line', symbolSize: [2, 10]}}),
                lines(zigzag, {polyline: true, effect: {show: true, constantSpeed: 150, roundTrip: true}}),
                lines(zigzag, {polyline: true, effect: {show: true, period: 3, symbol: 'roundRect', symbolSize: 4}})
            ]}],
            ...frames(16, 500, 500, 700, 900, 1100, 1300, 1700),
            ['resize', 400, 300],
            ...frames(16, 500, 900)
        ]
    },
    linesLarge: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                lines(four, {large: true, largeThreshold: 2, lineStyle: {color: '#a00', width: 2}}),
                lines(four, {large: true, largeThreshold: 2, lineStyle: {curveness: 0.3}}),
                lines(zigzag, {large: true, largeThreshold: 2, polyline: true})
            ]}],
            ['frame', 16],
            ['setOption', {series: [{largeThreshold: 100}, {data: four.slice(1)}]}],
            ['frame', 16]
        ]
    },
    linesFlat: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                lines([2, 10, 10, 50, 80, 2, 60, 20, 90, 20], {dimensions: ['value'], label: {show: true, distance: 2}}),
                lines(new Float64Array([3, 10, 90, 60, 90, 60, 50, 2, 20, 20, 40, 5]),
                    {dimensions: ['value'], polyline: true}),
                lines(new Float32Array([3, 10, 80, 60, 80, 60, 40, 2, 20, 10, 40, 5]),
                    {dimensions: ['value'], polyline: true, large: true, largeThreshold: 1})
            ]}],
            ['frame', 16],
            // Merging flat coordinates loses them in upstream; other series keep theirs.
            ['setOption', {series: [{data: [2, 0, 0, 50, 50]}, {lineStyle: {width: 4}}]}],
            ['frame', 16]
        ]
    },
    linesCategory: {
        steps: [
            ['setOption', {
                xAxis: {type: 'category', data: ['a', 'b', 'c', 'd']},
                yAxis: {type: 'category', data: ['x', 'y', 'z']},
                // The old way to write the points, and points that do not exist
                series: [
                    lines([
                        [{coord: ['a', 'x'], name: 'from'}, {coord: ['c', 'z'], name: 'to', lineStyle: {width: 6}}],
                        [{coord: ['b', 'y']}, {coord: ['d', 'x'], value: 5}]
                    ], {label: {show: true, position: 'middle', distance: 5, formatter: '{b}|{c}'}}),
                    lines([{coords: [['a', 'x'], ['b', 'y']]}, {coords: [['a', null], ['b', 'y']]}, {coords: [['-', '-'], [1, 1]]}]),
                    lines(null)
                ]
            }],
            ...frames(16, 1200),
            ['setOption', {series: [{}, {data: [{coords: [['a', '-'], ['b', 'y']]}, {coords: [['a', 'y'], ['b', 'y']]}]}]}],
            ...frames(16, 500)
        ]
    },
    linesClip: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                lines([{coords: [[-20, 10], [120, 80]]}], {lineStyle: {width: 5}}),
                lines([{coords: [[-20, 20], [120, 90]]}], {clip: false})
            ]}],
            ['frame', 16],
            ['setOption', {series: [{clip: false}, {clip: true}]}],
            ['frame', 16]
        ]
    },
    linesMouse: {
        steps: [
            ['setOption', {
                animation: false, ...basic, legend: {},
                tooltip: {},
                series: [lines(four, {name: 'roads', symbol: ['none', 'arrow'], lineStyle: {width: 8},
                    selectedMode: 'single', emphasis: {focus: 'self'}, label: {show: true, distance: 5}})]
            }],
            ['frame', 16],
            // The middle of the lines 1, 0 and 2, see `linesBasic`
            ['mouse', 'mousemove', 420, 280], ...frames(16, 200),
            ['mouse', 'mousedown', 420, 280], ['mouse', 'mouseup', 420, 280], ['mouse', 'click', 420, 280], ...frames(16),
            ['mouse', 'mousemove', 204, 193], ...frames(16, 200),
            ['mouse', 'mousemove', 300, 135], ...frames(16, 200),
            ['mouse', 'mousemove', 204, 210], ...frames(16, 200),
            ['mouse', 'mousemove', 5, 5], ...frames(16, 2000),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'roads'}], ...frames(16),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'roads'}], ...frames(16)
        ]
    },
    linesNames: {
        steps: [
            ['setOption', {animation: false, ...basic, tooltip: {formatter: '{a}/{b}/{c}'},
                series: [lines(four, {id: 'x', lineStyle: {width: 8}}), lines(zigzag, {polyline: true, lineStyle: {width: 8}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ...frames(16, 200),
            ['setOption', {tooltip: {formatter: null}}],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ...frames(16, 200),
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 0}], ...frames(16, 200),
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 3}], ...frames(16, 200)
        ]
    },
    linesVisualMap: {
        steps: [
            ['setOption', {animation: false, ...basic,
                visualMap: {min: 0, max: 12, inRange: {color: ['#00f', '#f00'], opacity: [0.3, 1]}},
                series: [lines(four, {symbol: ['circle', 'arrow'], effect: {show: true}})]}],
            ...frames(16, 800)
        ]
    }
};
