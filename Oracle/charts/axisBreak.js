'use strict';
// Axis breaks: `xAxis.breaks`, `breakArea`, the ticks and labels around them and the actions that expand them

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const mouse = (...points) => points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ...frames(16, 400)]);
const click = (x, y) => [...mouse([x, y]), ['mouse', 'mousedown', x, y], ['mouse', 'mouseup', x, y], ['mouse', 'click', x, y]];

const amounts = [1500, 2032, 103010, 3154, 3106679, 4330, 104100];
const twoBreaks = [{start: 5000, end: 100000, gap: '1.5%'}, {start: 105000, end: 3100000, gap: '1.5%'}];
const bar = (data = amounts, option) => ({type: 'bar', data, ...option});
const valueY = (yAxis, option) => ({xAxis: category, yAxis: {breaks: twoBreaks, ...yAxis}, series: [bar()], ...option});

const hour = 3600e3;
const open = Date.UTC(2024, 3, 9, 9, 30);
/** Trading hours: 9:30 - 11:30 and 13:00 - 15:00 of some days */
const trading = (count, step = 10) => Array.from({length: count}, (_, day) => day * 24 * hour).flatMap(
    day => [open, open + 3.5 * hour].flatMap(start => Array.from({length: 120 / step + 1}, (_, i) => {
        const time = day + start + i * step * 60e3;
        return [time, Math.round(1000 + 80 * Math.sin(time / 5e6) + 30 * Math.cos(time / 1.7e6))];
    }))
);
const lunch = [{start: open + 2 * hour, end: open + 3.5 * hour, gap: 0}];
const nights = (count, gap) => Array.from({length: count - 1}, (_, day) => ({
    start: open + 5.5 * hour + day * 24 * hour, end: open + (day + 1) * 24 * hour, gap
}));
const intraday = (xAxis, option) => ({
    useUTC: true, xAxis: {type: 'time', breaks: lunch, ...xAxis}, yAxis: {min: 'dataMin'},
    series: [{type: 'line', symbol: 'none', data: trading(1)}], ...option
});
const both = series => ({xAxis: {breaks: [{start: 20, end: 60, gap: 2}]}, yAxis: {breaks: [{start: 100, end: 900, gap: '5%'}]}, series});
const points = [[5, 40], [12, 80], [18, 950], [30, 500], [66, 990], [72, 60], [80, 1020]];

