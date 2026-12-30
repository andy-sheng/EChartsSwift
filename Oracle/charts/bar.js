'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const basic = {xAxis: category, yAxis: {type: 'value'}};
const horizontal = {yAxis: category, xAxis: {type: 'value'}};
const bar = (data, option) => ({type: 'bar', data, ...option});
const values = [120, 200, 150, 80, 70, 110, 130];
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const wave = (n, k) => Array.from({length: n}, (_, i) => Math.round(1000 * Math.sin(i / k) + 300 * Math.cos(i * 7)));

module.exports = {
    barBasic: animated({...basic, series: [bar(values)]}),
    barHorizontal: animated({...horizontal, series: [bar(values), bar(values.map(v => -v))]}),
    barStyles: still({
        ...basic,
        series: [
            bar(values, {itemStyle: {borderRadius: [10, 5, 0, 0], borderColor: 'red', borderWidth: 3}, showBackground: true}),
            bar(values.map(v => 100 - v), {
                barWidth: 10, showBackground: true, backgroundStyle: {color: '#eee', borderRadius: 4, shadowBlur: 2},
                itemStyle: {color: p => ['red', 'green', 'blue'][p.dataIndex % 3], shadowColor: 'gray', shadowBlur: 5}
            }),
            bar([10, {value: 40, itemStyle: {color: 'pink', opacity: 0.4}, cursor: 'help'}, null, '-', 0, NaN, -20],
                {barMinHeight: 6, barMaxWidth: '10%', cursor: 'move'})
        ]
    }),
    barStack: animated(
        {...basic, series: [
            bar(values, {stack: 'a', name: 'a'}), bar(values.map(v => 200 - v), {stack: 'a', name: 'b', barGap: '5%'}),
            bar(values.map(v => 20 - v), {stack: 'b', name: 'c', barCategoryGap: '30%'}), bar(values, {name: 'd', barWidth: '12%'})
        ]},
        {series: [{name: 'a', data: values.map(v => v / 2)}, {name: 'c', data: values, stack: 'a'}]}
    ),
    barLabels: animated(
        {...basic, series: [
            bar(values, {label: {show: true, position: 'top', valueAnimation: true}}),
            bar(values.map(v => 100 - v), {label: {show: true, position: 'outside', formatter: '{a}|{b}|{c}'}, name: 'x'}),
            bar(values, {label: {show: true, position: 'inside', rotate: 90, fontSize: 16}}),
            bar([1, 0, 2, 0, 3, 0, 4], {label: {show: true, position: 'insideBottomLeft', color: 'inherit'}})
        ]},
        {series: [{data: values.map(v => v * 1.5)}, {data: values}, {data: [0, 0, 0, 0, 0, 0, 0]}]}
    ),
    barLabelsHorizontal: still({
        yAxis: {...category, inverse: true}, xAxis: {inverse: true},
        series: [bar([5, 0, -5, 10, 0, 3, 1], {label: {show: true, position: 'outside'}}),
            bar(values, {label: {show: true, position: 'right', distance: 10}})]
    }),
    barUpdate: animated(
        {...basic, series: [bar(values, {showBackground: true})]},
        {xAxis: {data: days.slice(2)}, series: [{data: values.slice(2).reverse()}]},
        {xAxis: {data: days}, series: [{data: [1, NaN, 3, 4, 500, null, 7], showBackground: false}]},
        {yAxis: {max: 100, min: 2}},
        {series: [{data: []}]}
    ),
    barTime: still({
        xAxis: {type: 'time'}, yAxis: {},
        series: [bar(Array.from({length: 12}, (_, i) => [Date.UTC(2023, i, 1), 50 + i * i % 17])),
            bar(Array.from({length: 12}, (_, i) => [Date.UTC(2023, i, 1), 60 - i]))]
    }),
    barValue: still({
        xAxis: {type: 'value'}, yAxis: {startValue: 20},
        series: [bar([[1, 10], [2, 30], [4, 25], [4.5, 40]])]
    }),
    barLog: still({xAxis: category, yAxis: {type: 'log'}, series: [bar([1, 10, 100, 1000, 5, 50, 500])]}),
    barClip: animated({
        xAxis: {...category, min: 1, max: 4}, yAxis: {min: 50, max: 150},
        series: [bar(values, {label: {show: true}}), bar(values.map(v => -v)), bar(values, {clip: false})]
    }),
    barLarge: still({
        xAxis: {type: 'category', data: Array.from({length: 2000}, (_, i) => 'item ' + i)}, yAxis: {},
        series: [bar(wave(2000, 90), {large: true, showBackground: true, itemStyle: {color: 'green', borderColor: 'red'}})]
    }),
    barLargeHorizontal: still({
        yAxis: {type: 'category', data: Array.from({length: 500}, (_, i) => 'item ' + i)}, xAxis: {},
        series: [bar(wave(500, 90), {large: true}), bar(wave(500, 40), {large: true, largeThreshold: 1000})]
    }),
    barSampling: still({
        xAxis: {type: 'category', data: Array.from({length: 5000}, (_, i) => 'item ' + i)}, yAxis: {},
        series: [bar(wave(5000, 200), {sampling: 'average'})]
    }),
    barActions: {
        steps: [
            ['setOption', {animation: false, ...basic, series: [
                bar(values, {name: 'a', emphasis: {focus: 'series', itemStyle: {color: 'red'}, label: {show: true}}}),
                bar(values.map(v => v / 2), {name: 'b', select: {itemStyle: {color: 'red'}}, selectedMode: 'multiple'})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesName: 'b'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 1, dataIndex: [1, 4]}], ['frame', 16],
            ['dispatchAction', {type: 'toggleSelect', seriesIndex: 1, dataIndex: 1}], ['frame', 16],
            ['mouse', 'mousemove', 200, 300], ['frame', 16], ['frame', 400],
            ['mouse', 'click', 200, 300], ['frame', 16],
            ['mouse', 'mousemove', 5, 5], ['frame', 16], ['frame', 400],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    barRace: {
        steps: [
            ['setOption', {
                xAxis: {max: 'dataMax'},
                yAxis: {type: 'category', data: ['A', 'B', 'C', 'D', 'E'], inverse: true, animationDuration: 300,
                    animationDurationUpdate: 300, max: 2},
                series: [bar([50, 180, 30, 90, 120], {realtimeSort: true, label: {show: true, position: 'right', valueAnimation: true}})],
                animationDuration: 0, animationDurationUpdate: 3000, animationEasing: 'linear', animationEasingUpdate: 'linear'
            }],
            ...[16, 400].map(ms => ['frame', ms]),
            ['setOption', {series: [{data: [350, 190, 330, 95, 400]}]}],
            ...Array.from({length: 24}, () => ['frame', 150]),
            ['setOption', {series: [{data: [360, 590, 340, 600, 410]}]}],
            ...Array.from({length: 24}, () => ['frame', 150])
        ]
    },
    barWithLine: animated({
        xAxis: category, yAxis: [{type: 'value', name: 'one'}, {type: 'value', name: 'two', max: 50}],
        series: [bar(values), {type: 'line', yAxisIndex: 1, data: [2, 5, 9, 26, 28, 40, 37]}]
    })
};
