'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const basic = {xAxis: category, yAxis: {type: 'value'}};
const scatter = (data, option) => ({type: 'scatter', data, ...option});
const values = [150, 230, 224, 218, 135, 147, 260];
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const wave = (n, k) => Array.from({length: n}, (_, i) => [i, Math.round(1000 * Math.sin(i / k) + 300 * Math.cos(i * 7))]);

module.exports = {
    scatterBasic: animated({...basic, series: [scatter(values)]}),
    scatterStyles: still({
        xAxis: {type: 'value'}, yAxis: {type: 'value'},
        series: [
            scatter(wave(9, 2), {symbol: 'rect', symbolSize: [16, 8], symbolRotate: 30, itemStyle: {color: 'red', opacity: 0.5}}),
            scatter(wave(9, 3), {symbol: 'triangle', symbolSize: p => 6 + p[0] * 2, symbolOffset: ['50%', 10],
                itemStyle: {borderColor: 'blue', borderWidth: 2, shadowBlur: 4, shadowColor: 'gray'}}),
            scatter(wave(9, 4), {symbol: 'path://M0,0L10,0L5,10Z', symbolSize: 14, label: {show: true, position: 'top'}}),
            scatter([[1, 100], {value: [2, 300], symbol: 'pin', symbolSize: 30, itemStyle: {color: 'green'}},
                [3, -200], [4, 0]], {symbol: 'emptyDiamond', symbolSize: 12, symbolRotate: p => p[0] * 45})
        ]
    }),
    scatterUpdate: animated(
        {...basic, series: [scatter(values, {name: 'a'})]},
        {xAxis: {data: days.slice(2)}, series: [{data: values.slice(2).reverse()}]},
        {series: [{data: [10, NaN, 30, null, 500, '-', 70], symbolSize: 14}]},
        {series: [{data: []}]}
    ),
    scatterClip: animated({
        xAxis: {type: 'value', min: 2, max: 8}, yAxis: {max: 500, min: -500},
        series: [scatter(wave(12, 2)), scatter(wave(12, 3), {clip: false, symbolSize: 16})]
    }),
    scatterTimeLog: still({
        xAxis: {type: 'time'}, yAxis: {type: 'log'},
        series: [scatter(Array.from({length: 20}, (_, i) => [Date.UTC(2023, 0, 1 + i * 5), 2 ** (i % 9 + 1)]))]
    }),
    scatterDataset: still({
        dataset: {source: [['product', '2015', '2016'], ['Matcha', 43.3, 85.8], ['Milk', 83.1, 73.4],
            ['Cheese', 86.4, 65.2], ['Walnut', 72.4, 53.9]]},
        xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'scatter'}, {type: 'scatter', encode: {x: 'product', y: '2016'}}]
    }),
    scatterActions: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                scatter(values, {name: 'a', emphasis: {focus: 'series', scale: 2}}),
                scatter(values.map(v => v / 2), {name: 'b', select: {itemStyle: {color: 'red'}}, selectedMode: 'multiple'})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 1, dataIndex: 4}], ['frame', 16],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    scatterMouse: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                scatter(values, {name: 'a', emphasis: {focus: 'series', scale: 2}}),
                scatter(values.map(v => v / 2), {name: 'b'})
            ]}],
            ['frame', 16],
            ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 400],
            ['mouse', 'mouseout', 10, 10], ['frame', 16], ['frame', 400]
        ]
    },
    scatterLarge: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value'}, yAxis: {},
                series: [scatter(wave(2500, 60), {large: true, itemStyle: {color: 'green', shadowBlur: 3, shadowColor: 'red'}}),
                    scatter(wave(2500, 31).map(p => [p[0], p[1] - 1500]), {large: true, symbol: 'rect', symbolSize: 3})]}],
            ['frame', 16],
            // Below the threshold the series leaves large mode
            ['setOption', {series: [{data: wave(100, 10)}, {largeThreshold: 5000}]}], ['frame', 16],
            ['resize', 500, 300], ['frame', 16]
        ]
    },
    scatterLargeMouse: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value'}, yAxis: {},
                series: [scatter(wave(2500, 60), {large: true, symbolSize: 8})]}],
            ['frame', 16],
            // Hover finds the data index in the one large path
            ['mouse', 'mousemove', 300, 100], ['frame', 16],
            ['mouse', 'mousemove', 300, 395], ['frame', 16],
            ['mouse', 'mouseout', 0, 0], ['frame', 16]
        ]
    },
    scatterLargeClip: still({
        xAxis: {type: 'value', min: 500, max: 2000}, yAxis: {min: -800, max: 800},
        series: [scatter(wave(2200, 47), {large: true}), scatter(wave(2200, 83), {large: true, clip: false})]
    }),
    scatterJitter: still({
        xAxis: {...category, jitter: 30, jitterOverlap: false}, yAxis: {},
        series: [scatter([['Mon', 10], ['Mon', 10], ['Mon', 12], ['Tue', 20], ['Tue', 20], ['Tue', 20], ['Wed', 5]],
            {symbolSize: 10})]
    }),
    scatterJitterHorizontal: still({
        yAxis: {...category, jitter: 40, jitterOverlap: false, jitterMargin: 4}, xAxis: {},
        series: [scatter([[10, 'Mon'], [10, 'Mon'], [30, 'Tue'], [30, 'Tue'], [30.5, 'Tue']], {symbolSize: [8, 8]}),
            scatter([[10, 'Mon'], [50, 'Wed']], {symbolSize: 6})]
    }),
    // Without an own threshold a large series has 10000, whatever the chart has. Above it the series gets its own zlevel.
    scatterLargeThreshold: still({
        progressiveThreshold: 20, xAxis: {type: 'value'}, yAxis: {},
        series: [
            scatter(wave(40, 6), {large: true, largeThreshold: 10}),
            scatter(wave(40, 9), {large: true, largeThreshold: 10, progressive: 0, progressiveThreshold: 30}),
            scatter(wave(40, 12), {progressive: 0})
        ]
    }),
    scatterTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, xAxis: {type: 'value', name: 'length'}, yAxis: {}, series: [
                scatter([[1, 2.5, 30], {value: [2, 1234567, 4], name: 'named'}, [3, null, 5], {value: [4, 5, 6], itemStyle: {color: 'red'}}],
                    {name: 'three', dimensions: ['a', {name: 'b', displayName: 'the b'}, 'c'], encode: {x: 'a', y: 'b'}}),
                scatter([[1, 2, 'text'], [2, 3, '<b>']], {encode: {tooltip: [2, 0], itemName: 2}}),
                scatter([[1.5, 9]], {tooltip: {valueFormatter: value => value + ' m'}})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 3}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 1}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 2, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['setOption', {tooltip: {trigger: 'axis'}}], ['frame', 16],
            ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 200]
        ]
    }
};
