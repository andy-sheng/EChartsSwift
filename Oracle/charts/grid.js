'use strict';
// Cartesian axes without charts

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});

module.exports = {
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
    })
};
