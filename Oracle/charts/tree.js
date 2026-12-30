'use strict';

const data = {
    name: 'flare',
    children: [
        {name: 'analytics', children: [
            {name: 'cluster', children: [
                {name: 'AgglomerativeCluster', value: 3938},
                {name: 'CommunityStructure', value: 3812},
                {name: 'HierarchicalCluster', value: 6714},
                {name: 'MergeEdge', value: 743}
            ]},
            {name: 'graph', children: [
                {name: 'BetweennessCentrality', value: 3534},
                {name: 'LinkDistance', value: 5731},
                {name: 'MaxFlowMinCut', value: 7840},
                {name: 'ShortestPaths', value: 5914},
                {name: 'SpanningTree', value: 3416}
            ]},
            {name: 'optimization', children: [
                {name: 'AspectRatioBanker', value: 7074}
            ]}
        ]},
        {name: 'animate', children: [
            {name: 'Easing', value: 17010},
            {name: 'FunctionSequence', value: 5842},
            {name: 'interpolate', children: [
                {name: 'ArrayInterpolator', value: 1983},
                {name: 'ColorInterpolator', value: 2047},
                {name: 'DateInterpolator', value: 1375},
                {name: 'MatrixInterpolator', value: 2202},
                {name: 'NumberInterpolator', value: 1382}
            ]},
            {name: 'ISchedulable', value: 1041},
            {name: 'Parallel', value: 5176},
            {name: 'Pause', value: 449}
        ]},
        {name: 'data', children: [
            {name: 'converters', children: [
                {name: 'Converters', value: 721},
                {name: 'DelimitedTextConverter', value: 4294}
            ]},
            {name: 'DataUtil', value: 3322}
        ]}
    ]
};
const small = {
    name: 'root',
    children: [
        {name: 'a', value: 10, children: [{name: 'a1', value: 4}, {name: 'a2', value: 6}]},
        {name: 'b', value: 20, children: [{name: 'b1', value: 20}]},
        {name: 'c', value: 5}
    ]
};
const tree = (option, treeData = data) => ({type: 'tree', data: [treeData], ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});

