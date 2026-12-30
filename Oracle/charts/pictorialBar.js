'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const category = {type: 'category', data: days};
const vertical = {xAxis: category, yAxis: {}};
const horizontal = {xAxis: {}, yAxis: category};
const values = [12, 20, -15, 0, 8];
const pictorial = (data, option) => ({type: 'pictorialBar', data, ...option});
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const path = 'path://M0,10 L10,10 C5.5,10 5.5,5 5,0 C4.5,5 4.5,10 0,10 z';
const image = 'image://data:image/png;base64,iVBORw0KGgo=';

module.exports = {
    pictorialBasic: animated({...vertical, series: [pictorial(values)]}),
    pictorialHorizontal: animated({...horizontal, series: [pictorial(values, {symbol: 'rect', itemStyle: {opacity: 0.6}})]}),
    pictorialInverse: still(
        {xAxis: category, yAxis: {inverse: true}, series: [pictorial(values, {symbol: 'triangle', symbolRepeat: true})]},
        {xAxis: {inverse: true}}
    ),
    pictorialInverseHorizontal: still({xAxis: {inverse: true}, yAxis: category,
        series: [pictorial(values, {symbol: 'arrow', symbolRepeat: true, symbolSize: 12})]}),
    pictorialSymbols: still({...vertical, series: [
        pictorial([5, 10, {value: 8, symbol: 'pin', symbolRotate: 20}, {value: 12, symbol: 'emptyCircle'}, 9], {
            symbol: path, symbolSize: ['140%', '80%'], symbolOffset: ['10%', -5],
            itemStyle: {borderColor: 'red', borderWidth: 2}
        }),
        pictorial([5, 10, 8, 12, 9], {symbol: image, symbolSize: 20, symbolPosition: 'end', z: 5}),
        pictorial([5, 10, 8, 12, 9], {symbol: 'diamond', symbolSize: [10], symbolPosition: 'center'}),
        pictorial([5, 10, 8, 12, 9], {symbolSize: (value, params) => [params.dataIndex * 4 + 4, '50%'], symbolPatternSize: 100,
            symbol: (value, params) => ['rect', 'none', 'square', 'line', ''][params.dataIndex]})
    ]}),
    pictorialBounding: still({...vertical, series: [
        pictorial(values, {symbolBoundingData: 25, symbolPosition: 'end', symbolSize: 14, symbol: 'rect', label: {show: true}}),
        pictorial(values, {symbolBoundingData: [30, -20], symbolRepeat: 'fixed', symbolMargin: 2, symbolSize: [12, 8]}),
        pictorial(values, {symbolBoundingData: 22, symbolRepeat: true, symbolClip: true, symbolSize: '30%', symbolMargin: '20%!'})
    ]}),
    pictorialRepeat: still(
        {...horizontal, series: [
            pictorial(values, {symbolRepeat: true, symbolSize: 14}),
            pictorial(values, {symbolRepeat: 4, symbolSize: 10, symbolRepeatDirection: 'start', symbolOffset: [0, 20]}),
            pictorial(values, {symbolRepeat: '3', symbolSize: 10, symbolOffset: [0, -20], symbolMargin: '-10%'})
        ]},
        {series: [{symbolMargin: '5!'}, {symbolMargin: ''}, {symbolRepeat: 'fixed', itemStyle: {borderWidth: 3, borderColor: 'blue'}}]},
        // Nothing has a size, and there is nothing to repeat.
        {series: [{symbolSize: 0}, {symbolSize: 0}, {data: []}]}
    ),
    pictorialRepeatAnimation: animated(
        {...vertical, series: [pictorial(values, {
            symbolRepeat: true, symbolSize: ['80%', 16], symbol: 'roundRect',
            animationDelay: (index, params) => index * 50 + params.index * 30 + params.count,
            animationDelayUpdate: (index, params) => params.index * 20
        })]},
        {series: [{data: [20, 6, -5, 14, 8]}]},
        {series: [{data: [3, 6], symbolSize: ['60%', 24]}]},
        {series: [{symbolRepeat: false}]}
    ),
    pictorialClipAnimation: animated(
        {...vertical, series: [pictorial([5, 10, 8, 12, 9], {symbolRepeat: 'fixed', symbolClip: true, symbolSize: [24, 12]})]},
        {series: [{data: [10, 4, -6, 0, 9]}]},
        {series: [{data: [10, 4]}]},
        {series: [{data: [7, 4, 9], symbolClip: false}]}
    ),
    pictorialUpdate: animated(
        {...vertical, series: [pictorial(values, {name: 'a'}), pictorial(values.map(v => v / 2), {name: 'b', symbol: 'rect'})]},
        {xAxis: {data: days.slice(1)}, series: [{data: values.slice(1)}, {data: ['-', 3, NaN, 5]}]},
        {yAxis: {max: 40}, series: [{symbol: 'triangle'}]},
        {series: [{data: [null, 1, 2, 3]}, {data: [4, 3, 2, '-']}]}
    ),
    pictorialItemAnimation: animated(
        {...vertical, series: [pictorial([
            5, {value: 10, animation: false}, {value: 8, animationDuration: 200, animationEasing: 'linear'},
            {value: 12, animationDelay: 400}, 9
        ], {animationDuration: 1000})]},
        {series: [{data: [9, {value: 3, animation: false}, {value: 12, animationDurationUpdate: 1500}]}]}
    ),
    pictorialRemoved: {
        steps: [
            ['setOption', {...vertical, legend: {}, series: [
                pictorial(values, {name: 'a'}), pictorial(values, {name: 'b', symbolClip: true}), pictorial(values, {name: 'c'})
            ]}], ...frames(16, 1500),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'a'}], ...frames(16, 400, 1500),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'a'}], ...frames(16, 400, 1500),
            ['setOption', {series: [{name: 'c', type: 'pictorialBar'}]}, {replaceMerge: 'series'}], ...frames(16, 400, 1500),
            ['setOption', {animation: false, series: []}, {replaceMerge: 'series'}], ...frames(16)
        ]
    },
    pictorialLabels: still(
        {...vertical, series: [pictorial(values, {label: {show: true, position: 'outside', formatter: '{b}: {c}'}, clip: true})]},
        {series: [{label: {position: 'inside', formatter: null}, data: [30, {value: 5, label: {color: 'red'}}, -30]}],
            yAxis: {max: 20, min: -20}},
        {...horizontal, series: [{label: {position: 'outside'}}], xAxis: {type: 'value'}, yAxis: {...category, max: null, min: null}}
    ),
    pictorialItems: still({...vertical, series: [
        // It cannot be stacked.
        pictorial([5, 10, 8, 12, 9], {stack: 'x', barWidth: 20, cursor: 'move'}),
        pictorial([
            {value: 5, z: 10, itemStyle: {color: 'green'}},
            {value: 10, symbolRepeat: true, symbolSize: 12, symbolRepeatDirection: 'start'},
            {value: 8, symbolClip: true, symbolBoundingData: 12, cursor: 'help'},
            {value: 12, symbolSize: ['50%', '50%'], symbolPosition: 'center'},
            {value: 9, symbolOffset: [10, -10], symbolPatternSize: 50}
        ], {stack: 'x', barGap: '20%', barWidth: 30})
    ]}),
    pictorialWithBar: animated({
        xAxis: category, yAxis: [{type: 'log'}, {}], visualMap: {show: false, min: 0, max: 20, inRange: {color: ['blue', 'red']}},
        series: [
            {type: 'bar', data: [5, 10, 8, 12, 9]},
            pictorial([5, 10, 8, 12, 9], {symbolSize: 10, symbolPosition: 'end'}),
            pictorial([15, 10, 18, 12, 19], {yAxisIndex: 1, barCategoryGap: '40%', symbolRepeat: true, symbolSize: [10, 5]})
        ]
    }),
    pictorialStates: {
        steps: [
            ['setOption', {animation: false, ...vertical, series: [
                pictorial(values, {
                    symbolRepeat: 'fixed', symbolSize: 14, selectedMode: true,
                    emphasis: {scale: true, focus: 'self', itemStyle: {color: 'red'}, label: {show: true}},
                    blur: {itemStyle: {opacity: 0.1}}
                }),
                pictorial(values, {symbol: image, symbolSize: 18, emphasis: {itemStyle: {opacity: 0.5}}}),
                pictorial(values, {emphasis: {disabled: true}, symbolSize: 4})
            ]}], ...frames(16),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}], ...frames(16, 400),
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 1}], ...frames(16, 400),
            ['dispatchAction', {type: 'highlight', seriesIndex: [1, 2]}], ...frames(16, 400),
            ['dispatchAction', {type: 'downplay'}], ...frames(16, 400),
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 2}], ...frames(16, 400)
        ]
    },
    pictorialMouse: {
        steps: [
            ['setOption', {animation: false, ...vertical, tooltip: {}, series: [
                pictorial([12, 20, -15, 4, 8], {name: 'a', symbol: 'rect', emphasis: {scale: true, itemStyle: {color: 'red'}}})
            ]}], ...frames(16),
            ['mouse', 'mousemove', 220, 200], ...frames(16, 300),
            ['mouse', 'click', 220, 200], ...frames(16),
            ['mouse', 'mousemove', 300, 260], ...frames(16, 300),
            ['mouse', 'mousemove', 5, 5], ...frames(16, 2000),
            ['setOption', {tooltip: {trigger: 'axis', formatter: '{b0}|{a0}|{c0}'}}],
            ['mouse', 'mousemove', 420, 120], ...frames(16, 300)
        ]
    }
};
