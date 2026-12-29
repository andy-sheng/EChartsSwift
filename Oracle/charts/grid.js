'use strict';
// Cartesian axes without charts

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const contained = {containLabel: true, left: 10, right: 10, top: 10, bottom: 10, show: true};
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});

module.exports = {
    fractionsOfAMillisecond: still({
        useUTC: true, xAxis: {type: 'time', axisLabel: {formatter: '{ss} {SSS}', hideOverlap: false, showMinLabel: true, showMaxLabel: true}},
        yAxis: [{type: 'time', axisLabel: {formatter: '{ss} {SSS}', showMinLabel: true, showMaxLabel: true}}],
        series: [{type: 'line', data: [[1577836800000.6, -3.6], [1577836804000.7, 4.3]]}]
    }),
    customValuesThatAreNoArray: still({
        xAxis: {min: 0, max: 10, axisLabel: {customValues: '135'}, axisTick: {customValues: '24'}},
        yAxis: {min: 0, max: 10, axisLabel: {customValues: {a: 2, b: 7}}}
    }),
    category: still({xAxis: {type: 'category', data: days}, yAxis: {type: 'value', min: 0, max: 100}}),
    names: still({
        xAxis: {type: 'category', data: days, name: 'Day', nameLocation: 'middle', nameGap: 25, axisTick: {alignWithLabel: true}},
        yAxis: {type: 'value', min: -50, max: 100, name: 'Amount', splitArea: {show: true}, minorTick: {show: true},
            minorSplitLine: {show: true}}
    }),
    horizontal: still({
        grid: {left: 80, top: 20, right: 40, bottom: 40},
        yAxis: {type: 'category', data: days, inverse: true, axisLabel: {formatter: '{value} day', color: 'red', fontSize: 14}},
        xAxis: {type: 'value', min: 0, max: 5000, position: 'top', axisLabel: {rotate: 45}}
    }),
    twoAxes: still({
        grid: {containLabel: true, left: 10, right: 10, top: 40, bottom: 10, show: true, backgroundColor: '#eee'},
        xAxis: {type: 'category', data: days, boundaryGap: false, axisLine: {symbol: ['none', 'arrow']}},
        yAxis: [
            {type: 'value', min: 0, max: 100, name: 'left'},
            {type: 'value', min: 0, max: 2500, name: 'right', axisLine: {show: true}, splitLine: {show: false}}
        ]
    }),
    time: still({
        xAxis: {type: 'time', min: Date.UTC(2023, 0, 5), max: Date.UTC(2023, 3, 10)},
        yAxis: {type: 'log', min: 1, max: 100000}
    }),
    timeFormatter: still({
        xAxis: {
            type: 'time', min: Date.UTC(2023, 0, 5), max: Date.UTC(2023, 3, 10),
            axisLabel: {formatter: (value, index, {level, time}) => `${index}/${level}/${time.lowerTimeUnit}`}
        },
        yAxis: {min: 0, max: 100}
    }),
    twoGrids: still({
        grid: [{left: 40, right: '55%'}, {left: '55%', right: 20}],
        xAxis: [{type: 'category', data: days, gridIndex: 0}, {type: 'value', min: 0, max: 1, gridIndex: 1}],
        yAxis: [{min: 0, max: 10, gridIndex: 0}, {type: 'category', data: ['a', 'b', 'c'], gridIndex: 1}]
    }),
    containLabel: still({
        grid: contained,
        xAxis: {type: 'category', data: days, position: 'top', name: 'Day', axisLabel: {rotate: 30, margin: 12}},
        yAxis: {type: 'value', min: 0, max: 1e6, position: 'right', name: 'Amount', axisLabel: {fontSize: 16}}
    }),
    // One label of two is measured, and not only the shown ones.
    containLabelMany: still({
        grid: contained,
        xAxis: {type: 'value', min: 0, max: 1},
        yAxis: {type: 'category', data: Array.from({length: 75}, (_, i) => 'x'.repeat(i % 9) + i)}
    }),
    containLabelZoomed: still({
        grid: contained,
        xAxis: {type: 'category', data: ['a', 'b', 'c', 'a long one'], min: 1, max: 3, axisLabel: {rotate: -90}},
        yAxis: {type: 'time', min: Date.UTC(2023, 0, 5), max: Date.UTC(2023, 3, 10)}
    }),
    // Without a label there is nothing to contain.
    containLabelNone: still({
        grid: contained,
        xAxis: [{type: 'value', min: 0, max: 5, axisLabel: {inside: true}}, {type: 'value', min: 0, max: 5, axisLabel: {show: false}}],
        yAxis: [{type: 'category', data: []}, {type: 'log', min: 1, max: 1e5}]
    }),
    containLabelNames: still({
        grid: contained,
        xAxis: {type: 'category', data: days, name: 'the days of the week', nameLocation: 'middle'},
        yAxis: {type: 'value', min: 0, max: 1e6, name: 'the amount', nameLocation: 'middle', axisLabel: {formatter: '{value} €'}}
    }),
    // A formatter can hide all labels.
    labelsWithoutText: still({
        grid: contained,
        xAxis: [
            {type: 'time', min: 0, max: 5000, axisLabel: {formatter: () => undefined}},
            {type: 'value', min: 0, max: 5, axisLabel: {formatter: () => ''}}
        ],
        yAxis: [{type: 'category', data: days, axisLabel: {formatter: () => null}}, {type: 'log', min: 1, max: 1e5, axisLabel: {formatter: () => ''}}]
    }),
    labelsWithoutTextOutside: still({
        xAxis: {type: 'time', min: 0, max: 5000, axisLabel: {formatter: () => undefined}},
        yAxis: {type: 'value', min: 0, max: 5, axisLabel: {formatter: () => ''}}
    }),
    containLabelUpdates: {
        steps: [
            ['setOption', {
                grid: contained, xAxis: {type: 'category', data: days}, yAxis: {type: 'value'},
                series: [{type: 'bar', data: days.map((_, i) => i * 3)}, {type: 'line', data: days.map((_, i) => i * i)}]
            }],
            ['frame', 16], ['frame', 1500],
            ['setOption', {series: [{data: days.map((_, i) => i * 30000)}]}], ['frame', 16], ['frame', 300], ['frame', 1500],
            ['setOption', {grid: {containLabel: false}}], ['frame', 16], ['frame', 1500],
            ['setOption', {grid: {containLabel: true, left: '10%'}}], ['resize', 300, 200], ['frame', 16], ['frame', 1500]
        ]
    }
};
