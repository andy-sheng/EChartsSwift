'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const basic = {xAxis: category, yAxis: {type: 'value', scale: true}};
const candle = (data, option) => ({type: 'candlestick', data, ...option});

// [open, close, lowest, highest]
const week = [
    [20, 34, 10, 38],
    [40, 35, 30, 50],
    [31, 38, 33, 44],
    [38, 15, 5, 42],
    [15, 20, 12, 28],
    [20, 20, 16, 27],
    [26, 32, 24, 34]
];

module.exports = {
    candleBasic: {
        steps: [
            ['setOption', {...basic, series: [candle(week)]}],
            ['frame', 16], ['frame', 150], ['frame', 310], ['frame', 500]
        ]
    },
    candleStyles: {
        steps: [
            ['setOption', {animation: false, ...basic, legend: {},
                series: [candle(week.concat([[32, 32, 28, 36]]), {
                    name: 'k',
                    barWidth: '60%',
                    itemStyle: {
                        color: '#ec0000', color0: '#00da3c',
                        borderColor: '#8A0000', borderColor0: '#008F28', borderColorDoji: '#0000ff',
                        borderWidth: 2, opacity: 0.9
                    },
                    emphasis: {itemStyle: {borderWidth: 3}}
                })]}],
            ['frame', 16],
            ['setOption', {series: [{barWidth: null, barMaxWidth: 12, barMinWidth: 4}]}],
            ['frame', 16]
        ]
    },
    candleDoji: {
        steps: [
            // Doji without borderColorDoji: the sign comes from the close of the previous record,
            // and the first record is positive.
            ['setOption', {animation: false, ...basic,
                series: [candle([
                    [20, 20, 16, 27],
                    [20, 34, 10, 38],
                    [34, 34, 30, 40],
                    [40, 30, 28, 44],
                    [30, 30, 26, 36],
                    [30, 30, 26, 36],
                    [30, 36, 28, 38]
                ])]}],
            ['frame', 16],
            // With borderColorDoji the same data gets the doji border color instead.
            ['setOption', {series: [{itemStyle: {borderColorDoji: '#ffaa00'}}]}],
            ['frame', 16]
        ]
    },
    candleHorizontal: {
        steps: [
            ['setOption', {xAxis: {type: 'value', scale: true}, yAxis: category,
                series: [candle(week)]}],
            ['frame', 16], ['frame', 150], ['frame', 500]
        ]
    },
    candleLayout: {
        steps: [
            // Both axes are value axes: `layout` has to be specified and nothing is prepended to the data.
            ['setOption', {animation: false, xAxis: {type: 'value', scale: true}, yAxis: {type: 'value', scale: true},
                series: [candle([
                    [1, 20, 34, 10, 38],
                    [2, 40, 35, 30, 50],
                    [4, 31, 38, 33, 44],
                    [7, 38, 15, 5, 42]
                ], {layout: 'horizontal', encode: {x: 0, y: [1, 2, 3, 4]}, barWidth: 10})]}],
            ['frame', 16],
            ['setOption', {xAxis: {type: 'value', scale: true}, yAxis: {type: 'value', scale: true},
                series: [candle([
                    [1, 20, 34, 10, 38],
                    [2, 40, 35, 30, 50],
                    [4, 31, 38, 33, 44],
                    [7, 38, 15, 5, 42]
                ], {layout: 'vertical', encode: {y: 0, x: [1, 2, 3, 4]}, barWidth: 10})]}, {notMerge: true}],
            ['frame', 16]
        ]
    },
    candleUpdate: {
        steps: [
            ['setOption', {...basic, series: [candle(week)]}],
            ['frame', 16], ['frame', 400],
            // Update the values: the boxes animate to the new shape.
            ['setOption', {series: [{data: week.map(([o, c, l, h]) => [o + 6, c - 4, l - 2, h + 3])}]}],
            ['frame', 16], ['frame', 150], ['frame', 400],
            // Remove, add and empty items.
            ['setOption', {xAxis: {data: days.concat(['Mon2'])},
                series: [{data: week.slice(0, 3).concat([[NaN, NaN, NaN, NaN], '-', [26, 32, 24, 34], [30, 26, 22, 33], [26, 30, 25, 31]])}]}],
            ['frame', 16], ['frame', 400],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    candleClip: {
        steps: [
            // The y extent cuts into some boxes: those get a clip path, fully outside ones are dropped.
            ['setOption', {animation: false, xAxis: {...category, boundaryGap: false},
                yAxis: {type: 'value', min: 14, max: 40},
                series: [candle(week, {barWidth: 10})]}],
            ['frame', 16],
            ['setOption', {series: [{clip: false}]}],
            ['frame', 16]
        ]
    },
    candleLarge: {
        steps: [
            ['setOption', {animation: false,
                xAxis: {type: 'category', data: Array.from({length: 24}, (_, i) => 'd' + i)},
                yAxis: {type: 'value', scale: true},
                series: [candle(Array.from({length: 24}, (_, i) => {
                    if (i === 7) {
                        return [NaN, NaN, NaN, NaN];
                    }
                    const base = 20 + 8 * Math.sin(i);
                    const open = Math.round(base * 10) / 10;
                    const close = i % 5 === 0 ? open : Math.round((base + (i % 2 ? 6 : -6)) * 10) / 10;
                    return [open, close, Math.round((base - 8) * 10) / 10, Math.round((base + 9) * 10) / 10];
                }), {largeThreshold: 10, itemStyle: {borderColorDoji: '#0000ff'}})]}],
            ['frame', 16],
            ['resize', 400, 300], ['frame', 16],
            // Below the threshold the series switches back to normal boxes.
            ['setOption', {series: [{data: week}]}],
            ['frame', 16]
        ]
    },
    candleLargeClip: {
        steps: [
            ['setOption', {animation: false,
                xAxis: {type: 'category', data: Array.from({length: 12}, (_, i) => 'd' + i)},
                yAxis: {type: 'value', min: 14, max: 36},
                series: [candle(Array.from({length: 12}, (_, i) => {
                    const open = 16 + 2 * i;
                    return [open, open - 6, open - 10, open + 4];
                }), {largeThreshold: 5})]}],
            ['frame', 16],
            ['setOption', {series: [{clip: false}]}],
            ['frame', 16]
        ]
    },
    candleK: {
        steps: [
            // The preprocessor translates series type 'k'.
            ['setOption', {animation: false, ...basic, series: [{type: 'k', data: week}]}],
            ['frame', 16]
        ]
    },
    candleDataset: {
        steps: [
            ['setOption', {animation: false,
                dataset: {source: week.map((item, i) => [days[i]].concat(item))},
                xAxis: {type: 'category'}, yAxis: {type: 'value', scale: true},
                series: [candle(undefined, {encode: {x: 0, y: [1, 2, 3, 4]}})]}],
            ['frame', 16]
        ]
    },
    candleSimpleBox: {
        steps: [
            // Many thin candles: candleWidth <= 1.3 draws only the vertical line.
            ['setOption', {animation: false,
                xAxis: {type: 'category', data: Array.from({length: 240}, (_, i) => 'c' + i)},
                yAxis: {type: 'value', scale: true},
                series: [candle(Array.from({length: 240}, (_, i) => {
                    const open = 20 + 10 * Math.sin(i / 10);
                    return [open, open + (i % 2 ? 3 : -3), open - 5, open + 6];
                }), {large: false})]}],
            ['frame', 16]
        ]
    },
    candleActions: {
        steps: [
            ['setOption', {animation: false, ...basic,
                series: [candle(week, {
                    selectedMode: 'single',
                    emphasis: {focus: 'series', itemStyle: {color: '#ffdd00', borderColor: '#aa8800'}},
                    blur: {itemStyle: {opacity: 0.3}},
                    select: {itemStyle: {borderColor: '#000000', borderWidth: 3}}
                })]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 3}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 3}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 1}], ['frame', 16],
            ['dispatchAction', {type: 'unselect', seriesIndex: 0, dataIndex: 1}], ['frame', 16]
        ]
    },
    candleTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, ...basic, series: [
                candle(week, {name: 'prices'}),
                candle(week.map(([a, b, c, d], i) => ({name: 'n' + i, value: i === 1 ? [a, b, null, '-'] : [a / 3, b, c, d]})),
                    {dimensions: ['date', 'begin', {name: 'finish', displayName: 'the end'}, null, 'top']}),
                candle(week.map((item, i) => [i, ...item, i * 1000]), {encode: {x: 0, y: [1, 2, 3, 4], tooltip: [5, 2]}})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 5}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 1}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 2, dataIndex: 3}], ['frame', 16], ['frame', 200],
            ['setOption', {tooltip: {trigger: 'axis'}}], ['frame', 16],
            ['mouse', 'mousemove', 220, 200], ['frame', 16], ['frame', 200]
        ]
    }
};
