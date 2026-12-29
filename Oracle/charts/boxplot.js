'use strict';

const groups = ['g1', 'g2', 'g3', 'g4', 'g5'];
const category = {type: 'category', data: groups};
const basic = {xAxis: category, yAxis: {type: 'value', scale: true}};
const box = (data, option) => ({type: 'boxplot', data, ...option});

// [min, Q1, median, Q3, max]
const stats = [
    [655, 850, 940, 980, 1070],
    [760, 800, 845, 885, 960],
    [780, 840, 855, 880, 940],
    [720, 767, 815, 865, 912],
    [740, 807, 810, 870, 950]
];
const stats2 = stats.map(([a, b, c, d, e]) => [a - 60, b - 40, c - 30, d - 20, e - 10]);

module.exports = {
    boxBasic: {
        steps: [
            ['setOption', {...basic, series: [box(stats)]}],
            ['frame', 16], ['frame', 400], ['frame', 810], ['frame', 1000]
        ]
    },
    boxStyles: {
        steps: [
            ['setOption', {animation: false, ...basic, legend: {},
                series: [box(stats, {
                    name: 'boxes',
                    boxWidth: ['40%', 24],
                    itemStyle: {color: '#fff2cc', borderColor: '#b58500', borderWidth: 2, opacity: 0.9},
                    emphasis: {itemStyle: {borderWidth: 3, shadowBlur: 2}}
                })]}],
            ['frame', 16],
            ['setOption', {series: [{boxWidth: 9}]}],
            ['frame', 16]
        ]
    },
    boxMultiSeries: {
        steps: [
            // Several series in one band: each gets its own offset and width.
            ['setOption', {animation: false, ...basic,
                series: [box(stats, {name: 'a'}), box(stats2, {name: 'b'}),
                    box(stats2.map(item => item.map(value => value - 50)), {name: 'c', boxWidth: [4, 8]})]}],
            ['frame', 16],
            ['setOption', {series: [{}, {data: []}]}],
            ['frame', 16]
        ]
    },
    boxHorizontal: {
        steps: [
            ['setOption', {xAxis: {type: 'value', scale: true}, yAxis: category,
                series: [box(stats)]}],
            ['frame', 16], ['frame', 400], ['frame', 1000]
        ]
    },
    boxLayout: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value', scale: true}, yAxis: {type: 'value', scale: true},
                series: [box(stats.map((item, i) => [1 + 2 * i].concat(item)), {
                    layout: 'horizontal', encode: {x: 0, y: [1, 2, 3, 4, 5]}, boxWidth: [8, 8]
                })]}],
            ['frame', 16],
            ['setOption', {xAxis: {type: 'value', scale: true}, yAxis: {type: 'value', scale: true},
                series: [box(stats.map((item, i) => [1 + 2 * i].concat(item)), {
                    layout: 'vertical', encode: {y: 0, x: [1, 2, 3, 4, 5]}, boxWidth: [8, 8]
                })]}, {notMerge: true}],
            ['frame', 16]
        ]
    },
    boxUpdate: {
        steps: [
            ['setOption', {...basic, series: [box(stats)]}],
            ['frame', 16], ['frame', 900],
            ['setOption', {series: [{data: stats2}]}],
            ['frame', 16], ['frame', 400], ['frame', 900],
            ['setOption', {xAxis: {data: groups.concat(['g6'])},
                series: [{data: stats2.slice(0, 2).concat(['-', [NaN, NaN, NaN, NaN, NaN]],
                    [[700, 740, 780, 820, 860], [660, 700, 740, 790, 830]])}]}],
            ['frame', 16], ['frame', 900],
            ['resize', 400, 300], ['frame', 16]
        ]
    },
    boxClip: {
        steps: [
            ['setOption', {animation: false, xAxis: {...category, boundaryGap: false},
                yAxis: {type: 'value', min: 760, max: 960},
                series: [box(stats, {boxWidth: [10, 10]})]}],
            ['frame', 16],
            ['setOption', {series: [{clip: false}]}],
            ['frame', 16]
        ]
    },
    boxDataset: {
        steps: [
            ['setOption', {animation: false,
                dataset: {source: stats.map((item, i) => [groups[i]].concat(item))},
                xAxis: {type: 'category'}, yAxis: {type: 'value', scale: true},
                series: [box(undefined, {encode: {x: 0, y: [1, 2, 3, 4, 5]}})]}],
            ['frame', 16]
        ]
    },
    boxTransform: {
        steps: [
            // The echarts:boxplot transform computes the five numbers and the outliers.
            ['setOption', {animation: false,
                dataset: [
                    {source: [
                        [850, 740, 900, 1070, 930, 850, 950, 980, 980, 880, 1000, 980, 930, 650, 760, 810, 1000, 1000, 960, 960],
                        [960, 940, 960, 940, 880, 800, 850, 880, 900, 840, 830, 790, 810, 880, 880, 830, 800, 790, 760, 800],
                        [880, 880, 880, 860, 720, 720, 620, 860, 970, 950, 880, 910, 850, 870, 840, 840, 850, 840, 840, 840]
                    ]},
                    {transform: {type: 'boxplot', config: {itemNameFormatter: 'expr {value}'}}},
                    {fromDatasetIndex: 1, fromTransformResult: 1}
                ],
                xAxis: {type: 'category'}, yAxis: {type: 'value', scale: true},
                series: [
                    {name: 'boxplot', type: 'boxplot', datasetIndex: 1},
                    {name: 'outlier', type: 'scatter', datasetIndex: 2}
                ]}],
            ['frame', 16]
        ]
    },
    boxActions: {
        steps: [
            ['setOption', {animation: false, ...basic,
                series: [box(stats, {
                    selectedMode: 'single',
                    emphasis: {focus: 'series', itemStyle: {borderColor: '#ff0000'}},
                    blur: {itemStyle: {opacity: 0.25}},
                    select: {itemStyle: {borderColor: '#0000ff', borderWidth: 3}}
                }), box(stats2, {name: 'b'})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 4}], ['frame', 16],
            ['dispatchAction', {type: 'unselect', seriesIndex: 0, dataIndex: 4}], ['frame', 16]
        ]
    },
    boxTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, ...basic, series: [
                box(stats, {name: 'boxes'}),
                box([...stats2.slice(0, 3), {name: 'last', value: [1, null, 3.25, '-', 5]}], {dimensions: ['group', 'least', null, 'middle']}),
                box(stats.map((item, i) => [i, ...item]), {layout: 'horizontal', tooltip: {valueFormatter: value => '~' + value}})
            ]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 4}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 1}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 1, dataIndex: 3}], ['frame', 16], ['frame', 200],
            ['dispatchAction', {type: 'showTip', seriesIndex: 2, dataIndex: 2}], ['frame', 16], ['frame', 200],
            ['setOption', {tooltip: {trigger: 'axis'}}], ['frame', 16],
            ['mouse', 'mousemove', 220, 200], ['frame', 16], ['frame', 200]
        ]
    }
};
