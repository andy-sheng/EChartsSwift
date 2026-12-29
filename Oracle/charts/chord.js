'use strict';

const names = ['A', 'B', 'C', 'D'];
const nodes = names.map(name => ({name}));
const links = [
    {source: 'A', target: 'B', value: 40}, {source: 'A', target: 'C', value: 20}, {source: 'B', target: 'D', value: 20},
    {source: 'C', target: 'A', value: 5}
];
const small = [
    {source: 'A', target: 'B', value: 40}, {source: 'A', target: 'C', value: 20}, {source: 'D', target: 'E', value: 0}, {source: 'E', target: 'F', value: 0}
];
const six = ['A', 'B', 'C', 'D', 'E', 'F'].map(name => ({name}));
const chord = option => ({type: 'chord', data: nodes, links, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});

module.exports = {
    chordBasic: animated({series: [chord()]}),
    chordStyles: still({color: ['#c23531', '#2f4554', '#61a0a8'], series: [chord({
        clockwise: false, startAngle: 30, padAngle: 8, radius: [60, 80], center: ['40%', '55%'],
        itemStyle: {borderRadius: 4, borderColor: '#333', borderWidth: 1, opacity: 0.8},
        lineStyle: {color: 'target', opacity: 0.5, width: 1}, label: {position: 'inside', color: 'inherit', fontSize: 10}
    })]}),
    chordGradient: still({series: [chord({
        lineStyle: {color: 'gradient', opacity: 0.6},
        data: [{name: 'A', value: 100, itemStyle: {color: 'red'}}, {name: 'B', label: {show: false}}, {name: 'C', label: {formatter: '{b}: {c}', distance: 20}}, 'D']
            .map(v => typeof v === 'string' ? {name: v} : v),
        links: links.map((link, i) => i === 2 ? {...link, lineStyle: {color: 'source', opacity: 1}, label: {show: true}} : link)
    })]}),
    chordOldNames: still({series: [{type: 'chord', nodes: [{name: 'x', id: 'one'}, {name: 'y'}, {value: 3}], edges: [
        {source: 0, target: 1, value: 4}, {source: 'one', target: 'y', value: 6}, {source: 'one', target: 'one', value: 2}, {source: 2, target: 'nobody', value: 1}
    ]}]}),
    ...Object.fromEntries([[15, 3], [undefined, 3], [55, 0], [65, 3], [15, 90], [0, 0]].map(([minAngle, padAngle], i) => [
        'chordMinAngle' + i, still({series: [chord({data: six, links: small, minAngle, padAngle})]})
    ])),
    chordAllZero: still({series: [chord({links: links.map(link => ({...link, value: 0})), minAngle: 10, clockwise: false})]}),
    chordWithoutValues: still({series: [chord({links: links.map(({source, target}) => ({source, target}))})]}),
    chordEmpty: animated({series: [chord({data: [], links: []})]}, {series: [chord()]}, {series: [chord({links: []})]}),
    chordUpdate: animated(
        {series: [chord({animationDurationUpdate: 600})]},
        {series: [{data: [{name: 'A'}, {name: 'B'}, {name: 'E'}, {name: 'D'}], links: [
            {source: 'A', target: 'B', value: 10}, {source: 'B', target: 'E', value: 20}, {source: 'D', target: 'A', value: 20}]}]},
        {series: [{lineStyle: {color: 'gradient'}, label: {color: 'red'}, startAngle: 0, radius: ['50%', '60%']}]}
    ),
    chordLegend: animated(
        {legend: {data: names}, series: [chord()]},
        {legend: {selected: {A: false}}}, {legend: {selected: {A: false, B: false}}}, {legend: {selected: {A: true, B: true}}}
    ),
    chordHighlight: {
        steps: [
            ['setOption', {animation: false, legend: {}, series: [chord({
                emphasis: {itemStyle: {color: 'red'}, label: {fontSize: 16}}, blur: {itemStyle: {opacity: 0.1}, lineStyle: {opacity: 0.05}}
            })]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'B'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'B'}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataType: 'edge', dataIndex: 1}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataType: 'edge', dataIndex: 1}], ['frame', 16],
            ['mouse', 'mousemove', 440, 220], ['frame', 16], ['mouse', 'mousemove', 350, 200], ['frame', 16], ['mouse', 'mousemove', 1, 1], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'self'}, selectedMode: 'single', select: {itemStyle: {borderWidth: 3}}}]}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'A'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'A'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'C'}], ['frame', 16], ['resize', 300, 200], ['frame', 16]
        ]
    },
    chordTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [chord({name: 'Flow'})]}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, name: 'A'}], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 350, 200], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: p => p.dataType + ' ' + p.name + ' ' + p.value}}], ['frame', 16],
            ['mouse', 'mousemove', 440, 220], ['frame', 16], ['frame', 300], ['mouse', 'mousemove', 360, 210], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    chordOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'chord', data: [{name: 'a'}, {name: 'b'}, {name: 'c'}], links: [{source: 'a', target: 'b', value: 5}, {source: 'a', target: 'c', value: 3}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    chordOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'chord', data: [{name: 'a'}, {name: 'b'}, {name: 'c'}], links: [{source: 'a', target: 'b', value: 5}, {source: 'a', target: 'c', value: 3}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
