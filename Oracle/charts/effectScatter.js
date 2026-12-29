'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const basic = {xAxis: category, yAxis: {type: 'value'}};
const effect = (data, option) => ({type: 'effectScatter', data, ...option});
const values = [150, 230, 224, 218, 135, 147, 260];

module.exports = {
    effectBasic: {
        steps: [
            ['setOption', {...basic, series: [effect(values)]}],
            ...[16, 300, 1200, 2500, 4100].map(ms => ['frame', ms])
        ]
    },
    effectStyles: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value'}, yAxis: {},
                series: [
                    effect([[1, 10], [3, 30], [5, 20]], {rippleEffect: {brushType: 'stroke', scale: 4, number: 5},
                        itemStyle: {color: 'red'}, symbolSize: 14}),
                    effect([[2, 40], [4, 15]], {rippleEffect: {color: 'rgba(0,0,255,0.4)', period: 2, scale: 3},
                        symbol: 'rect', symbolSize: [16, 10], symbolRotate: 30, symbolOffset: [5, '20%'],
                        label: {show: true, position: 'top'}})
                ]}],
            ['frame', 16], ['frame', 700], ['frame', 1300]
        ]
    },
    effectEmphasis: {
        steps: [
            ['setOption', {animation: false, ...basic,
                series: [effect(values, {showEffectOn: 'emphasis', rippleEffect: {period: 3}, name: 'a',
                    emphasis: {scale: 1.5}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 800],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 400]
        ]
    },
    effectUpdate: {
        steps: [
            ['setOption', {...basic, series: [effect(values, {rippleEffect: {number: 2}})]}],
            ['frame', 16], ['frame', 600],
            // Only the ripple style changes: the running effect is kept
            ['setOption', {series: [{rippleEffect: {brushType: 'stroke', color: 'green', number: 2}}]}],
            ['frame', 16], ['frame', 500],
            // A difficult property changes: the effect restarts
            ['setOption', {series: [{rippleEffect: {scale: 5, number: 2}}]}],
            ['frame', 16], ['frame', 500],
            ['setOption', {series: [{data: values.slice(0, 4), symbolSize: 16}]}],
            ['frame', 16], ['frame', 500], ['frame', 1500],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    effectTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, ...basic, series: [
                effect(values, {name: 'effects'}), effect([['Tue', 100, 7], {name: 'point', value: ['Wed', 50, 8]}], {encode: {tooltip: [1, 2]}})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 1}], ['frame', 16], ['frame', 200],
            ['setOption', {tooltip: {trigger: 'axis'}}], ['frame', 16],
            ['mouse', 'mousemove', 220, 200], ['frame', 16], ['frame', 200]
        ]
    }
};
