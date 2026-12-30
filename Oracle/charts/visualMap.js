'use strict';

const axes = {xAxis: {}, yAxis: {}};
// Fixed axes so data points sit at computable pixel positions for the mouse steps.
const fixedAxes = {xAxis: {min: 0, max: 100}, yAxis: {min: 0, max: 100}};
const image = 'image://data:image/png;base64,iVBORw0KGgo=';
const data = [
    [10, 95], [20, 60], [30, 12], [40, 78], [50, 33],
    [60, 99], [70, 5], [80, 44], [90, 70], [100, 22]
];
const scatter = (extra) => ({type: 'scatter', symbolSize: 12, data, ...extra});

module.exports = {
    vmPrecisionNull: {
        steps: [
            ['setOption', {animation: false, ...axes, visualMap: [
                {type: 'piecewise', min: 0, max: 100, precision: null, splitNumber: 3}, {min: 0, max: 100, precision: null, calculable: true, right: 0}
            ], series: [scatter()]}],
            ['frame', 16]
        ]
    },
    vmUnknownDimension: {
        steps: [
            ['setOption', {animation: false, ...axes, visualMap: [
                {min: 0, max: 100, dimension: 'nothing', seriesIndex: 0},
                {type: 'piecewise', min: 0, max: 100, dimension: 'nothing', seriesIndex: 1, left: 200}, {min: 0, max: 100, dimension: 7, seriesIndex: 2, right: 0}
            ], series: [scatter(), scatter({symbol: 'rect'}), {type: 'line', data}]}],
            ['frame', 16], ['mouse', 'mousemove', 10, 200], ['frame', 16], ['mouse', 'mousemove', 210, 250], ['frame', 16]
        ]
    },
    // Each of these options replaces all colors of the one before.
    vmReplacedByColor: {
        steps: [
            ['setOption', {animation: false, ...axes, visualMap: {max: 100, inRange: {color: ['red', 'blue', 'yellow'], colorAlpha: [0.3, 0.5]}}, series: [scatter()]}],
            ['frame', 16],
            ['setOption', {visualMap: {inRange: {colorAlpha: [0.4, 0.6]}}}], ['frame', 16],
            ['setOption', {visualMap: {color: ['red', 'blue', 'green']}}], ['frame', 16],
            ['setOption', {visualMap: {controller: {outOfRange: {symbol: ['diamond']}}}}], ['frame', 16]
        ]
    },
    vmContinuousBasic: {
        steps: [
            ['setOption', {...axes, visualMap: {min: 0, max: 100}, series: [scatter()]}],
            ['frame', 16], ['frame', 400], ['frame', 1000]
        ]
    },
    vmContinuousStyles: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {
                    min: 10, max: 90, text: ['High', 'Low'], textGap: 16, precision: 1,
                    itemWidth: 24, itemHeight: 120, right: 10, top: 20,
                    formatter: '{value} u',
                    inRange: {color: ['#50a3ba', '#eac736', '#d94e5d'], symbolSize: [6, 24]},
                    outOfRange: {color: '#999'},
                    textStyle: {color: '#333', fontSize: 14},
                    backgroundColor: '#f7f7f7', borderColor: '#ccc', borderWidth: 1,
                    padding: [8, 10, 8, 10]
                },
                series: [scatter()]}],
            ['frame', 16],
            // replaceVisualOption: a new inRange replaces the old one entirely.
            ['setOption', {visualMap: {inRange: {color: ['#000', '#fff']}}}],
            ['frame', 16]
        ]
    },
    vmContinuousCalculable: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {min: 0, max: 100, calculable: true, range: [20, 80],
                    realtime: false, hoverLink: false, left: 0, bottom: 0},
                series: [scatter()]}],
            ['frame', 16],
            ['dispatchAction', {type: 'selectDataRange', selected: [40, 60]}],
            ['frame', 16],
            // An end at the extent means unbounded there.
            ['dispatchAction', {type: 'selectDataRange', selected: [0, 50]}],
            ['frame', 16],
            // A user-set range is kept (clamped) when the extent changes.
            ['setOption', {visualMap: {min: 10}}],
            ['frame', 16],
            // range: null goes back to following the extent.
            ['setOption', {visualMap: {range: null}}],
            ['frame', 16]
        ]
    },
    vmContinuousHorizontal: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {min: 0, max: 100, calculable: true, orient: 'horizontal',
                    inverse: true, text: ['max', 'min'], left: 'center', bottom: 0},
                series: [scatter()]}],
            ['frame', 16],
            ['setOption', {visualMap: {inverse: false, align: 'bottom'}}],
            ['frame', 16],
            ['setOption', {visualMap: {show: false}}],
            ['frame', 16]
        ]
    },
    vmContinuousHoverLink: {
        steps: [
            ['setOption', {animation: false, ...fixedAxes,
                visualMap: {min: 0, max: 100, calculable: true, left: 0, bottom: 0,
                    padding: 0, itemWidth: 20, itemHeight: 200},
                series: [scatter({symbolSize: 20})]}],
            ['frame', 16],
            // Sweep over the bar: hover link highlights the data in range.
            ['mouse', 'mousemove', 13, 250], ['frame', 16],
            ['mouse', 'mousemove', 13, 320], ['frame', 200],
            // Out of the bar, to an empty place
            ['mouse', 'mousemove', 300, 30], ['frame', 16], ['frame', 400],
            // Hovering a data point shows the indicator on the bar.
            // Point [50, 33] sits at (315, 235.85) on the fixed axes.
            ['mouse', 'mousemove', 315, 236], ['frame', 16], ['frame', 400],
            ['mouse', 'mousemove', 300, 30], ['frame', 16], ['frame', 400]
        ]
    },
    vmContinuousDrag: {
        steps: [
            ['setOption', {animation: false, ...fixedAxes,
                visualMap: {min: 0, max: 100, calculable: true, left: 0, bottom: 0,
                    padding: 0, itemWidth: 20, itemHeight: 200, hoverLink: false},
                series: [scatter()]}],
            ['frame', 16],
            // Drag the upper handle down: realtime updates while dragging.
            ['mouse', 'mousemove', 13, 194], ['frame', 16],
            ['mouse', 'mousedown', 13, 194], ['frame', 16],
            ['mouse', 'mousemove', 13, 240], ['frame', 16],
            ['mouse', 'mousemove', 13, 290], ['frame', 16],
            ['mouse', 'mouseup', 13, 290], ['frame', 16],
            // The whole range follows the bar between the handles.
            ['mouse', 'mousedown', 13, 340], ['frame', 16],
            ['mouse', 'mousemove', 13, 300], ['frame', 16],
            ['mouse', 'mouseup', 13, 300], ['frame', 16]
        ]
    },
    vmColorScaleDim: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {seriesIndex: 1, dimension: 0, min: 0, max: 100,
                    inRange: {colorLightness: [0.8, 0.2]}},
                series: [scatter({itemStyle: {color: '#c23531'}}),
                    scatter({data: data.map(([x, y]) => [x, y / 2]), itemStyle: {color: '#2f4554'}})]}],
            ['frame', 16]
        ]
    },
    vmVisualTypes: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {min: 0, max: 100, calculable: true, right: 0, top: 'center',
                    inRange: {opacity: [0.2, 1], symbolSize: [5, 30], symbol: ['circle', 'rect', 'diamond']},
                    outOfRange: {opacity: 0.1},
                    controller: {inRange: {color: ['#1790cf']}, outOfRange: {color: '#444'}}},
                series: [scatter()]}],
            ['frame', 16],
            ['setOption', {visualMap: {inRange: {colorAlpha: [0.3, 1]}}}, {notMerge: false}],
            ['frame', 16]
        ]
    },
    vmCategories: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {categories: ['A', 'B', 'C', 'D'], dimension: 2, left: 0, top: 0,
                    inRange: {
                        color: {A: '#c23531', B: '#2f4554', C: '#61a0a8', default: '#ccc'},
                        symbolSize: {A: 24, B: 16, C: 10, default: 6}
                    }},
                series: [scatter({data: [
                    [10, 20, 'A'], [30, 40, 'B'], [50, 60, 'C'],
                    [70, 80, 'A'], [90, 30, 'D']
                ]})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'selectDataRange', selected: {A: true, B: false, C: true, D: true}}],
            ['frame', 16]
        ]
    },
    vmPiecewiseSplitNumber: {
        steps: [
            // max 10 over 3 pieces: the split step is fractional, so the
            // precision adapts.
            ['setOption', {animation: false, ...axes,
                visualMap: {type: 'piecewise', min: 0, max: 10, splitNumber: 3,
                    minOpen: true, maxOpen: true, dimension: 0, left: 0, top: 0},
                series: [scatter({data: data.map(([x, y]) => [x / 10, y])})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'selectDataRange', selected: {1: false, 3: false}}],
            ['frame', 16]
        ]
    },
    vmPiecewisePieces: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {
                    pieces: [
                        {gt: 70, color: '#d94e5d', label: 'hot'},
                        {gt: 30, lte: 70, symbol: 'rect', symbolSize: 18},
                        {value: 22, label: 'twenty-two', color: '#5ab1ef'},
                        {lt: 10}
                    ],
                    itemSymbol: 'diamond', itemWidth: 18, itemHeight: 12,
                    itemGap: 8, textGap: 6, hoverLink: false, left: 0, top: 0,
                    outOfRange: {color: '#ddd', symbolSize: 4}
                },
                series: [scatter()]}],
            ['frame', 16],
            ['setOption', {visualMap: {orient: 'horizontal', inverse: true, text: ['end', 'start']}}],
            ['frame', 16]
        ]
    },
    vmPiecewiseSelected: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {type: 'piecewise', min: 0, max: 100, splitNumber: 4,
                    selectedMode: 'single', left: 0, top: 0, padding: 0,
                    itemWidth: 20, itemHeight: 14},
                series: [scatter()]}],
            ['frame', 16],
            // Hovering an item highlights its data.
            ['mouse', 'mousemove', 10, 7], ['frame', 16],
            ['mouse', 'mousemove', 300, 30], ['frame', 16],
            // Clicking an item selects only it in single mode.
            ['mouse', 'mousemove', 10, 55], ['mouse', 'mousedown', 10, 55],
            ['mouse', 'mouseup', 10, 55], ['mouse', 'click', 10, 55], ['frame', 16],
            ['dispatchAction', {type: 'selectDataRange', selected: {0: true, 1: true, 2: false, 3: false}}],
            ['frame', 16]
        ]
    },
    vmLegacySplitList: {
        steps: [
            // ec2 compatibility: splitList is renamed to pieces with
            // start/end as min/max, and the color list applies reversed.
            ['setOption', {animation: false, ...axes,
                visualMap: {
                    splitList: [
                        {start: 70, end: 100, label: 'high'},
                        {start: 30, end: 70},
                        {start: 0, end: 30}
                    ],
                    color: ['#d94e5d', '#eac736', '#50a3ba']
                },
                series: [scatter()]}],
            ['frame', 16]
        ]
    },
    vmLineGradient: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'category',
                data: data.map(([x]) => String(x))}, yAxis: {},
                visualMap: {min: 0, max: 100, show: false},
                series: [{type: 'line', data: data.map(([, y]) => y)}]}],
            ['frame', 16],
            ['setOption', {visualMap: {type: 'piecewise', show: false,
                pieces: [{lte: 30, color: '#50a3ba'}, {gt: 30, lte: 70, color: '#eac736'},
                    {gt: 70, color: '#d94e5d'}]},
                xAxis: {type: 'category', data: data.map(([x]) => String(x))}, yAxis: {},
                series: [{type: 'line', data: data.map(([, y]) => y)}]}, {notMerge: true}],
            ['frame', 16]
        ]
    },
    vmUpdate: {
        steps: [
            ['setOption', {animation: false, ...axes,
                visualMap: {min: 0, max: 100, calculable: true}, series: [scatter()]}],
            ['frame', 16],
            ['setOption', {animation: false, ...axes,
                visualMap: {type: 'piecewise', splitNumber: 3, min: 0, max: 100},
                series: [scatter()]}, {notMerge: true}],
            ['frame', 16],
            ['resize', 800, 300],
            ['frame', 16]
        ]
    },
    // The indicator is hidden again, which asks for a frame, whenever the pointer leaves an element.
    vmLeaveElements: {
        steps: [
            ['setOption', {animation: false, ...fixedAxes, title: [{text: 'one', left: 200, triggerEvent: true}, {text: 'two', left: 300, triggerEvent: true}],
                visualMap: {min: 0, max: 100, left: 0, bottom: 0}, series: [scatter({symbolSize: 20})]}],
            ['frame', 16], ['frame', 400],
            ['mouse', 'mousemove', 210, 25], ['frame', 100], ['mouse', 'mousemove', 310, 25], ['frame', 100],
            ['mouse', 'mousemove', 400, 25], ['frame', 100]
        ]
    },
    vmContinuousImages: {
        steps: [
            ['setOption', {animation: false, ...fixedAxes,
                visualMap: {min: 0, max: 100, calculable: true, left: 0, bottom: 0, padding: 0, itemWidth: 20, itemHeight: 200,
                    indicatorIcon: image, indicatorSize: '80%', indicatorStyle: {opacity: 0.7, shadowBlur: 3}, handleIcon: 'diamond'},
                series: [scatter({symbolSize: 20})]}],
            ['frame', 16],
            ['mouse', 'mousemove', 13, 250], ['frame', 16], ['frame', 400],
            ['mouse', 'mousemove', 315, 236], ['frame', 16], ['frame', 400],
            ['setOption', {visualMap: {handleIcon: image}}], ['frame', 16]
        ]
    }
};
