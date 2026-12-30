'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const hours = ['12a', '6a', '12p', '6p'];
const category = (data, option) => ({type: 'category', data, ...option});
const basic = {xAxis: category(days), yAxis: category(hours)};
const cells = days.flatMap((_, x) => hours.map((_, y) => [x, y, (x * 7 + y * 5) % 11]));
const heatmap = (data, option) => ({type: 'heatmap', data, ...option});
const continuous = {min: 0, max: 10, calculable: true};
const piecewise = {type: 'piecewise', min: 0, max: 10, splitNumber: 4};
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});

module.exports = {
    heatmapBasic: animated({...basic, visualMap: continuous, series: [heatmap(cells)]}),
    heatmapLabels: still(
        {...basic, visualMap: piecewise, series: [heatmap(cells, {
            label: {show: true}, itemStyle: {borderRadius: 6, borderColor: '#fff', borderWidth: 2, opacity: 0.8}
        })]},
        {series: [{label: {formatter: '{b}:{c}', color: 'red', position: 'insideTopLeft'}}]},
        {series: [{label: {formatter: p => p.value[2] > 5 ? 'big' : ''}, itemStyle: {borderRadius: [10, 0, 4]}}]}
    ),
    heatmapItems: still({...basic, visualMap: continuous, series: [heatmap([
        [0, 0, 1],
        {value: [1, 1, 5], itemStyle: {color: 'green', borderRadius: [30, 30]}, label: {show: true, fontSize: 20}},
        {value: [2, 2, 9], visualMap: false, itemStyle: {borderWidth: 3, borderColor: 'black'}, emphasis: {disabled: true}},
        {value: ['Thu', '6p', 7], name: 'named', label: {show: true, formatter: '{b}'}, emphasis: {itemStyle: {color: 'red'}}}
    ])]}),
    heatmapEmpty: still(
        {...basic, visualMap: continuous, series: [heatmap(
            [[0, 0, '-'], [1, 1, null], [2, 2, NaN], [3, 3, 4], ['-', 1, 4], [1, '-', 4], [9, 1, 3], [1, 9, 3], [4, 0, 0]],
            {label: {show: true}}
        )]},
        {series: [{data: []}]},
        {series: [{data: cells.slice(4, 9)}]}
    ),
    // Only two dimensions: nothing is drawn, and then there is no third value for the label.
    heatmapNoValue: still(
        {...basic, visualMap: {...continuous, dimension: 0}, series: [heatmap([[0, 0], [1, 1]], {label: {show: true}})]},
        {series: [{encode: {x: 0, y: 1, value: 0}}]}
    ),
    heatmapUpdate: animated(
        {...basic, visualMap: continuous, series: [heatmap(cells)]},
        {xAxis: {data: days.slice(0, 3)}, series: [{data: cells.slice(0, 12).reverse()}]},
        {yAxis: {data: ['x', 'y']}, visualMap: {max: 6, inRange: {color: ['#00f', '#ff0']}}}
    ),
    heatmapAxes: still({
        grid: [{right: '55%'}, {left: '55%'}],
        xAxis: [category(days, {inverse: true, splitArea: {show: true}}), category(days, {gridIndex: 1, min: 1, max: 3})],
        yAxis: [category(hours), category(hours, {gridIndex: 1, position: 'right', inverse: true})],
        visualMap: {...piecewise, show: false},
        series: [heatmap(cells), heatmap(cells, {xAxisIndex: 1, yAxisIndex: 1})]
    }),
    heatmapDataset: still({
        dataset: {source: [['day', 'hour', 'count'], ...cells.map(([x, y, v]) => [days[x], hours[y], v])]},
        xAxis: {type: 'category'}, yAxis: {type: 'category'}, visualMap: continuous,
        series: [{type: 'heatmap', encode: {x: 'day', y: 'hour', value: 'count'}, label: {show: true}}]
    }),
    heatmapStates: {
        steps: [
            ['setOption', {animation: false, ...basic, visualMap: continuous, series: [heatmap(cells, {
                selectedMode: 'multiple',
                label: {show: true},
                emphasis: {focus: 'self', itemStyle: {shadowBlur: 10, shadowColor: 'rgba(0,0,0,0.5)'}, label: {fontSize: 18}},
                blur: {itemStyle: {opacity: 0.2}},
                select: {itemStyle: {borderColor: 'red', borderWidth: 3}}
            })]}],
            ...frames(16),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 6}], ...frames(16, 300),
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 6}], ...frames(16, 300),
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: [3, 8]}], ...frames(16),
            ['dispatchAction', {type: 'unselect', seriesIndex: 0, dataIndex: 3}], ...frames(16),
            ['setOption', {series: [{emphasis: {disabled: true}}]}], ...frames(16),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 6}], ...frames(16, 300)
        ]
    },
    heatmapRange: {
        steps: [
            ['setOption', {animation: false, ...basic, visualMap: {...continuous, realtime: false}, series: [heatmap(cells)]}],
            ...frames(16),
            ['dispatchAction', {type: 'selectDataRange', visualMapIndex: 0, selected: [3, 7]}], ...frames(16),
            ['setOption', {visualMap: {type: 'piecewise', outOfRange: {color: '#eee'}}}, {replaceMerge: 'visualMap'}],
            ...frames(16),
            ['dispatchAction', {type: 'selectDataRange', visualMapIndex: 0, selected: {0: true, 1: false}}], ...frames(16)
        ]
    },
    heatmapMouse: {
        steps: [
            ['setOption', {animation: false, ...basic, tooltip: {}, visualMap: continuous,
                series: [heatmap(cells, {name: 'load', emphasis: {itemStyle: {borderColor: '#333', borderWidth: 1}}})]}],
            ...frames(16),
            ['mouse', 'mousemove', 150, 250], ...frames(16, 300),
            ['mouse', 'mousemove', 300, 200], ...frames(16, 300),
            ['mouse', 'click', 300, 200], ...frames(16),
            ['mouse', 'mousemove', 5, 5], ...frames(16, 2000),
            ['setOption', {tooltip: {formatter: '{a}|{b}|{c}'}}],
            ['mouse', 'mousemove', 420, 120], ...frames(16, 300)
        ]
    }
};
