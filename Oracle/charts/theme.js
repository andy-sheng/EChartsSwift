'use strict';
// The theme `dark`, and what `setTheme` changes. (Most components have a case with a theme in their own file.)

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value', name: 'v', minorSplitLine: {show: true}, splitArea: {show: true}}};
const named = (count, k) => Array.from({length: count}, (_, i) => ({name: 'n' + i, value: (i * k) % 7 + 1}));
const candles = days.map((_, i) => i % 2 ? [20 + i, 30 - i, 15, 35] : [30, 22 - i, 12, 36]);
const tree = [{name: 'A', children: [{name: 'A1', value: 4}, {name: 'A2', value: 2}]}, {name: 'B', value: 5}];
const around = {left: 20, right: 20, top: 40, bottom: 20};
const options = {
    Axes: {...axes, title: {text: 'Title', subtext: 'below'}, legend: {}, tooltip: {trigger: 'axis', renderMode: 'richText'},
        series: [{type: 'line', name: 'l', data: [1, 4, 2, 5, 3], label: {show: true}}, {type: 'bar', name: 'b', data: [3, 1, 4, 1, 5]}]},
    TimeAndLog: {xAxis: {type: 'time', min: Date.UTC(2023, 0, 5), max: Date.UTC(2023, 3, 10)}, yAxis: {type: 'log', min: 1, max: 1000}},
    Candlestick: {...axes, series: [{type: 'candlestick', data: candles}]},
    Pie: {legend: {type: 'scroll', width: 100}, series: [{type: 'pie', data: named(6, 3)}]},
    Funnel: {series: [{type: 'funnel', ...around, data: named(4, 3)}]},
    Gauge: {series: [{type: 'gauge', data: [{name: 'speed', value: 40}]}]},
    Radar: {radar: {indicator: named(5, 3).map(({name}) => ({name, max: 8}))}, series: [{type: 'radar', data: [{value: [1, 2, 3, 4, 5]}]}]},
    Treemap: {series: [{type: 'treemap', ...around, data: tree}]},
    Sunburst: {series: [{type: 'sunburst', data: tree}]},
    Graph: {series: [{type: 'graph', layout: 'circular', ...around, data: named(5, 3), links: [{source: 'n0', target: 'n2'}],
        categories: [{name: 'x'}, {name: 'y'}], label: {show: true}}]},
    Sankey: {series: [{type: 'sankey', data: named(3, 2), links: [{source: 'n0', target: 'n1', value: 2}, {source: 'n1', target: 'n2', value: 1}]}]},
    Parallel: {parallelAxis: [{dim: 0, name: 'p'}, {dim: 1, name: 'q'}], series: [{type: 'parallel', data: [[1, 2], [3, 1]]}]}
};
const still = option => ['setOption', {animation: false, ...option}, true];
const hover = [['mouse', 'mousemove', 300, 200], ['frame', 16]];
const dark = Object.fromEntries(Object.entries(options).map(([name, option]) => [
    'dark' + name, {theme: 'dark', steps: [still(option), ['frame', 16], ...hover]}
]));

module.exports = {
    ...dark,
    // There and back, with the option of the chart
    themeChanges: {
        steps: [
            still(options.Axes), ['frame', 16], ['setTheme', 'dark'], ['frame', 16], ...hover,
            ['setOption', {title: {text: 'New'}}], ['frame', 16], ['setTheme', 'default'], ['frame', 16], ['setTheme', 'dark'], ['frame', 16]
        ]
    },
    themeObject: {
        theme: {color: ['#123456', '#fedcba'], bar: {barWidth: 7}, categoryAxis: {axisLine: {lineStyle: {color: 'red'}}}},
        steps: [
            still(options.Axes), ['frame', 16],
            ['setTheme', {color: ['#0f0'], textStyle: {fontSize: 20}, line: {smooth: true}}], ['frame', 16], ['setTheme', 'default'], ['frame', 16]
        ]
    },
    // A name that nobody has registered is no theme.
    themeUnknown: {theme: 'nobody', steps: [still(options.Pie), ['frame', 16], ['setTheme', 'dark'], ['frame', 16], ['setTheme', 'nobody'], ['frame', 16]]},
    // What is animated by it, also in the middle of another animation
    themeAnimated: {
        steps: [
            ['setOption', options.Axes], ['frame', 16], ['frame', 300], ['setTheme', 'dark'], ['frame', 16], ['frame', 200], ['frame', 1500],
            ['setTheme', {color: ['#0f0']}], ['frame', 16], ['frame', 200], ['frame', 1500]
        ]
    },
    // Before the first option there is nothing to draw, but the theme counts.
    themeBeforeOption: {steps: [['setTheme', 'dark'], still(options.Gauge), ['frame', 16]]},
    // What the user has changed stays.
    themeKeepsState: {
        steps: [
            still(options.Axes), ['dispatchAction', {type: 'legendUnSelect', name: 'l'}], ['frame', 16], ['setTheme', 'dark'], ['frame', 16],
            ['dispatchAction', {type: 'legendSelect', name: 'l'}], ['frame', 16]
        ]
    },
    // The parts of a timeline and the media queries are kept as well.
    themeTimelineAndMedia: {
        steps: [
            ['setOption', {
                baseOption: {animation: false, timeline: {axisType: 'category', data: ['a', 'b'], currentIndex: 1}, ...axes, series: [{type: 'bar'}]},
                options: [{series: [{data: [1, 2, 3, 4, 5]}]}, {series: [{data: [5, 4, 3, 2, 1]}]}],
                media: [{query: {maxWidth: 400}, option: {title: {text: 'small'}}}, {option: {title: {text: 'big'}}}]
            }],
            ['frame', 16], ['setTheme', 'dark'], ['frame', 16], ['resize', 300, 300], ['frame', 16], ['setTheme', 'default'], ['frame', 16]
        ]
    }
};
