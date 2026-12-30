'use strict';

const data = [
    {name: 'Grandpa', children: [
        {name: 'Uncle Leo', value: 15, children: [
            {name: 'Cousin Jack', value: 2},
            {name: 'Cousin Mary', value: 5, children: [{name: 'Jackson', value: 2}]},
            {name: 'Cousin Ben', value: 4}
        ]},
        {name: 'Father', value: 10, children: [{name: 'Me', value: 5}, {name: 'Brother Peter', value: 1}]}
    ]},
    {name: 'Nancy', children: [
        {name: 'Uncle Nike', children: [{name: 'Cousin Betty', value: 1}, {name: 'Cousin Jenny', value: 2}]}
    ]}
];
const flat = [{name: 'a', value: 3}, {name: 'b', value: 5}, {name: 'c', value: 3}, {name: 'd', value: 1}];
const sunburst = (option, d = data) => ({type: 'sunburst', data: d, radius: [0, '90%'], ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const click = (x, y) => [
    ['mouse', 'mousemove', x, y], ['mouse', 'mousedown', x, y], ['mouse', 'mouseup', x, y], ['mouse', 'click', x, y]
];

module.exports = {
    sunburstBasic: animated({series: [sunburst()]}),
    sunburstStill: still({series: [sunburst({radius: [30, '80%'], center: ['40%', 160], startAngle: 30, clockwise: false})]}),
    sunburstClockwiseOfANumber: still({series: [sunburst({clockwise: 0}, flat)]}),
    sunburstCenter: still({series: [sunburst({radius: 80, center: '30%'}, flat)]}),
    sunburstLevels: still({color: ['#c23531', '#2f4554', '#61a0a8'], series: [sunburst({
        sort: null, emphasis: {focus: 'ancestor'},
        levels: [
            {},
            {r0: '15%', r: '35%', itemStyle: {borderWidth: 2}, label: {rotate: 'tangential'}},
            {r0: '35%', r: '70%', label: {align: 'right'}},
            {radius: ['70%', '72%'], label: {position: 'outside', padding: 3, silent: false}, itemStyle: {borderWidth: 3}}
        ]
    })]}),
    ...Object.fromEntries([
        ['radial', 'left', 'inside'], ['radial', 'right', 'inside'], ['tangential', 'center', 'inside'], [0, 'left', 'inside'],
        [30, 'center', 'outside'], ['radial', 'center', 'outside'], ['none', 'start', 'inside']
    ].map(([rotate, align, position], i) => ['sunburstLabel' + i, still({series: [sunburst({
        radius: [20, '70%'], label: {rotate, align, position, distance: 8, minAngle: 12, color: 'inherit', verticalAlign: i === 2 ? 'top' : undefined}
    })]})])),
    sunburstLabelFormatter: still({series: [sunburst({
        label: {formatter: p => p.name + '\n' + p.value + ' ' + p.treePathInfo.length, minAngle: 10},
        emphasis: {label: {formatter: '{b}: {c}'}}
    })]}),
    sunburstOneRoot: still({series: [sunburst({sort: undefined}, [{name: 'all', value: 10, children: flat}])]}),
    sunburstSortAsc: still({series: [sunburst({sort: 'asc'}), sunburst({radius: ['92%', '100%'], sort: 'desc'}, flat)]}),
    sunburstSortFunction: still({series: [sunburst({
        sort: (a, b) => a.depth === 1 ? b.getValue() - a.getValue() : (a.getValue() - b.getValue()) || (a.dataIndex - b.dataIndex) * a.height
    })]}),
    sunburstStyles: still({series: [sunburst({
        itemStyle: {borderRadius: 7, borderWidth: 2, borderColor: '#333', shadowBlur: 5, opacity: 0.9}, cursor: 'default',
        emphasis: {itemStyle: {borderRadius: '50%', color: 'red'}}, blur: {itemStyle: {borderRadius: [2, 4]}}
    }, [
        {name: 'A', itemStyle: {color: '#abc'}, children: [
            {name: 'A1', value: 4, itemStyle: {borderRadius: [5, '20%']}},
            {name: 'A2', value: 3, label: {color: 'red', fontSize: 20, rotate: 'tangential'}},
            {name: 'A3', value: 5, label: {show: false}, children: [{name: 'A31', value: 2}]}
        ]},
        {name: 'B', value: 6, itemStyle: {color: {type: 'radial', x: 0.5, y: 0.5, r: 0.5, colorStops: [
            {offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}}, children: [{name: 'B1', value: 3}]}
    ])]}),
    sunburstZero: still({series: [
        sunburst({center: ['25%', '50%'], radius: '40%', renderLabelForZeroData: true}, [
            {name: 'a', value: 0}, {name: 'b', value: 0, children: [{name: 'c', value: 0}]}, {name: 'nan', value: NaN}
        ]),
        sunburst({center: ['75%', '50%'], radius: '40%', stillShowZeroSum: false}, [{name: 'a', value: 0}, {name: 'b'}])
    ]}),
    sunburstWrongData: still({series: [sunburst({minAngle: 10}, [
        {name: 'none'}, {name: 'null', value: null}, {name: 'negative', value: -4}, {name: 'good', value: 7}, {value: 4},
        {name: 'array', value: [3, 9]}, {name: 'small', value: 0.01}, {name: 'parent', value: 'x', children: [{name: 'p1', value: 2}, {name: 'p2'}]}
    ])]}),
    sunburstEmpty: animated({series: [sunburst({}, [])]}, {series: [sunburst()]}, {series: [sunburst({}, [])]}),
    sunburstUpdate: animated(
        {series: [sunburst({animationDurationUpdate: 800})]},
        {series: [sunburst({}, [
            {name: 'Grandpa', children: [{name: 'Father', value: 20, children: [{name: 'Me', value: 6}]}, {name: 'Aunt', value: 4}]},
            {name: 'Nancy', value: 9}, {name: 'New', value: 3, children: [{name: 'Newer', value: 1}]}
        ])]},
        {series: [{startAngle: 0, label: {color: 'red'}, radius: ['20%', '60%']}]}
    ),
    sunburstDrillDown: {
        steps: [
            ['setOption', {series: [sunburst({animationDurationUpdate: 500})]}], ['frame', 16], ['frame', 1200],
            ...click(330, 200), ['frame', 16], ['frame', 300], ['frame', 700],
            ...click(330, 200), ['frame', 16], ['frame', 300], ['frame', 700],
            // The virtual piece in the center
            ...click(300, 200), ['frame', 16], ['frame', 300], ['frame', 700],
            ['dispatchAction', {type: 'sunburstRootToNode', seriesIndex: 0, targetNodeId: 'Father'}], ['frame', 16], ['frame', 800],
            ['dispatchAction', {type: 'sunburstRootToNode', seriesIndex: 0, targetNode: 'Nancy'}], ['frame', 16], ['frame', 800],
            ['setOption', {series: [{data, nodeClick: false}]}], ['frame', 16], ['frame', 800],
            ...click(330, 200), ['frame', 16], ['frame', 700],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    sunburstLinks: {
        steps: [
            ['setOption', {animation: false, series: [sunburst({nodeClick: 'link'}, [
                {name: 'a', value: 1, link: 'https://a.example/'}, {name: 'b', value: 1, link: 'b', target: 'self'}, {name: 'c', value: 1},
                {name: 'd', value: 1, link: 'd', target: 'blank'}
            ])]}], ['frame', 16],
            ...[[330, 170], [330, 230], [270, 230], [270, 170]].flatMap(place => [...click(...place), ['frame', 16]])
        ]
    },
    sunburstHighlight: {
        steps: [
            ['setOption', {animation: false, series: [sunburst({emphasis: {itemStyle: {shadowBlur: 5}, label: {fontSize: 16, rotate: 0}}})]}],
            ['frame', 16],
            ['mouse', 'mousemove', 330, 200], ['frame', 16], ['mouse', 'mousemove', 380, 230], ['frame', 16],
            ['mouse', 'mousemove', 5, 5], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'relative'}}]}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'Father'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'Father'}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'ancestor'}, selectedMode: 'multiple', select: {itemStyle: {color: 'lime'}, label: {show: false}}}]}],
            ['dispatchAction', {type: 'sunburstHighlight', seriesIndex: 0, targetNodeId: 'Me'}], ['frame', 16],
            ['dispatchAction', {type: 'sunburstUnhighlight', seriesIndex: 0}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'Nancy'}], ['frame', 16],
            ['setOption', {series: [{emphasis: {disabled: true}}]}], ['frame', 16], ['mouse', 'mousemove', 380, 230], ['frame', 16]
        ]
    },
    sunburstVisualMap: still({
        visualMap: {type: 'continuous', min: 0, max: 10, inRange: {color: ['#2F93C8', '#AEC48F', '#FFDB5C', '#F98862']}},
        series: [sunburst({label: {rotate: 'radial'}})]
    }),
    sunburstTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [sunburst({name: 'Family'})]}], ['frame', 16],
            ['mouse', 'mousemove', 330, 200], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: p => p.treePathInfo.map(i => i.name + i.dataIndex + ':' + i.value).join('/')}}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, name: 'Me'}], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    sunburstOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'sunburst', data: [{name: 'a', value: 5}, {name: 'b', value: 9, children: [{name: 'c', value: 4}, {name: 'd', value: 5}]}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    sunburstOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'sunburst', data: [{name: 'a', value: 5}, {name: 'b', value: 9, children: [{name: 'c', value: 4}, {name: 'd', value: 5}]}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