module.exports = {
    treeBasic: animated({series: [tree()]}),
    treeOrient: still({series: [
        tree({left: '2%', top: '4%', width: '44%', height: '42%', orient: 'LR', symbolSize: 5,
            label: {fontSize: 9}}, small),
        tree({left: '54%', top: '4%', width: '44%', height: '42%', orient: 'RL', symbolSize: 5,
            label: {fontSize: 9, position: 'right'}}, small),
        tree({left: '2%', top: '54%', width: '44%', height: '42%', orient: 'TB', symbolSize: 5,
            label: {fontSize: 9, rotate: -90, verticalAlign: 'middle', align: 'right', position: 'top'}}, small),
        tree({left: '54%', top: '54%', width: '44%', height: '42%', orient: 'BT', symbolSize: 5,
            label: {fontSize: 9, position: 'bottom'}}, small)
    ]}),
    treeOrientCompat: still({series: [
        tree({left: '2%', width: '44%', orient: 'horizontal', symbolSize: 5, label: {fontSize: 9}}, small),
        tree({left: '54%', width: '44%', orient: 'vertical', symbolSize: 5, label: {fontSize: 9}}, small)
    ]}),
    treeRadial: still({series: [tree({layout: 'radial', symbolSize: 7, initialTreeDepth: 3})]}),
    treeRadialRotate: still({series: [
        tree({layout: 'radial', symbolSize: 6, label: {rotate: 30, fontSize: 9}}, small)
    ]}),
    treePolyline: still({series: [
        tree({left: '2%', top: '4%', width: '44%', height: '92%', edgeShape: 'polyline', edgeForkPosition: '63%',
            initialTreeDepth: 3, lineStyle: {width: 2}, label: {fontSize: 9}}),
        tree({left: '58%', top: '4%', width: '38%', height: '92%', edgeShape: 'polyline', edgeForkPosition: 20,
            orient: 'TB', symbolSize: 5, label: {fontSize: 9, position: 'top'}}, small)
    ]}),
    treeLeaves: still({series: [tree({
        symbol: 'rect',
        symbolSize: [24, 12],
        leaves: {label: {position: 'right', color: 'red', fontStyle: 'italic'}, itemStyle: {color: 'yellow'}},
        label: {position: 'insideTop', fontSize: 9},
        lineStyle: {color: '#345', curveness: 0.2}
    }, {
        name: 'root',
        children: [
            {name: 'styled', value: 1, symbol: 'diamond', symbolSize: 18,
                itemStyle: {color: '#c23531', borderColor: '#333', borderWidth: 2},
                label: {fontWeight: 'bold'}, lineStyle: {color: 'green', width: 3, curveness: 0.5},
                children: [{name: 'x', value: 2}, {name: 'y', value: 3, symbol: 'triangle'}]},
            {name: 'plain', value: 4, children: [{name: 'z', value: 5}]}
        ]
    })]}),
    treeCollapsed: still({series: [
        tree({left: '2%', width: '44%', initialTreeDepth: -1, label: {fontSize: 9}}, {
            name: 'root',
            children: [
                {name: 'open', collapsed: false, children: [{name: 'o1'}, {name: 'o2'}]},
                {name: 'closed', collapsed: true, children: [{name: 'c1'}, {name: 'c2'}]},
                {name: 'leaf'}
            ]
        }),
        tree({left: '54%', width: '44%', expandAndCollapse: false, initialTreeDepth: 1, label: {fontSize: 9}}, small)
    ]}),
    treeValues: still({series: [tree({label: {formatter: '{b}: {c}', fontSize: 9}}, {
        name: 'root',
        value: [1, 2],
        children: [
            {name: 'pair', value: [3, 4], children: [{name: 'deep', value: [5, 6]}]},
            {name: 'bad', value: NaN},
            {name: 'none'}
        ]
    })]}),
    // (`data: []` is not recorded: upstream itself crashes on it)
    treeEmpty: animated({series: [tree({}, {name: 'only'})]}, {series: [tree()]},
        {series: [tree({animationDurationUpdate: 500}, {name: 'only'})]}),
    treeUpdate: animated({series: [tree({}, small)]},
        {series: [tree({layout: 'radial'}, small)]},
        {series: [tree({layout: 'orthogonal', edgeShape: 'polyline'}, {
            name: 'root',
            children: [
                {name: 'a', value: 10, children: [{name: 'a2', value: 6}, {name: 'a3', value: 1}]},
                {name: 'c', value: 5, children: [{name: 'c1', value: 2}]}
            ]
        })]}),
    treeExpand: {
        steps: [
            ['setOption', {series: [tree({animationDurationUpdate: 500}, small)]}],
            ['frame', 16], ['frame', 800],
            ['dispatchAction', {type: 'treeExpandAndCollapse', seriesIndex: 0, dataIndex: 1}],
            ['frame', 16], ['frame', 300], ['frame', 800],
            ['dispatchAction', {type: 'treeExpandAndCollapse', seriesIndex: 0, dataIndex: 1}],
            ['frame', 16], ['frame', 300], ['frame', 800]
        ]
    },
    treeActions: {
        steps: [
            ['setOption', {animation: false, series: [tree({
                initialTreeDepth: 3,
                emphasis: {focus: 'ancestor', itemStyle: {borderColor: 'red', borderWidth: 2}, label: {fontSize: 14}},
                blur: {itemStyle: {opacity: 0.2}, lineStyle: {opacity: 0.2}}
            })]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 5}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'descendant'}}]}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 1}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'relative'}}]}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    treeRoam: {
        steps: [
            ['setOption', {animation: false, series: [tree({roam: true, nodeScaleRatio: 0.6}, small)]}],
            ['frame', 16],
            ['dispatchAction', {type: 'treeRoam', seriesIndex: 0, zoom: 1.6, originX: 200, originY: 150}],
            ['frame', 16],
            ['dispatchAction', {type: 'treeRoam', seriesIndex: 0, dx: 40, dy: -20}],
            ['frame', 16],
            ['dispatchAction', {type: 'treeRoam', seriesIndex: 0, zoom: 0.5, originX: 120, originY: 80}],
            ['frame', 16]
        ]
    },
    treeWheel: {
        steps: [
            ['setOption', {animation: false, series: [tree({roam: true, scaleLimit: {min: 0.5, max: 2}}, small)]}], ['frame', 16],
            ['mouse', 'mousewheel', 250, 200, {zrDelta: 1}], ['frame', 16], ['mouse', 'mousewheel', 250, 200, {zrDelta: 5}], ['frame', 16],
            ['mouse', 'mousewheel', 200, 150, {zrDelta: -2}], ['frame', 16], ['pinch', 200, 150, 1.4], ['frame', 16],
            ['mouse', 'mousedown', 300, 20], ['mouse', 'mousemove', 310, 40], ['mouse', 'mousemove', 360, 60],
            ['mouse', 'mouseup', 360, 60], ['frame', 16]
        ]
    },
    treeTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [tree({name: 'Tree'})]}], ['frame', 16],
            ...[0, 1, 4, 8].flatMap(dataIndex => [
                ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex}], ['frame', 16], ['frame', 300]
            ]),
            ['setOption', {tooltip: {formatter: p => p.treeAncestors.map(i => i.name + i.dataIndex).join('/') + ' ' + p.collapsed}}],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 3}], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    treeOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'tree', data: [{name: 'a', children: [{name: 'b'}, {name: 'c', children: [{name: 'd'}]}]}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    treeOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'tree', data: [{name: 'a', children: [{name: 'b'}, {name: 'c', children: [{name: 'd'}]}]}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
