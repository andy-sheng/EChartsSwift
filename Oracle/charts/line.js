'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const basic = {xAxis: category, yAxis: {type: 'value'}};
const line = (data, option) => ({type: 'line', data, ...option});
const values = [150, 230, 224, 218, 135, 147, 260];
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const wave = (n, k) => Array.from({length: n}, (_, i) => [i, Math.round(1000 * Math.sin(i / k) + 300 * Math.cos(i * 7))]);

module.exports = {
    lineBasic: animated({...basic, series: [line(values)]}),
    lineStill: still({...basic, series: [line(values)]}),
    lineStyles: still({
        ...basic,
        series: [
            line(values, {
                smooth: true, areaStyle: {opacity: 0.3}, symbol: 'rect', symbolSize: 12, name: 'A',
                lineStyle: {color: 'red', width: 4, type: 'dashed'}, itemStyle: {borderColor: 'blue', borderWidth: 2}
            }),
            line([50, null, 30, '-', 80, 20, 10], {connectNulls: true, areaStyle: {}, smooth: 0.3, smoothMonotone: 'x'}),
            line([50, null, 30, 10, NaN, 20, 10], {symbol: 'none', step: 'middle'}),
            line([15, 25, {value: 30, symbol: 'pin', symbolSize: 40, itemStyle: {color: 'green'}, label: {show: true}},
                10, 12, 20, 10], {symbol: 'emptyDiamond', symbolSize: 10, step: 'end', areaStyle: {origin: 'start'}})
        ]
    }),
    lineStack: animated(
        {...basic, series: [100, 50, 20].map((v, i) => line(values.map(x => x + v * i),
            {stack: 'total', areaStyle: {}, name: 's' + i, smooth: i === 1}))},
        {series: [100, 50, 20].map((v, i) => ({name: 's' + i, data: values.map(x => 300 - x + v * i)}))}
    ),
    lineLabels: animated(
        {...basic, series: [
            line(values, {label: {show: true, position: 'bottom', formatter: '{b}: {c}'}, name: 'one'}),
            line(values.map(v => 300 - v), {endLabel: {show: true, formatter: '{a} {c}'}, name: 'two'})
        ]},
        {series: [{name: 'one', data: [1, 2, 3, 4, 5, 6, 7]}, {name: 'two', data: [100, 200, 100, 200, 100, 200, 100]}]}
    ),
    lineUpdate: animated(
        {...basic, series: [line(values, {areaStyle: {}})]},
        {xAxis: {data: days.slice(0, 5)}, series: [{data: values.slice(0, 5).reverse()}]},
        {xAxis: {data: days}, series: [{data: values, areaStyle: null, step: 'start'}]},
        {series: [{data: values.map(v => v / 2)}]}
    ),
    lineTime: still({
        xAxis: {type: 'time'}, yAxis: {type: 'value', scale: true},
        series: [line(Array.from({length: 40}, (_, i) => [Date.UTC(2023, 0, 1 + i * 3), 50 + i * i % 17]),
            {showSymbol: false, areaStyle: {}})]
    }),
    lineLog: still({
        xAxis: {type: 'value'}, yAxis: {type: 'log'},
        series: [line([[1, 1], [2, 3], [3, 0], [4, 81], [5, 243], [6, 6561]])]
    }),
    lineVertical: animated(
        {yAxis: {...category, boundaryGap: false}, xAxis: {type: 'value'}, series: [line(values, {areaStyle: {}, smooth: true})]}
    ),
    lineInverse: animated({
        xAxis: {...category, inverse: true}, yAxis: {inverse: true}, series: [line(values, {endLabel: {show: true}, step: true})]
    }),
    lineManySymbols: still({
        xAxis: {type: 'category', data: Array.from({length: 200}, (_, i) => 'item ' + i)}, yAxis: {},
        series: [line(wave(200, 20).map(p => p[1])), line(wave(200, 9).map(p => p[1]), {showAllSymbol: true, clip: false})]
    }),
    lineSampling: still({
        xAxis: {type: 'value'}, yAxis: {},
        series: ['lttb', 'average', 'max', 'min', 'sum', 'minmax'].map(sampling => line(wave(5000, 200), {sampling}))
    }),
    lineClip: still({
        xAxis: {type: 'value', min: 2, max: 8}, yAxis: {max: 500, min: -500},
        series: [line(wave(12, 2)), line(wave(12, 3), {clip: false})]
    }),
    lineDataset: still({
        dataset: {source: [['product', '2015', '2016', '2017'], ['Matcha', 43.3, 85.8, 93.7], ['Milk', 83.1, 73.4, 55.1],
            ['Cheese', 86.4, 65.2, 82.5], ['Walnut', 72.4, 53.9, 39.1]]},
        xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'line'}, {type: 'line'}, {type: 'line', seriesLayoutBy: 'row'}]
    }),
    lineActions: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [line(values, {name: 'a', emphasis: {focus: 'series'}}),
                line(values.map(v => v / 2), {name: 'b', showSymbol: false, areaStyle: {}, select: {itemStyle: {color: 'red'}},
                    selectedMode: 'multiple'})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 1, dataIndex: 3}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 1, dataIndex: 3}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 4}], ['frame', 16],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    lineLayout: animated({
        ...basic,
        series: [
            line(values, {label: {show: true}, labelLayout: {moveOverlap: 'shiftY', hideOverlap: true}}),
            line(values.map(v => v + 5), {label: {show: true}, labelLayout: {dx: 10, rotate: 30, fontSize: 20}}),
            line(values.map(v => v - 40), {label: {show: true}, labelLine: {show: true, smooth: true},
                labelLayout: {y: 100, align: 'center'}})
        ]
    })
};
