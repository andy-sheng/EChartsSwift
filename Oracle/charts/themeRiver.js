'use strict';

const names = ['DQ', 'TY', 'SS', 'QG'];
/** [date, value, name] */
const river = (count, layers = names, seed = 0) => layers.flatMap((name, i) => Array.from({length: count}, (_, j) => [
    `2015/11/${String(j + 8).padStart(2, '0')}`, (i * 13 + j * 7 + seed * 5) % 23 + i, name
]));
const singleAxis = {top: 50, bottom: 50, type: 'time'};
const series = (data, option) => ({type: 'themeRiver', data, ...option});
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const interact = (option, ...steps) => ({steps: [['setOption', {animation: false, ...option}], ...frames(16), ...steps]});
const move = (...points) => points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ...frames(16, 300)]);
/** The time value of an item, and the layer */
const numbers = [
    [2, 10, 'a'], [0, 4, 'a'], [10, 5, 'a'], [1, 3, 'b'], [2, 8, 'b'], [2.5, 6, 'b'], [10, 1, 'c'], [-1, 5, 'c'], [0, 0, 'c'], [3, 9, 'a']
];

module.exports = {
    themeRiver: animated({legend: {}, singleAxis, series: [series(river(10))]}),
    themeRiverUpdates: animated(
        {legend: {}, singleAxis, series: [series(river(8))]},
        {series: [series(river(8, names, 1))]},
        {series: [series(river(8, ['TY', 'QG', 'new'], 2))]},
        {series: [series(river(12, ['new', 'QG', 'TY'], 3))]},
        {series: [series(river(4, ['new', 'QG'], 1))]},
        {series: [series([])]},
        {series: [series(river(5))]}
    ),
    themeRiverHoles: still(
        {singleAxis, series: [series(river(10).filter((_, i) => i % 3))]},
        {singleAxis: {type: 'value'}, series: [series(numbers)]},
        {series: [series([...numbers, [4, 5], [4, 6, undefined], [5, 6, null], [6, '-', 'a'], [7, '8', 'b'], ['8', 2, 'c']])]},
        {series: [series([[1, 5, 1], [2, 4, 1], [3, 9, 1], [1, 3, '1'], [2, 8, '1'], [3, 3, '1']])]}
    ),
    themeRiverOnePoint: still(
        {singleAxis: {...singleAxis, type: 'value'}, series: [series([[3, 5, 'a'], [3, 8, 'b']])]},
        {series: [series([[3, 5, 'a']])]},
        {series: [series([[3, 5, 'a'], [4, 5, 'a']])]}
    ),
    themeRiverCategory: still(
        {singleAxis: {...singleAxis, type: 'category', data: ['u', 'v', 'w', 'x']}, series: [series([[0, 4, 'a'], [1, 7, 'a'], [3, 2, 'a'], [1, 5, 'b'], [2, 6, 'b']])]},
        {singleAxis: {boundaryGap: false}},
        {series: [series([['u', 4, 'a'], ['v', 7, 'a'], ['x', 2, 'a']])]}
    ),
    themeRiverGap: {
        steps: [
            ['setOption', {animation: false, singleAxis, series: [series(river(6), {boundaryGap: ['20%', 30]})]}], ['frame', 16],
            // The gap in percent has been replaced by its size.
            ['resize', 700, 600], ['frame', 16],
            ['setOption', {series: [{boundaryGap: ['10%', '30%']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    themeRiverVertical: still(
        {singleAxis: {...singleAxis, orient: 'vertical', position: 'left', left: 60, right: 100}, series: [series(river(6))]},
        {singleAxis: {position: 'right', inverse: true}}
    ),
    themeRiverAxis: still(
        {singleAxis: {...singleAxis, position: 'top', inverse: true, min: '2015/11/06', max: '2015/11/20'}, series: [series(river(10))]},
        {singleAxis: {splitLine: {show: false}, left: 200, axisLabel: {rotate: 30}}}
    ),
    themeRiverStyles: still(
        {
            singleAxis, color: ['#ffd', '#dfd', '#ddf'],
            series: [series(river(8), {
                itemStyle: {opacity: 0.7, borderColor: 'black', borderWidth: 2, shadowBlur: 10, shadowColor: '#333'},
                label: {margin: 20, fontSize: 16, color: 'red', rotate: 20}
            })]
        },
        {series: [{color: ['red', 'green'], label: {show: false}, emphasis: {label: {show: false}}, itemStyle: {color: null}}]},
        {series: [{label: {show: true, formatter: '{b}: {c}', color: 'inherit'}, itemStyle: {color: 'blue'}}]},
        {series: [{colorBy: 'series', itemStyle: {color: null}}]}
    ),
    themeRiverHover: interact(
        {legend: {}, singleAxis, series: [series(river(10), {
            emphasis: {itemStyle: {shadowBlur: 20, shadowColor: 'rgba(0, 0, 0, 0.8)'}, label: {fontSize: 20}}, stateAnimation: {duration: 200}
        })]},
        ...move([300, 120], [300, 200], [300, 260], [20, 20], [250, 378])
    ),
    themeRiverFocus: {
        steps: [
            ['setOption', {singleAxis, series: [series(river(10), {
                emphasis: {focus: 'self', itemStyle: {color: 'black'}}, blur: {itemStyle: {opacity: 0.3}, label: {color: 'grey'}},
                select: {itemStyle: {borderWidth: 4, borderColor: 'red'}}, selectedMode: 'multiple'
            })]}],
            ...frames(16, 2000), ...move([300, 120], [300, 200]),
            ['mouse', 'mousedown', 300, 200], ['mouse', 'mouseup', 300, 200], ['mouse', 'click', 300, 200], ...frames(16, 400),
            ...move([300, 260]), ['mouse', 'mousedown', 300, 260], ['mouse', 'mouseup', 300, 260], ['mouse', 'click', 300, 260], ...frames(16, 400), ...move([10, 10])
        ]
    },
    themeRiverActions: interact(
        {legend: {}, singleAxis, series: [series(river(10), {emphasis: {itemStyle: {color: 'black'}}, selectedMode: true})]},
        ...[
            {type: 'highlight', seriesIndex: 0, dataIndex: 1}, {type: 'downplay', seriesIndex: 0},
            {type: 'highlight', seriesIndex: 0, name: 'TY'}, {type: 'downplay', seriesIndex: 0},
            {type: 'select', seriesIndex: 0, dataIndex: 2}, {type: 'unselect', seriesIndex: 0, dataIndex: 2}, {type: 'toggleSelect', seriesIndex: 0, name: 'DQ'}
        ].flatMap(action => [['dispatchAction', action], ...frames(16, 400)])
    ),
    themeRiverLegend: {
        steps: [
            ['setOption', {legend: {data: names}, singleAxis, series: [series(river(10))]}], ...frames(16, 2000),
            ...['TY', 'DQ', 'TY'].flatMap(name => [['dispatchAction', {type: 'legendToggleSelect', name}], ...frames(16, 300, 1500)]),
            ['dispatchAction', {type: 'legendInverseSelect'}], ...frames(16, 1500)
        ]
    },
    themeRiverTooltip: interact(
        {tooltip: {trigger: 'axis', axisPointer: {type: 'line', lineStyle: {color: 'rgba(0,0,0,0.2)', width: 1, type: 'solid'}}}, singleAxis, series: [series(river(10))]},
        ...move([100, 200], [300, 100], [320, 100], [560, 300], [10, 10])
    ),
    themeRiverTooltipHoles: interact(
        {tooltip: {trigger: 'axis', axisPointer: {type: 'cross'}}, singleAxis: {...singleAxis, type: 'value'}, series: [series(numbers), series(numbers.slice(0, 5))]},
        ...move([100, 200], [200, 100], [320, 100], [560, 300]),
        ['setOption', {series: [{tooltip: {valueFormatter: value => value + ' km'}}]}], ['frame', 16], ...move([210, 100], [320, 100])
    ),
    themeRiverTooltipItem: interact(
        {tooltip: {}, singleAxis, series: [series(river(10))]},
        ...move([300, 120], [300, 200], [300, 260], [300, 20]), ['setOption', {tooltip: {formatter: '{a}|{b}|{c}'}}], ['frame', 16], ...move([300, 200])
    ),
    themeRiverTooltipCategory: interact(
        {
            tooltip: {trigger: 'axis', axisPointer: {type: 'shadow'}}, singleAxis: {...singleAxis, type: 'category', data: ['u', 'v', 'w', 'x']},
            series: [series([[0, 4, 'a'], [1, 7, 'a'], [3, 2, 'a'], [1, 5, 'b'], [2, 6, 'b']])]
        },
        ...move([100, 200], [200, 100], [320, 100], [500, 300])
    ),
    themeRiverVisualMap: still({
        singleAxis, visualMap: {type: 'continuous', dimension: 1, max: 25, inRange: {color: ['blue', 'red']}}, series: [series(river(8))]
    }),
    themeRiverDataZoom: interact(
        {singleAxis, dataZoom: [{type: 'inside', singleAxisIndex: 0}, {singleAxisIndex: 0}], series: [series(river(10))]},
        ['dispatchAction', {type: 'dataZoom', start: 20, end: 70}], ['frame', 16], ['mouse', 'mousewheel', 300, 200, {zrDelta: 1}], ['frame', 16]
    ),
    themeRiverSeveral: animated({
        singleAxis: [{...singleAxis, bottom: '55%'}, {...singleAxis, top: '55%'}],
        series: [series(river(6)), series(river(9, ['x', 'y'], 2), {singleAxisIndex: 1})]
    }),
    themeRiverTheme: {
        steps: [['setOption', {animation: false, legend: {}, singleAxis, series: [series(river(7))]}], ['frame', 16], ['setTheme', 'dark'], ['frame', 16]]
    }
};
