'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun', 'Mon2', 'Tue2', 'Wed2'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const series = (type, k, option) => ({type, data: days.map((_, i) => (i * k) % 7 + 1), ...option});
const two = [series('line', 3), series('bar', 5)];
const points = (n, k) => Array.from({length: n}, (_, i) => [i * 3.7 + 1, (i * k) % 11 * 1.3 + 2]);
const still = {animation: false};
const once = (option, more) => ({steps: [['setOption', {...still, ...option}], ['frame', 16]], ...more});
const mouse = (...events) => events.flatMap(([name, x, y, more]) => [
    more ? ['mouse', name, x, y, more] : ['mouse', name, x, y], ['frame', 16]
]);
/** The next call of a throttled function runs at once. */
const drag = (from, ...to) => [
    ...mouse(['mousemove', ...from], ['mousedown', ...from]),
    ...to.flatMap(point => [['mouse', 'mousemove', ...point], ['frame', 120]]),
    ...mouse(['mouseup', ...to[to.length - 1]], ['click', ...to[to.length - 1]])
];
const interact = (option, ...steps) => ({steps: [['setOption', {...still, ...option}], ['frame', 200], ...steps]});

module.exports = {
    // ------------------------------------------------------------------ slider: what it looks like
    slider: once({...axes, dataZoom: {type: 'slider', start: 20, end: 60}, series: two}),
    sliderDefaultType: once({...axes, dataZoom: {}, series: two}),
    sliderAnimation: {
        steps: [
            ['setOption', {...axes, dataZoom: {start: 20, end: 60}, series: two}],
            ['frame', 0], ['frame', 300], ['frame', 2000],
            ['dispatchAction', {type: 'dataZoom', start: 40, end: 100}],
            ['frame', 0], ['frame', 100], ['frame', 2000]
        ]
    },
    sliderInverse: once({
        xAxis: {...axes.xAxis, inverse: true}, yAxis: {inverse: true}, dataZoom: {start: 0, end: 50}, series: two
    }),
    sliderVertical: once({
        yAxis: {type: 'category', data: days}, xAxis: {},
        dataZoom: {orient: 'vertical', start: 30, end: 80}, series: [series('bar', 3)]
    }),
    sliderVerticalByAxis: once({
        yAxis: {type: 'category', data: days, inverse: true}, xAxis: {inverse: true},
        dataZoom: {yAxisIndex: 0, start: 30, end: 80}, series: [series('bar', 3)]
    }),
    sliderBothAxes: once({
        xAxis: {}, yAxis: {},
        dataZoom: [{xAxisIndex: 0, start: 10, end: 70}, {yAxisIndex: 0, start: 20, end: 90}],
        series: [{type: 'scatter', data: points(20, 5)}]
    }),
    sliderScaledAxis: once({
        xAxis: {scale: true, min: 5, max: 60}, yAxis: {scale: true},
        dataZoom: [{xAxisIndex: 0, start: 10, end: 70}],
        series: [{type: 'scatter', data: points(20, 5)}]
    }),
    sliderTime: once({
        xAxis: {type: 'time'}, yAxis: {},
        dataZoom: {start: 25, end: 75, handleLabel: {show: true}},
        series: [{type: 'line', data: days.map((_, i) => [Date.UTC(2023, 0, 1 + i * i), (i * 3) % 7])}]
    }),
    sliderLog: once({
        xAxis: {type: 'category', data: days}, yAxis: {type: 'log'},
        dataZoom: [{start: 25, end: 75}, {yAxisIndex: 0, start: 10, end: 80, handleLabel: {show: true}}],
        series: [{type: 'line', data: days.map((_, i) => 3 ** i)}]
    }),
    sliderStyle: once({
        ...axes,
        dataZoom: {
            start: 30, end: 60, left: 50, top: 20, height: 24, right: 80,
            backgroundColor: '#eee', borderColor: 'red', borderRadius: 5, fillerColor: 'rgba(255,0,0,0.3)',
            dataBackground: {lineStyle: {color: 'blue', width: 2}, areaStyle: {color: 'yellow'}},
            selectedDataBackground: {lineStyle: {color: 'green'}, areaStyle: {opacity: 0.9}},
            handleSize: '80%', handleStyle: {color: 'pink', borderColor: 'black', borderWidth: 2, shadowBlur: 3},
            handleLabel: {show: true}, textStyle: {color: 'purple', fontSize: 15, fontWeight: 'bold'},
            moveHandleSize: 12, moveHandleStyle: {color: 'orange', opacity: 1}
        },
        series: two
    }),
    sliderHandleIcon: once({
        ...axes,
        dataZoom: [
            {start: 30, end: 60, handleIcon: 'M0,0 L10,0 L10,20 L0,20 Z', handleSize: 20, handleColor: '#123456', dataBackgroundColor: 'red'},
            {start: 30, end: 60, handleIcon: 'circle', top: 10, moveHandleIcon: 'diamond'}
        ],
        series: two
    }),
    sliderNoBrush: once({
        ...axes, dataZoom: {start: 30, end: 60, brushSelect: false, showDetail: false, showDataShadow: false}, series: two
    }),
    sliderFormatter: once({
        ...axes,
        dataZoom: [
            {start: 30, end: 60, handleLabel: {show: true}, labelFormatter: 'day {value}!'},
            {yAxisIndex: 0, start: 13, end: 77, handleLabel: {show: true}, labelFormatter: (value, text) => value.toFixed(2) + '/' + text},
        ],
        series: two
    }),
    sliderPrecision: once({
        ...axes,
        dataZoom: [
            {yAxisIndex: 0, start: 13.33, end: 77.77, handleLabel: {show: true}, labelPrecision: 3},
            {yAxisIndex: 0, left: 10, start: 13.33, end: 77.77, handleLabel: {show: true}, labelPrecision: 'auto'}
        ],
        series: two
    }),
    sliderShadowEmpty: once({
        ...axes, dataZoom: {start: 0, end: 100},
        series: [{type: 'line', data: ['-', 2, 3, null, null, 5, NaN, 7, 3, '-']}]
    }),
    sliderShadowTypes: {
        steps: [
            ['setOption', {...still, ...axes, dataZoom: {start: 0, end: 100}, series: [{type: 'boxplot',
                data: [[1, 2, 3, 4, 5], [2, 3, 4, 5, 6]]}]}],
            ['frame', 16],
            ['setOption', {dataZoom: {showDataShadow: true}}], ['frame', 16]
        ]
    },
    sliderShadowCandlestick: once({
        ...axes, dataZoom: {start: 10, end: 90},
        series: [{type: 'candlestick', data: days.map((_, i) => [i % 3 + 2, i % 4 + 3, i % 3, i % 4 + 6])}]
    }),
    sliderShadowLarge: once({
        xAxis: {}, yAxis: {}, dataZoom: {start: 40, end: 50}, series: [{type: 'line', data: points(1500, 7)}]
    }),
    sliderDark: once({...axes, dataZoom: {start: 20, end: 60}, series: two}, {theme: 'dark'}),
    sliderShow: {
        steps: [
            ['setOption', {...still, ...axes, dataZoom: {show: false, start: 20, end: 60}, series: two}], ['frame', 16],
            ['setOption', {dataZoom: {show: true}}], ['frame', 16],
            ['setOption', {dataZoom: {show: false}}], ['frame', 16]
        ]
    },
    sliderNoTarget: {
        steps: [
            ['setOption', {...still, ...axes, dataZoom: {xAxisIndex: [], start: 20, end: 60}, series: two}], ['frame', 16],
            ['setOption', {dataZoom: {xAxisIndex: 0}}], ['frame', 16],
            ['setOption', {dataZoom: {xAxisIndex: []}}], ['frame', 16]
        ]
    },
    sliderResize: {
        steps: [
            ['setOption', {...still, ...axes, grid: {left: '10%'}, dataZoom: {start: 20, end: 60, height: '10%'}, series: two}],
            ['frame', 16], ['resize', 400, 300], ['frame', 16]
        ]
    },
    emptyData: {
        steps: [
            ['setOption', {...still, xAxis: {}, yAxis: {}, dataZoom: {start: 20, end: 60, minValueSpan: 5}, series: [{type: 'line', data: []}]}],
            ['frame', 16],
            ['setOption', {series: [{data: points(5, 3)}]}], ['frame', 16]
        ]
    },
    oneItem: once({...axes, xAxis: {type: 'category', data: ['a']}, dataZoom: {start: 20, end: 60}, series: [{type: 'bar', data: [3]}]}),

    // ------------------------------------------------------------------ the window
    windowValue: once({...axes, dataZoom: {startValue: 2, endValue: 'Sun'}, series: two}),
    windowValueNumbers: once({
        xAxis: {}, yAxis: {}, dataZoom: [{startValue: 12, endValue: 41.5}, {yAxisIndex: 0, startValue: 100, endValue: 4}],
        series: [{type: 'scatter', data: points(20, 5)}]
    }),
    windowValueTime: once({
        xAxis: {type: 'time'}, yAxis: {}, dataZoom: {startValue: '2023-01-10', endValue: '2023-02-05', handleLabel: {show: true}},
        series: [{type: 'line', data: days.map((_, i) => [Date.UTC(2023, 0, 1 + i * i), (i * 3) % 7])}]
    }),
    windowRangeMode: {
        steps: [
            ['setOption', {...still, xAxis: {}, yAxis: {},
                dataZoom: {rangeMode: ['value', 'percent'], start: 10, startValue: 12, end: 50, endValue: 30},
                series: [{type: 'line', data: points(12, 5)}]}],
            ['frame', 16],
            ['setOption', {series: [{data: points(20, 3)}]}], ['frame', 16]
        ]
    },
    windowSpans: {
        steps: [
            ['setOption', {...still, ...axes, dataZoom: {start: 20, end: 25, minSpan: 30, maxSpan: 60}, series: two}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', start: 0, end: 100}], ['frame', 16],
            ['setOption', {dataZoom: {minSpan: null, maxSpan: null, minValueSpan: 2, maxValueSpan: 4}}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', startValue: 'Tue', endValue: 'Wed2'}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', startValue: 'Tue', endValue: 'Tue'}], ['frame', 16]
        ]
    },
    windowSwapped: once({...axes, dataZoom: {start: 80, end: 30}, series: two}),
    windowOut: once({...axes, dataZoom: {start: -20, end: 130}, series: two}),
    filterModes: {
        steps: [
            ['setOption', {...still, xAxis: {}, yAxis: {}, dataZoom: {start: 20, end: 60, filterMode: 'filter'},
                series: [{type: 'line', data: points(20, 5)}, {type: 'scatter', data: points(15, 3)}]}],
            ['frame', 16],
            ...['weakFilter', 'empty', 'none'].flatMap(filterMode => [['setOption', {dataZoom: {filterMode}}], ['frame', 16]])
        ]
    },
    filterYAxis: {
        steps: [
            ['setOption', {...still, xAxis: {}, yAxis: {}, dataZoom: {yAxisIndex: 0, start: 20, end: 60, filterMode: 'filter'},
                series: [{type: 'line', data: points(20, 5)}, {type: 'bar', data: points(15, 3)}]}],
            ['frame', 16],
            ...['weakFilter', 'empty', 'none'].flatMap(filterMode => [['setOption', {dataZoom: {filterMode}}], ['frame', 16]])
        ]
    },
    filterCandlestick: {
        steps: ['filter', 'weakFilter', 'empty'].flatMap((filterMode, i) => [
            ['setOption', {...still, ...axes, dataZoom: {yAxisIndex: 0, start: 20, end: 60, filterMode},
                series: [{type: 'candlestick', data: days.map((_, i) => [i % 3 + 2, i % 4 + 3, i % 3, i % 4 + 6])}]}, {notMerge: true}],
            ['frame', 16]
        ])
    },
    filterStack: once({
        ...axes, dataZoom: [{start: 20, end: 70}],
        series: [series('bar', 3, {stack: 'a'}), series('bar', 5, {stack: 'a'}), series('line', 2, {stack: 'b', areaStyle: {}})]
    }),
    alignTicks: once({
        ...axes, yAxis: [{alignTicks: true}, {alignTicks: true}],
        dataZoom: [{yAxisIndex: [0, 1], start: 13, end: 77, handleLabel: {show: true}}],
        series: [series('line', 3), {type: 'bar', yAxisIndex: 1, data: days.map((_, i) => i * i * 1.7)}]
    }),
    grids: once({
        grid: [{bottom: '60%'}, {top: '55%', bottom: 70}],
        xAxis: [{type: 'category', data: days}, {type: 'category', data: days, gridIndex: 1}],
        yAxis: [{}, {gridIndex: 1}],
        dataZoom: [{xAxisIndex: [0, 1], start: 20, end: 70}],
        series: [series('line', 3), series('bar', 5, {xAxisIndex: 1, yAxisIndex: 1})]
    }),
    dataset: once({
        dataset: {source: [['day', 'a', 'b'], ...days.map((day, i) => [day, i * 2 % 5, i * 3 % 7])]},
        xAxis: {type: 'category'}, yAxis: {}, dataZoom: {startValue: 'Tue', endValue: 'Sat'},
        series: [{type: 'bar'}, {type: 'line'}]
    }),

    // ------------------------------------------------------------------ updates and actions
    updates: {
        steps: [
            ['setOption', {...axes, dataZoom: [{id: 'z', start: 20, end: 60}], series: two}], ['frame', 0], ['frame', 2000],
            ['setOption', {xAxis: {data: days.slice(2)}, series: [{data: [5, 3, 1, 2, 3, 6, 7, 8]}, {data: [1, 1, 2, 2, 3, 3, 4, 4]}]}],
            ['frame', 0], ['frame', 100], ['frame', 2000],
            ['setOption', {dataZoom: [{id: 'z', endValue: 3}]}], ['frame', 0], ['frame', 2000],
            ['setOption', {dataZoom: []}, {replaceMerge: ['dataZoom']}], ['frame', 0], ['frame', 2000]
        ]
    },
    actions: {
        steps: [
            ['setOption', {...still, ...axes, dataZoom: [
                {id: 'a', start: 20, end: 60}, {type: 'inside', start: 0, end: 50}, {id: 'c', name: 'y', yAxisIndex: 0}
            ], series: two}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', dataZoomIndex: 1, start: 30, end: 90}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', dataZoomId: 'c', startValue: 2, endValue: 4}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', batch: [
                {dataZoomIndex: 0, start: 0, end: 20}, {dataZoomName: 'y', start: 0, end: 100}
            ]}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', start: 10}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', endValue: 'Sun'}], ['frame', 16]
        ]
    },
    legend: {
        steps: [
            ['setOption', {...still, ...axes, legend: {}, dataZoom: [{yAxisIndex: 0, start: 20, end: 60}],
                series: [series('line', 3, {name: 'first'}), {type: 'bar', name: 'second', data: days.map((_, i) => i * 3)}]}],
            ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'second'}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'first'}], ['frame', 16]
        ]
    },

    // ------------------------------------------------------------------ slider: the mouse
    dragHandles: interact(
        {...axes, dataZoom: {start: 20, end: 60}, series: two},
        ...drag([181, 363], [220, 363], [300, 365]), ...drag([359, 363], [250, 363], [500, 363])
    ),
    dragHandleCross: interact(
        {...axes, dataZoom: {start: 20, end: 60, minSpan: 10}, series: two},
        ...drag([181, 363], [450, 363], [520, 365], [50, 363])
    ),
    dragWindow: interact(
        {...axes, dataZoom: {start: 20, end: 60}, series: two},
        ...drag([270, 382], [320, 382], [600, 382]), ...mouse(['mousemove', 100, 100])
    ),
    dragWindowNoBrush: interact(
        {...axes, dataZoom: {start: 20, end: 60, brushSelect: false}, series: two},
        ...drag([270, 363], [320, 363], [100, 363]), ...mouse(['mousemove', 100, 100])
    ),
    dragNotRealtime: interact(
        {...axes, dataZoom: [{start: 20, end: 60, realtime: false}, {yAxisIndex: 0, realtime: false, handleLabel: {show: true}}], series: two},
        ...drag([181, 363], [220, 363], [300, 365]), ...drag([270 + 90, 382], [320, 382]),
        ...drag([570, 341], [570, 300], [570, 280])
    ),
    dragLocked: interact(
        {...axes, dataZoom: {start: 20, end: 60, zoomLock: true}, series: two},
        ...drag([181, 363], [220, 363], [300, 365])
    ),
    dragVertical: interact(
        {yAxis: {type: 'category', data: days}, xAxis: {}, dataZoom: {yAxisIndex: 0, start: 0, end: 80}, series: [series('bar', 3)]},
        ...drag([570, 340], [570, 300], [570, 200])
    ),
    clickPanel: interact(
        {...axes, dataZoom: {start: 0, end: 20}, series: two},
        ...mouse(['mousemove', 400, 363], ['mousedown', 400, 363], ['mouseup', 400, 363], ['click', 400, 363])
    ),
    brushSelect: interact(
        {...axes, dataZoom: {start: 0, end: 20, brushStyle: {color: 'red'}}, series: two},
        ...drag([300, 363], [350, 363], [450, 370]), ...drag([500, 363], [502, 363])
    ),
    hover: interact(
        {...axes, dataZoom: {start: 20, end: 60}, series: two},
        ...mouse(['mousemove', 181, 363], ['mousemove', 270, 382], ['mousemove', 270, 100])
    ),
    hoverLabels: interact(
        {...axes, dataZoom: {start: 20, end: 60, handleLabel: {show: true}, emphasis: {
            handleLabel: {show: false}, handleStyle: {color: 'red'}, moveHandleStyle: {color: 'blue'}
        }}, series: two},
        ...mouse(['mousemove', 181, 363], ['mousemove', 270, 382], ['mousemove', 270, 100])
    ),
    dragAnimation: {
        steps: [
            ['setOption', {...axes, dataZoom: {start: 20, end: 60}, series: two}], ['frame', 0], ['frame', 2000],
            ...drag([181, 363], [220, 363], [300, 365]), ['frame', 2000]
        ]
    },

    // ------------------------------------------------------------------ inside
    insideWheel: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 80}, series: two},
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200],
        ...mouse(['mousewheel', 450, 200, {zrDelta: -2}]), ['frame', 200],
        ...mouse(['mousewheel', 450, 200, {zrDelta: 5}]), ['frame', 200],
        ...mouse(['mousewheel', 20, 20, {zrDelta: 5}]), ['frame', 200]
    ),
    insideDrag: interact(
        {...axes, dataZoom: [{type: 'inside', start: 20, end: 80}, {type: 'slider'}], series: two},
        ...drag([300, 200], [250, 200], [320, 180], [600, 180])
    ),
    insidePinch: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 80}, series: two},
        ['pinch', 200, 200, 1.4], ['frame', 200], ['pinch', 400, 200, 0.8], ['frame', 200]
    ),
    insideBothAxes: interact(
        {xAxis: {inverse: true}, yAxis: {}, dataZoom: [{type: 'inside', start: 20, end: 80}, {type: 'inside', yAxisIndex: 0, start: 10, end: 60}],
            series: [{type: 'scatter', data: points(20, 5)}]},
        ...drag([300, 200], [250, 230]), ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200]
    ),
    insideMoveOnWheel: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 60, zoomOnMouseWheel: 'shift', moveOnMouseWheel: true, moveOnMouseMove: 'ctrl'},
            series: two},
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200],
        ...mouse(['mousewheel', 200, 200, {zrDelta: -4, shiftKey: true}]), ['frame', 200],
        ...mouse(['mousewheel', 200, 200, {zrDelta: -4}]), ['frame', 200],
        ...drag([300, 200], [250, 200])
    ),
    insideLocked: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 60, zoomLock: true}, series: two},
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200], ...drag([300, 200], [250, 200])
    ),
    insideDisabled: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 60, disabled: true}, series: two},
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200], ...drag([300, 200], [250, 200]),
        ['setOption', {dataZoom: {disabled: false}}], ['frame', 200],
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}]), ['frame', 200],
        ['setOption', {dataZoom: []}, {replaceMerge: ['dataZoom']}], ['frame', 200],
        ...mouse(['mousewheel', 200, 200, {zrDelta: 1}])
    ),
    insideSpans: interact(
        {...axes, dataZoom: {type: 'inside', start: 20, end: 60, minSpan: 20, maxSpan: 50}, series: two},
        ...mouse(['mousewheel', 200, 200, {zrDelta: -5}]), ['frame', 200], ...mouse(['mousewheel', 200, 200, {zrDelta: -5}]), ['frame', 200]
    ),
    insideGrids: interact(
        {
            grid: [{bottom: '60%'}, {top: '55%'}],
            xAxis: [{type: 'category', data: days}, {type: 'category', data: days, gridIndex: 1}],
            yAxis: [{}, {gridIndex: 1}],
            dataZoom: [{type: 'inside', xAxisIndex: [0, 1], start: 20, end: 70}, {type: 'inside', yAxisIndex: 1}],
            series: [series('line', 3), series('bar', 5, {xAxisIndex: 1, yAxisIndex: 1})]
        },
        ...mouse(['mousewheel', 200, 100, {zrDelta: 1}]), ['frame', 200], ...mouse(['mousewheel', 300, 300, {zrDelta: 1}]), ['frame', 200]
    ),
    insideAnimation: {
        steps: [
            ['setOption', {...axes, dataZoom: {type: 'inside', start: 20, end: 80}, series: two}], ['frame', 0], ['frame', 2000],
            ['mouse', 'mousewheel', 300, 200, {zrDelta: 5}], ['frame', 0], ['frame', 50], ['frame', 1000]
        ]
    },
    tooltip: interact(
        {...axes, tooltip: {trigger: 'axis'}, dataZoom: [{type: 'inside', start: 20, end: 80}, {}], series: two},
        ...mouse(['mousemove', 300, 200]), ['frame', 300], ...mouse(['mousewheel', 300, 200, {zrDelta: 5}]), ['frame', 300]
    )
};
