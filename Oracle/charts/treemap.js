'use strict';

const data = [
    {name: 'nodeA', value: 10, children: [
        {name: 'nodeAa', value: 4},
        {name: 'nodeAb', value: 6, children: [{name: 'nodeAb1', value: 3}, {name: 'nodeAb2', value: 2}, {name: 'nodeAb3', value: 1}]}
    ]},
    {name: 'nodeB', value: 20, children: [
        {name: 'nodeBa', value: 20, children: [{name: 'nodeBa1', value: 14}, {name: 'nodeBa2', value: 6}]}
    ]},
    {name: 'nodeC', children: [{name: 'nodeCa', value: 5}, {name: 'nodeCb', value: 3}, {name: 'nodeCc', value: 0.02}]},
    {name: 'nodeD', value: 4}
];
const treemap = (option, items = data) => ({type: 'treemap', data: items, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ['frame', 16], ['frame', 400], ['frame', 700]])
});
const levels = [
    {itemStyle: {borderColor: '#777', borderWidth: 0, gapWidth: 1}, upperLabel: {show: false}},
    {itemStyle: {borderColor: '#555', borderWidth: 5, gapWidth: 1}, emphasis: {itemStyle: {borderColor: '#ddd'}}},
    {colorSaturation: [0.35, 0.5], itemStyle: {borderWidth: 5, gapWidth: 1, borderColorSaturation: 0.6}}
];
const click = (x, y) => [['mouse', 'mousedown', x, y], ['mouse', 'mouseup', x, y], ['mouse', 'click', x, y]];