module.exports = {
    // ------------------------------------------------------------ Value axes
    breakValue: animated(valueY(), {series: [bar(amounts.slice().reverse())]}),
    breakGaps: still(
        valueY({breaks: [{start: 5000, end: 100000}]}), // No gap
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: 2000}]}},
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: ' 10% '}, {start: 105000, end: 3100000, gap: '500'}]}},
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: -5}, {start: 105000, end: 3100000, gap: '120%'}]}},
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: '40%'}, {start: 105000, end: 3100000, gap: '30%'}]}}
    ),
    breakInput: still(
        valueY({breaks: [{start: 100000, end: 5000, gap: '3%'}, null, {start: 3}, {start: 3000000, end: '105000', gap: '3%'}]}),
        // The second one overlaps, so it does not count
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: '3%'}, {start: 60000, end: 200000}, {start: 300000, end: 3000000}]}},
        {yAxis: {breaks: [{start: 4000, end: 4000, gap: '3%'}]}},
        {yAxis: {breaks: [{start: 5000, end: 100000, gap: '3%', isExpanded: true}, {start: 105000, end: 3100000}]}},
        {yAxis: {breaks: []}},
        {yAxis: {breaks: null}}
    ),
    breakOutOfExtent: still(
        valueY({min: 50000, max: 3104000}),
        {yAxis: {min: 0, max: 50000}},
        {yAxis: {min: 20000, max: 80000}},
        {yAxis: {min: 100000, max: 105000}},
        {yAxis: {min: 6000, max: 9000, breaks: [{start: 5000, end: 100000, gap: 100}]}},
        {yAxis: {min: 50000, max: 3104000, breaks: twoBreaks.map(brk => ({...brk, gap: 1000}))}}
    ),
    breakInverse: still(valueY({inverse: true}), {yAxis: {position: 'right', inverse: false}}, {yAxis: {inverse: true}}),
    breakHorizontal: animated(
        {xAxis: {breaks: twoBreaks}, yAxis: category, series: [bar()]},
        {xAxis: {inverse: true, position: 'top'}}
    ),
    breakBoth: animated(
        both([{type: 'scatter', data: points}, {type: 'line', data: points, areaStyle: {}, smooth: true}]),
        {xAxis: {breaks: [{start: 20, end: 60, gap: 20}]}, yAxis: {breaks: [{start: 100, end: 900, gap: 10}]}}
    ),
    breakInterval: still(
        valueY({interval: 1000, breaks: [{start: 5000, end: 100000, gap: '3%'}, {start: 105000, end: 3100000, gap: '3%'}]}),
        {yAxis: {interval: null, minInterval: 5000}},
        {yAxis: {minInterval: null, maxInterval: 500, splitNumber: 3}},
        {yAxis: {maxInterval: null, splitNumber: 20}},
        {yAxis: {axisLabel: {customValues: [0, 3000, 50000, 101000, 3103000]}, axisTick: {customValues: [1000, 103000]}}}
    ),
    // ------------------------------------------------------------ The parts of the axis
    breakArea: still(
        valueY({breakArea: {
            itemStyle: {color: 'yellow', borderColor: 'red', borderWidth: 2, borderType: 'dashed', opacity: 0.8},
            zigzagAmplitude: 10, zigzagMinSpan: 10, zigzagMaxSpan: 10, zigzagZ: 5, expandOnClick: false
        }}),
        {yAxis: {breakArea: {zigzagAmplitude: 0, zigzagMinSpan: 0, zigzagMaxSpan: 0}}},
        {yAxis: {breakArea: {zigzagMinSpan: 30, zigzagMaxSpan: 10}}},
        {yAxis: {breakArea: {show: false}}}
    ),
    breakLine: still(
        valueY({axisLine: {show: true}, axisTick: {show: true}}),
        {yAxis: {axisLine: {symbol: ['none', 'arrow'], lineStyle: {width: 4}}}},
        {yAxis: {axisLine: {breakLine: false}}},
        {yAxis: {inverse: true, axisLine: {breakLine: true}}},
        {yAxis: {min: 7000, max: 3104000}}
    ),
    breakSplit: still(
        valueY({splitArea: {show: true}, minorTick: {show: true}, minorSplitLine: {show: true}, axisTick: {show: true}}),
        {yAxis: {splitLine: {showMinLine: false, lineStyle: {color: ['red', 'blue']}}, minorTick: {splitNumber: 3}}},
        {yAxis: {min: 1234, max: 3105678}}
    ),
    breakLabels: still(
        {...both([{type: 'scatter', data: points}]), grid: {left: 80, bottom: 80}},
        {xAxis: {breaks: [{start: 20, end: 60}]}},
        {xAxis: {axisLabel: {rotate: 45}}, yAxis: {axisLabel: {rotate: 30}}},
        {xAxis: {axisLabel: {rotate: 90}}, yAxis: {axisLabel: {rotate: 90}}},
        {xAxis: {inverse: true, axisLabel: {rotate: 0, fontSize: 30}}, yAxis: {inverse: true}},
        {xAxis: {breakLabelLayout: {moveOverlap: false}}, yAxis: {breakLabelLayout: {moveOverlap: true}}},
        {xAxis: {axisLabel: {hideOverlap: true, showMinLabel: true}, breakLabelLayout: {moveOverlap: 'auto'}}},
        {xAxis: {axisLabel: {inside: true}, name: 'amount of all', nameLocation: 'middle'}, yAxis: {name: 'height'}}
    ),
    breakLongLabels: still({
        xAxis: {breaks: [{start: 200, end: 300000}], axisLabel: {formatter: '{value} pieces'}}, yAxis: {}, series: [
            {type: 'scatter', data: [[100, 3], [190, 6], [300100, 4], [300350, 9]]}
        ]
    }),
    breakFormatter: still(
        valueY({axisLabel: {formatter: (value, index, extra) => (extra && extra.break
            ? `${extra.break.type} ${extra.break.start}-${extra.break.end}` : `${index}: ${value}`)}}),
        {yAxis: {axisLabel: {formatter: '{value} kg', color: (value, index) => (index % 2 ? 'red' : 'blue')}}}
    ),
    // ------------------------------------------------------------ Time and log axes
    breakTime: animated(intraday(), {xAxis: {breaks: [{...lunch[0], gap: '5%'}]}}),
    breakTimeFormatter: still(
        intraday({axisLabel: {formatter: (value, index, extra) => {
            const {time, level} = extra;
            const ends = extra.break ? `${extra.break.type}${extra.break.end - extra.break.start}` : '';
            return `${index}/${level}/${time.lowerTimeUnit}/${time.upperTimeUnit} ${ends}`;
        }, rotate: 60}, minorTick: {show: true}, splitLine: {show: true}}),
        {xAxis: {axisLabel: {formatter: {hour: '{bold|{HH}h}', minute: '{H}.{mm}', none: '?'}, rich: {bold: {fontWeight: 'bold'}}}}},
        {xAxis: {axisLabel: {formatter: '{HH}:{mm}'}}}
    ),
    breakDays: still(
        intraday(
            {breaks: [...nights(4, '1%'), ...lunch]},
            {series: [{type: 'line', symbol: 'none', data: trading(4)}], dataZoom: [{type: 'slider'}]}
        ),
        {dataZoom: [{start: 30, end: 60}]},
        {dataZoom: [{start: 24, end: 27}]},
        {dataZoom: [{start: 55, end: 56}]},
        {dataZoom: [{start: 0, end: 100}], xAxis: {splitNumber: 20}},
        {useUTC: false}
    ),
    breakMonths: still({
        useUTC: true,
        xAxis: {type: 'time', breaks: [
            {start: '2021-02-10', end: '2023-07-01', gap: '2%'}, {start: Date.UTC(2023, 7, 5), end: Date.UTC(2024, 0, 9), gap: 3e8}
        ]},
        yAxis: {}, series: [{type: 'scatter', data: [
            ['2021-01-01', 3], ['2021-02-01', 5], ['2023-07-10', 8], ['2023-08-01', 2], ['2024-01-20', 6], ['2024-03-01', 4]
        ]}]
    }),
    breakLog: still(
        valueY({type: 'log', breaks: [{start: 5000, end: 100000, gap: '10%'}]}, {series: [bar([15, 2032, 103010, 3154, 3106679, 4330, 104100])]}),
        {yAxis: {breaks: [{start: 50, end: 1000, gap: 100}, {start: 200000, end: 3000000, gap: '5%'}]}},
        {yAxis: {minorTick: {show: true}, minorSplitLine: {show: true}, axisLine: {show: true}}},
        {yAxis: {logBase: 2, breaks: [{start: 100, end: 1000}]}},
        {yAxis: {min: 20, max: 300, inverse: true}}
    ),
    breakSingleAxis: still(
        {singleAxis: {breaks: [{start: 20, end: 60, gap: '5%'}], bottom: 60, height: 100}, series: [
            {type: 'scatter', coordinateSystem: 'singleAxis', data: [3, 12, 19, 40, 63, 77, 90]}
        ]},
        {singleAxis: {inverse: true, splitArea: {show: true}, axisLine: {show: true}}},
        {singleAxis: {orient: 'vertical', width: 100, height: null, left: 100, bottom: 30}}
    ),
    // These do not support breaks
    breakUnsupported: still({
        polar: {radius: 80, center: ['25%', '50%']}, angleAxis: {breaks: [{start: 2, end: 5}]}, radiusAxis: {breaks: [{start: 2, end: 5}]},
        parallel: {left: '60%'}, parallelAxis: [{dim: 0, breaks: [{start: 2, end: 5}]}, {dim: 1}],
        series: [
            {type: 'line', coordinateSystem: 'polar', data: [[1, 2], [6, 7]]},
            {type: 'parallel', data: [[1, 5], [7, 8]]}
        ]
    }),
    breakCategory: still({xAxis: {...category, breaks: [{start: 1, end: 3}]}, yAxis: {}, series: [bar()]}),

    // ------------------------------------------------------------ Actions and events
    breakActions: {
        steps: [
            ['setOption', valueY()], ...frames(16, 1200),
            ['dispatchAction', {type: 'expandAxisBreak', yAxisIndex: 0, breaks: [{start: 5000, end: 100000}]}], ...frames(16, 200, 1200),
            ['dispatchAction', {type: 'toggleAxisBreak', yAxisIndex: 0, breaks: twoBreaks}], ...frames(16, 200, 1200),
            ['dispatchAction', {type: 'toggleAxisBreak', yAxisId: 'none', breaks: twoBreaks}], ...frames(16),
            ['dispatchAction', {type: 'collapseAxisBreak', yAxisIndex: 'all', breaks: [...twoBreaks, null, {start: 1, end: 2}]}],
            ...frames(16, 200, 1200),
            ['dispatchAction', {type: 'expandAxisBreak', breaks: twoBreaks}], ...frames(16),
            ['dispatchAction', {type: 'expandAxisBreak', yAxisIndex: 0}], ...frames(16)
        ]
    },
    breakActionsOfAxes: {
        steps: [
            ['setOption', {
                singleAxis: {id: 'one', breaks: [{start: 2, end: 6}], top: 300}, grid: {bottom: 150},
                xAxis: {name: 'x', breaks: [{start: 2, end: 6}]}, yAxis: {id: 'y', breaks: [{start: 3, end: 6}]},
                series: [{type: 'scatter', data: [[1, 2], [7, 8]]}, {type: 'scatter', coordinateSystem: 'singleAxis', data: [1, 7]}]
            }], ...frames(16, 1200),
            ['dispatchAction', {type: 'toggleAxisBreak', xAxisName: 'x', singleAxisId: 'one', breaks: [{start: 2, end: 6}]}],
            ...frames(16, 1200),
            ['dispatchAction', {type: 'expandAxisBreak', batch: [
                {yAxisId: 'y', breaks: [{start: 3, end: 6}]}, {xAxisIndex: 0, breaks: [{start: 2, end: 6}]}
            ]}], ...frames(16, 1200)
        ]
    },
    breakClick: {
        steps: [['setOption', valueY({breaks: [{start: 5000, end: 100000, gap: '10%'}, {start: 105000, end: 3100000, gap: '10%'}]})],
            ...frames(16, 1200), ...click(300, 255), ...frames(16, 300, 1200), ...click(200, 114), ...frames(16, 300, 1200)]
    },
    breakLabelClick: {
        steps: [['setOption', valueY({
            triggerEvent: true, breaks: [{start: 5000, end: 100000, gap: '10%'}, {start: 105000, end: 3100000, gap: '10%'}]
        })], ...frames(16, 1200), ...click(65, 243), ...frames(16, 300, 1200), ...click(65, 101), ...frames(16, 300, 1200), ...click(75, 320), ...frames(16)]
    },

    // ------------------------------------------------------------ With other parts of the chart
    breakDataZoom: {
        steps: [
            ['setOption', {...both([{type: 'scatter', data: points}]), dataZoom: [{type: 'inside'}, {type: 'slider', yAxisIndex: 0}]}],
            ...frames(16, 1200),
            ...[[10, 60], [50, 100], [30, 40]].flatMap(([start, end]) => [
                ['dispatchAction', {type: 'dataZoom', dataZoomIndex: 0, start, end}], ...frames(16, 1200)
            ]),
            ['dispatchAction', {type: 'dataZoom', dataZoomIndex: 1, startValue: 50, endValue: 950}], ...frames(16, 1200)
        ]
    },
    breakAlignTicks: still(
        {xAxis: category, yAxis: [{alignTicks: true}, {breaks: twoBreaks}, {alignTicks: true}], series: [
            bar([1, 2, 3, 4, 5, 6, 7]), bar(amounts, {yAxisIndex: 1}), bar([1, 20, 300, 4, 5, 6, 7], {yAxisIndex: 2})
        ]},
        {yAxis: [{breaks: [{start: 2, end: 3}], alignTicks: true}, {alignTicks: true, breaks: []}, {}]},
    ),
    breakContainLabel: still(
        valueY({axisLabel: {margin: 12}}, {grid: {containLabel: true, left: 5, right: 5, top: 5, bottom: 5}}),
        {xAxis: {position: 'top', axisLabel: {rotate: 40}}, yAxis: {position: 'right'}},
        {xAxis: {axisLabel: {inside: true}}, yAxis: {axisLabel: {show: false}}}
    ),
    breakTooltip: {
        steps: [
            ['setOption', {
                ...both([{type: 'line', data: points}]), tooltip: {trigger: 'axis', axisPointer: {type: 'cross'}}
            }], ...frames(16, 1200),
            ...mouse([150, 100], [260, 200], [285, 210], [310, 160], [450, 90])
        ]
    },
    breakMarkers: still({...both([{
        type: 'scatter', data: points, markLine: {data: [{xAxis: 40}, {yAxis: 500}, {type: 'average'}]},
        markArea: {data: [[{xAxis: 15}, {xAxis: 65}], [{yAxis: 50}, {yAxis: 300}]]}, markPoint: {data: [{type: 'max'}, {coord: [30, 500]}]}
    }])}),
    breakTimeBars: still(
        intraday({}, {series: [bar(trading(1, 20)), bar(trading(1, 20))], yAxis: {}}),
        intraday({breaks: [...nights(2, '1%'), ...lunch]}, {series: [bar(trading(2, 30)), bar(trading(2, 30))], yAxis: {}})
    ),
    breakStack: animated(
        valueY({}, {series: [1, 2, 3].map(i => bar(amounts.map(value => value / i), {stack: 'all', label: {show: i === 3}}))}),
        {series: [bar([1, 2, 3, 4, 5, 6, 7])]}
    ),
    breakLineClip: still(
        {xAxis: {min: 10, max: 70, breaks: [{start: 20, end: 60, gap: 3}]}, yAxis: {max: 960, breaks: [{start: 100, end: 900, gap: 30}]},
            series: [{type: 'line', data: points, areaStyle: {}, step: 'middle'}, {type: 'scatter', data: points, clip: false}]},
        {series: [{clip: false, step: false}, {large: true, largeThreshold: 1}]}
    ),
    breakSampling: still(intraday({}, {series: ['lttb', 'max', 'average'].map(sampling => ({
        type: 'line', symbol: 'none', sampling, data: trading(8, 1).map(([, value], i) => [open + i * 1e4, value])
    }))})),
    breakCustom: still({...both([{type: 'custom', data: points, renderItem: (params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        const [width, height] = api.size([10, 100], [api.value(0), api.value(1)]);
        return {type: 'rect', shape: {x: x - width / 2, y: y - height / 2, width, height}, style: {fill: 'none', stroke: 'red'}};
    }}])}),
    breakCandlestick: still({
        xAxis: category, yAxis: {scale: true, breaks: [{start: 40, end: 900, gap: '4%'}]},
        series: [{type: 'candlestick', data: [[20, 34, 10, 38], [34, 910, 30, 920], [910, 905, 902, 950], [905, 30, 22, 960]]}]
    }),
    breakTwoGrids: animated(
        {grid: [{right: '55%'}, {left: '55%'}], xAxis: [{...category}, {gridIndex: 1, breaks: [{start: 2, end: 5}]}],
            yAxis: [{breaks: twoBreaks}, {gridIndex: 1}],
            series: [bar(), {type: 'scatter', xAxisIndex: 1, yAxisIndex: 1, data: [[1, 1], [6, 5], [3, 2]]}]},
        {yAxis: [{breaks: [twoBreaks[0]]}, {breaks: [{start: 1.5, end: 4, gap: 0.5}]}]}
    )
};