module.exports = {
    treemapBasic: animated({series: [treemap()]}),
    treemapLevels: still({series: [treemap({name: 'Disk', visibleMin: 300, upperLabel: {show: true, height: 30}, levels,
        label: {show: true, formatter: '{b}'}, itemStyle: {borderColor: '#fff'}})]}),
    treemapStyles: still({series: [treemap({
        left: 10, top: '5%', width: '80%', height: 300, squareRatio: 3, sort: 'asc', visibleMin: 1,
        itemStyle: {borderWidth: 3, gapWidth: 4, borderColor: '#333', borderRadius: [4, 8], shadowBlur: 4, shadowColor: '#999'},
        label: {position: 'insideTopLeft', formatter: p => p.name + '\n' + p.value + '/' + p.treePathInfo.length, rotate: 10},
        breadcrumb: {left: 5, bottom: 2, height: 18, emptyItemWidth: 40, itemStyle: {color: '#fee', borderColor: 'red',
            borderWidth: 1, textStyle: {fontSize: 10, color: 'blue'}}}
    }, [
        {name: 'styled', value: 5, itemStyle: {color: 'green', borderColor: 'yellow', borderWidth: 6}, label: {fontSize: 20},
            cursor: 'pointer', children: [{name: 's1', value: 2}, {name: 's2', value: 3, itemStyle: {color: '#abcdef'}}]},
        {name: 'plain, with a name that is much too long for its place in the treemap', value: 2},
        {name: 'faded', value: 3, itemStyle: {opacity: 0.5}, color: ['#123456', '#fedcba'],
            children: [{name: 'f1', value: 1}, {name: 'f2', value: 1}, {name: 'f3', value: 1}]}
    ])]}),
    treemapNoSort: still({series: [
        treemap({left: 0, width: '48%', sort: false, breadcrumb: {show: false}}),
        treemap({right: 0, width: '48%', sort: 'asc', childrenVisibleMin: 9000, visibleMin: 2000, breadcrumb: {right: 0, left: 'auto'}})
    ]}),
    treemapMapping: still({series: [
        treemap({left: 0, width: '30%', visualDimension: 1, visualMin: -50, visualMax: 200, breadcrumb: {show: false},
            levels: [{color: ['#942e38', '#aaa', '#269f3c'], colorMappingBy: 'value', itemStyle: {gapWidth: 2, borderWidth: 2}}]
        }, [{name: 'a', value: [10, -40, 1]}, {name: 'b', value: [6, 100, 2]},
            {name: 'c', value: [4, 30], children: [{name: 'c1', value: [3, 180]}, {name: 'c2', value: [1, 0]}]}]),
        treemap({left: '34%', width: '30%', colorMappingBy: 'id', color: ['#c23531', '#2f4554', '#61a0a8'], breadcrumb: {show: false},
            levels: [{}, {colorAlpha: [0.3, 1]}, {colorSaturation: [0.2, 0.7]}]}),
        treemap({left: '68%', width: '30%', breadcrumb: {show: false}, colorMappingBy: 'value', visualDimension: 'value',
            levels: [{color: ['red', 'blue']}, {color: 'none', itemStyle: {borderColorSaturation: 0.9, borderWidth: 4, colorAlpha: 0.5}},
                {itemStyle: {colorSaturation: 0.3}}]})
    ]}),
    treemapWrongData: still({series: [
        treemap({left: 0, width: '45%'}, [
            {name: 'none'}, {name: 'nan', value: NaN}, {name: 'null', value: null}, {name: 'negative', value: -4},
            {name: 'good', value: 7}, {name: 'dash', value: '-'}, {value: 4}, {name: 'text', value: '3'},
            {name: 'parent', value: 'x', children: [{name: 'p1', value: 2}, {name: 'p2'}]}
        ]),
        treemap({left: '55%', width: '45%'}, [])
    ]}),
    treemapEmpty: animated({series: [treemap({}, [])]}, {series: [treemap()]}, {series: [treemap({}, [{name: 'zero', value: 0}])]}),
    treemapUpdate: animated(
        {series: [treemap({animationDurationUpdate: 800, levels})]},
        {series: [treemap({}, [
            {name: 'nodeA', children: [{name: 'nodeAa', value: 14}, {name: 'nodeAc', value: 5}]},
            {name: 'nodeC', children: [{name: 'nodeCa', value: 5}]},
            {name: 'nodeE', value: 6}
        ])]},
        {series: [{label: {color: 'red'}, top: 100}]}
    ),
    treemapLegend: animated(
        {legend: {}, series: [treemap({name: 'one', left: 0, width: '48%'}), treemap({name: 'two', right: 0, width: '48%'})]},
        {legend: {selected: {one: false}}},
        {legend: {selected: {one: true}}}
    ),
    treemapDrillDown: {
        steps: [
            ['setOption', {series: [treemap({name: 'root', leafDepth: 1, animationDurationUpdate: 600})]}], ['frame', 16],
            ...click(200, 150), ['frame', 16], ['frame', 300], ['frame', 700],
            ...click(200, 150), ['frame', 16], ['frame', 300], ['frame', 700],
            // The breadcrumb
            ...click(275, 370), ['frame', 16], ['frame', 300], ['frame', 700],
            ['dispatchAction', {type: 'treemapRootToNode', seriesIndex: 0, targetNodeId: 'nodeC'}], ['frame', 16], ['frame', 800],
            ['dispatchAction', {type: 'treemapRootToNode', seriesIndex: 0, targetNode: 'nodeA'}], ['frame', 16], ['frame', 800],
            ['setOption', {series: [{leafDepth: 2}]}], ['frame', 16], ['frame', 800]
        ]
    },
    treemapLinks: {
        steps: [
            ['setOption', {animation: false, series: [treemap({nodeClick: 'link', left: 0, top: 0, right: 0, bottom: 0}, [
                {name: 'a', value: 1, link: 'https://a.example/'}, {name: 'b', value: 1, link: 'b', target: 'self'}, {name: 'c', value: 1},
                {name: 'd', value: 1, link: 'd', target: 'blank'}
            ])]}], ['frame', 16],
            ...[[100, 100], [100, 300], [500, 100], [500, 300]].flatMap(place => [...click(...place), ['frame', 16]])
        ]
    },
    treemapZoomToNode: {
        steps: [
            ['setOption', {series: [treemap({animationDurationUpdate: 500, zoomToNodeRatio: 0.5})]}], ['frame', 16],
            ...click(60, 100), ['frame', 16], ['frame', 200],
            // Not while it is animating
            ...click(400, 200), ['frame', 400],
            ...click(300, 200), ['frame', 16], ['frame', 600],
            ['mouse', 'mousedown', 300, 200], ['mouse', 'mousemove', 310, 210], ['mouse', 'mousemove', 360, 180],
            ['mouse', 'mouseup', 360, 180], ['frame', 16], ['frame', 16]
        ]
    },
    treemapRoam: {
        steps: [
            ['setOption', {series: [treemap({levels, roam: 'move', nodeClick: false})]}], ['frame', 16],
            ['dispatchAction', {type: 'treemapRender', seriesIndex: 0, rootRect: {x: -100, y: -80, width: 1000, height: 600}}], ['frame', 16],
            ['dispatchAction', {type: 'treemapMove', seriesIndex: 0, rootRect: {x: 300, y: -80, width: 1000, height: 600}}], ['frame', 16],
            ['dispatchAction', {type: 'treemapRender', seriesIndex: 0, rootRect: {x: 0, y: 0, width: 90000, height: 60000}}], ['frame', 16],
            ['dispatchAction', {type: 'treemapRender', seriesIndex: 0, rootRect: {x: 0, y: 0, width: 9, height: 6}}], ['frame', 16],
            ...click(200, 150), ['frame', 16],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    treemapWheel: {
        steps: [
            ['setOption', {series: [treemap({levels, roam: true, scaleLimit: {min: 0.5, max: 3}, animationDurationUpdate: 300})]}],
            ['frame', 16],
            ['mouse', 'mousewheel', 250, 200, {zrDelta: 1}], ['frame', 16], ['frame', 400],
            ['mouse', 'mousewheel', 250, 200, {zrDelta: 5}], ['frame', 16], ['frame', 400],
            ['mouse', 'mousewheel', 100, 100, {zrDelta: -2}], ['frame', 16], ['frame', 400],
            ['pinch', 200, 150, 1.4], ['frame', 16], ['frame', 400],
            ['setOption', {series: [{roam: 'move'}]}], ['frame', 400],
            ['mouse', 'mousewheel', 250, 200, {zrDelta: 5}], ['frame', 16]
        ]
    },
    treemapHighlight: {
        steps: [
            ['setOption', {animation: false, series: [treemap({
                upperLabel: {show: true}, levels, blur: {itemStyle: {opacity: 0.2}, label: {opacity: 0.3}},
                emphasis: {focus: 'descendant', label: {fontSize: 16}, itemStyle: {color: 'red', borderColor: 'blue', shadowBlur: 5}}
            })]}],
            ['frame', 16],
            ['mouse', 'mousemove', 250, 200], ['frame', 16],
            ['mouse', 'mousemove', 5, 5], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'nodeB'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'nodeB'}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'ancestor'}, selectedMode: 'multiple', select: {itemStyle: {color: 'lime'}}}]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'nodeBa1'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'nodeBa1'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'nodeD'}], ['frame', 16],
            // The breadcrumb
            ['mouse', 'mousemove', 290, 370], ['frame', 16],
            ['setOption', {series: [{emphasis: {disabled: true}}]}], ['frame', 16],
            ['mouse', 'mousemove', 250, 200], ['frame', 16]
        ]
    },
    treemapTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [treemap({name: 'Disk'})]}], ['frame', 16],
            ['mouse', 'mousemove', 250, 200], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: p => p.treePathInfo.map(i => i.name).join('/') + ' ' + p.value}}], ['frame', 16],
            ['mouse', 'mousemove', 100, 100], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    treemapOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'treemap', data: [{name: 'a', value: 5}, {name: 'b', value: 9, children: [{name: 'c', value: 4}, {name: 'd', value: 5}]}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    treemapOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'treemap', data: [{name: 'a', value: 5}, {name: 'b', value: 9, children: [{name: 'c', value: 4}, {name: 'd', value: 5}]}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
