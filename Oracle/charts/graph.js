'use strict';

const nodes = [
    {name: 'A', x: 0, y: 0, value: 10}, {name: 'B', x: 200, y: 20, value: 20}, {name: 'C', x: 120, y: 160, value: 30},
    {name: 'D', x: 20, y: 120, value: 5}, {name: 'E', x: 260, y: 140}
];
const links = [
    {source: 'A', target: 'B', value: 4}, {source: 'B', target: 'C', value: 1}, {source: 'C', target: 'A', value: 2},
    {source: 'A', target: 'D'}, {source: 'E', target: 'C', value: 9}
];
/** Several edges between the same nodes in both directions, and one from a node to itself */
const many = [
    {source: 'A', target: 'B'}, {source: 'A', target: 'B'}, {source: 'B', target: 'A'}, {source: 'A', target: 'B'},
    {source: 'B', target: 'C'}, {source: 'C', target: 'B'}, {source: 'C', target: 'D'}, {source: 'D', target: 'E'}, {source: 'D', target: 'E'},
    {source: 'A', target: 'A'}, {source: 'A', target: 'A'}
];
const categories = [{name: 'one'}, {name: 'two', itemStyle: {color: '#f80'}, symbol: 'diamond', symbolSize: 24}, {name: 'three', value: 3, label: {show: true, color: 'red'}}];
const inCategories = nodes.map((node, i) => ({...node, category: [0, 1, 2, 'two', undefined][i]}));
const graph = option => ({type: 'graph', data: nodes, links, ...option});
const placeless = nodes.map(({x, y, ...node}) => node);
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const drag = (from, ...path) => [
    ['mouse', 'mousemove', ...from], ['mouse', 'mousedown', ...from],
    ...path.flatMap(to => [['mouse', 'mousemove', ...to], ['frame', 16]]),
    ['mouse', 'mouseup', ...path[path.length - 1]], ['frame', 16]
];

module.exports = {
    graphBasic: animated({series: [graph()]}),
    graphStyles: still({color: ['#c23531', '#2f4554'], series: [graph({
        symbol: 'roundRect', symbolSize: [40, 20], edgeSymbol: ['circle', 'arrow'], edgeSymbolSize: [4, 10], left: 20, top: 30, width: 300, height: 200,
        itemStyle: {borderColor: '#333', borderWidth: 1}, lineStyle: {color: 'source', width: 3, curveness: 0.3, opacity: 0.8},
        label: {show: true, position: 'inside', formatter: '{b}:{c}'}, edgeLabel: {show: true, formatter: '{c}', fontSize: 10},
        data: nodes.map((node, i) => i === 1 ? {...node, symbol: 'emptyTriangle', symbolSize: 50, symbolRotate: 30, itemStyle: {color: 'red'}, label: {position: 'top'}} : node),
        links: links.map((link, i) => [
            {...link, lineStyle: {color: 'target', curveness: 0}, label: {show: true, position: 'start', formatter: '{b}'}, symbol: ['none', 'pin'], symbolSize: [10, 20]},
            {...link, symbol: 'diamond', symbolSize: 12, lineStyle: {type: 'dashed'}}, {...link, label: {show: false}}
        ][i] || link)
    })]}),
    graphStraightArrows: still({series: [graph({edgeSymbol: ['none', 'arrow'], symbolSize: 30, zoom: 1.4, nodeScaleRatio: 0.2, center: ['40%', '60%']})]}),
    graphOldNames: still({series: [{type: 'graph', nodes: [{id: 'one', name: 'x', x: 1, y: 2}, {name: 'y', x: 3, y: 3}, {x: 5, y: 1}], edges: [
        {source: 0, target: 1, label: {show: true}}, {source: 'one', target: 2}, {source: 'y', target: 'nobody'}
    ]}]}),
    graphPlaceless: still({series: [graph({data: [...nodes, {name: 'F'}], links: [...links, {source: 'F', target: 'A'}]})]}),
    graphOnePoint: still({series: [graph({data: [{name: 'A', x: 5, y: 5}], links: []})]}),
    graphOneColumn: still({series: [graph({data: [{name: 'A', x: 5, y: 5}, {name: 'B', x: 5, y: 50}], preserveAspect: true, preserveAspectAlign: 'left'})]}),
    graphPreserveAspect: still({series: [graph({left: 10, right: 10, top: 10, bottom: 10, preserveAspect: 'contain', preserveAspectVerticalAlign: 'top'})]}),
    graphEmpty: animated({series: [graph({data: [], links: []})]}, {series: [graph()]}, {series: [graph({data: [], links: []})]}),
    ...Object.fromEntries([true, 3, [0, 0.3, 0.6, 0.9], [0.1, 0.5]].flatMap((autoCurveness, i) => ['none', 'circular', 'force'].map(layout => [
        `graphAutoCurveness${i}${layout}`,
        still({series: [graph({autoCurveness, layout, links: many, edgeSymbol: ['none', 'arrow'], force: {layoutAnimation: false, repulsion: 200}})]})
    ]))),
    graphManyEdges: still({series: [graph({
        autoCurveness: true, links: Array.from({length: 26}, (_, i) => ({source: i % 3 ? 'A' : 'B', target: i % 3 ? 'B' : 'A'}))
    })]}),
    graphUpdate: animated(
        {series: [graph({animationDurationUpdate: 600})]},
        {series: [{data: [nodes[0], {...nodes[1], x: 100}, {name: 'F', x: 50, y: 200}, {...nodes[2], symbol: 'rect'}], links: [links[0], {source: 'F', target: 'B'}]}]},
        {series: [{edgeSymbol: ['none', 'arrow'], symbolSize: 30, lineStyle: {curveness: 0.2, width: 4}, zoom: 1.5}]},
        {series: [{layout: 'circular'}]}, {series: [{layout: 'none', edgeSymbol: 'none'}]}
    ),
    graphCategories: animated(
        {legend: {}, series: [graph({name: 'Things', categories, data: inCategories, lineStyle: {color: 'source'}})]},
        {legend: {selected: {one: false}}}, {legend: {selected: {one: false, two: false}}}, {legend: {selected: {one: true, two: true}}},
        {series: [{categories: [{name: 'one', itemStyle: {color: 'green'}}, {name: 'two'}]}]}
    ),
    graphCategoriesCircular: animated(
        {legend: {data: ['one', 'two', 'three']}, series: [graph({layout: 'circular', categories, data: inCategories, autoCurveness: true, links: many})]},
        {legend: {selected: {two: false}}}
    ),
    graphCategoriesOfTwo: still({legend: [{data: ['one']}, {data: ['two', 'three', 'one'], top: 30, selected: {three: false}}], series: [
        graph({categories, data: inCategories, left: 20, width: 250}), graph({categories: [{name: 'three'}, {name: 'four'}, {}], data: inCategories, left: 320, width: 250})
    ]}),
    graphCircular: animated({series: [graph({
        layout: 'circular', circular: {rotateLabel: true}, label: {show: true, position: 'right'}, lineStyle: {curveness: 0.3, color: 'source'},
        symbolSize: value => value
    })]}, {series: [{circular: {rotateLabel: false}, label: {rotate: 45}}]}),
    graphCircularSizes: still({series: [graph({layout: 'circular', data: nodes.map((node, i) => ({...node, symbolSize: [10, [20, 60], 400, -5, 'x'][i]}))})]}),
    graphForce: still({series: [graph({layout: 'force', force: {layoutAnimation: false}, data: placeless})]}),
    graphForceOptions: still({series: [graph({
        layout: 'force', force: {layoutAnimation: false, initLayout: 'circular', repulsion: [50, 400], edgeLength: [30, 120], gravity: 0.3, friction: 0.4},
        lineStyle: {curveness: 0.2}, links: links.map((link, i) => i === 1 ? {...link, ignoreForceLayout: true} : link),
        data: nodes.map((node, i) => i ? node : {...node, x: 100, y: 100, fixed: true}), edgeSymbol: ['circle', 'arrow']
    })]}),
    graphForceSomePlaces: still({series: [graph({
        layout: 'force', force: {layoutAnimation: false, repulsion: 100, edgeLength: 50}, data: placeless.map((node, i) => i === 1 ? {...node, x: 300, y: 200, fixed: true} : node)
    })]}),
    graphForceSamePlace: still({series: [graph({layout: 'force', force: {layoutAnimation: false}, data: placeless.map(node => ({...node, x: 300, y: 200}))})]}),
    graphForceAnimation: {
        steps: [
            ['setOption', {series: [graph({layout: 'force', force: {repulsion: 100, edgeLength: [20, 80]}, data: placeless, links, roam: true, label: {show: true}})]}],
            ['frame', 16], ['timers', 16], ['frame', 0], ['timers', 100], ['frame', 0], ['timers', 1000], ['frame', 0],
            ['setOption', {series: [{data: [...placeless, {name: 'F'}], links: [...links, {source: 'F', target: 'A'}]}]}],
            ['frame', 16], ['timers', 200], ['frame', 0], ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, zoom: 1.5, originX: 200, originY: 100}], ['frame', 16],
            ['timers', 20000], ['frame', 16], ['timers', 100], ['frame', 16],
            ['setOption', {series: [{layout: 'circular'}]}], ['frame', 16], ['timers', 100], ['frame', 400]
        ]
    },
    graphForceLegend: {
        steps: [
            ['setOption', {legend: {}, series: [graph({layout: 'force', categories, data: inCategories, force: {repulsion: 300}})]}],
            ['frame', 16], ['timers', 500], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'one'}], ['frame', 16], ['timers', 300], ['frame', 300],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'one'}], ['frame', 16], ['timers', 300], ['frame', 300]
        ]
    },
    graphDrag: {
        steps: [
            ['setOption', {animation: false, series: [graph({draggable: true, symbolSize: 30, edgeSymbol: ['none', 'arrow'], lineStyle: {curveness: 0.1}})]}], ['frame', 16],
            ...drag([60, 52], [90, 70], [200, 150]), ...drag([429, 89], [400, 120], [300, 300]), ['mouse', 'mousemove', 5, 5], ['frame', 16], ['setOption', {series: [{symbolSize: 20}]}], ['frame', 16]
        ]
    },
    graphDragCircular: {
        steps: [
            ['setOption', {animation: false, series: [graph({layout: 'circular', draggable: true, symbolSize: 30, circular: {rotateLabel: true}, label: {show: true}})]}], ['frame', 16],
            ...drag([419, 287], [400, 330], [330, 380]), ...drag([254, 340], [200, 300], [100, 200]),
            ['setOption', {series: [{symbolSize: 20}]}], ['frame', 16]
        ]
    },
    graphDragForce: {
        steps: [
            ['setOption', {series: [graph({layout: 'force', draggable: true, symbolSize: 60, force: {repulsion: 1000, edgeLength: 100, friction: 0.1}})]}],
            ['frame', 16], ['timers', 8000], ['frame', 16],
            ['mouse', 'mousemove', 169, 138], ['mouse', 'mousedown', 169, 138], ['mouse', 'mousemove', 200, 160], ['frame', 16], ['timers', 50], ['frame', 16],
            ['mouse', 'mousemove', 300, 260], ['timers', 200], ['frame', 16], ['mouse', 'mouseup', 300, 260], ['timers', 200], ['frame', 16], ['timers', 9000], ['frame', 16]
        ]
    },
    graphHighlight: {
        steps: [
            ['setOption', {animation: false, legend: {}, series: [graph({
                categories, data: inCategories, symbolSize: 30, emphasis: {focus: 'adjacency', itemStyle: {color: 'red'}, lineStyle: {width: 6}, label: {fontSize: 16}},
                blur: {itemStyle: {opacity: 0.1}, lineStyle: {opacity: 0.05}}, edgeSymbol: ['none', 'arrow']
            })]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'B'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'B'}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataType: 'edge', dataIndex: 1}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataType: 'edge', dataIndex: 1}], ['frame', 16],
            ['mouse', 'mousemove', 60, 52], ['frame', 16], ['mouse', 'mousemove', 245, 71], ['frame', 16], ['mouse', 'mousemove', 1, 1], ['frame', 16],
            ['dispatchAction', {type: 'focusNodeAdjacency', seriesIndex: 0, dataIndex: 1}], ['frame', 16],
            ['dispatchAction', {type: 'unfocusNodeAdjacency', seriesIndex: 0}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'self', scale: 2}, selectedMode: 'multiple', select: {itemStyle: {borderWidth: 3}}}]}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, name: 'A'}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, name: 'A'}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'C'}], ['frame', 16], ['resize', 300, 200], ['frame', 16],
            ['dispatchAction', {type: 'highlight', legendIndex: 0, name: 'two'}], ['frame', 16]
        ]
    },
    graphRoam: {
        steps: [
            ['setOption', {animation: false, series: [graph({roam: true, edgeSymbol: ['none', 'arrow'], symbolSize: 20, label: {show: true}, scaleLimit: {min: 0.5, max: 3}, labelLayout: {hideOverlap: true}})]}], ['frame', 16],
            ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, zoom: 1.6, originX: 200, originY: 150}], ['frame', 16],
            ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, dx: 40, dy: -20}], ['frame', 16],
            ['mouse', 'mousewheel', 300, 200, {zrDelta: -1}], ['frame', 16], ['pinch', 300, 200, 1.4], ['frame', 16],
            ['mouse', 'mousedown', 300, 100], ['mouse', 'mousemove', 310, 110], ['mouse', 'mousemove', 360, 130], ['mouse', 'mouseup', 360, 130], ['frame', 16],
            ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, zoom: 100, originX: 200, originY: 150}], ['frame', 16],
            ['setOption', {series: [{zoom: 1, center: ['40%', '50%']}]}], ['frame', 16], ['setOption', {series: [{roam: 'move', zoom: 2, nodeScaleRatio: 0.2}]}], ['frame', 16],
            ['mouse', 'mousewheel', 300, 200, {zrDelta: 1}], ['frame', 16]
        ]
    },
    graphRoamAnimation: animated({series: [graph({zoom: 1})]}, {series: [{zoom: 2, center: [100, 100]}]}, {series: [{zoom: 0.5, left: 100}]}),
    graphCartesian: animated(
        {xAxis: {type: 'category', data: ['x', 'y', 'z']}, yAxis: {}, series: [{
            type: 'graph', layout: 'none', coordinateSystem: 'cartesian2d', symbolSize: 20, label: {show: true}, edgeSymbol: ['circle', 'arrow'],
            data: [10, 30, 20], links: [{source: 0, target: 1}, {source: 1, target: 2}], draggable: true
        }]},
        {series: [{data: [5, '-', 40], links: [{source: 0, target: 1}, {source: 0, target: 2}]}]}
    ),
    graphOnCalendar: animated({calendar: {range: '2017-02', cellSize: 40, left: 40, top: 60}, series: [{
        type: 'graph', coordinateSystem: 'calendar', calendarIndex: 0, edgeSymbol: ['none', 'arrow'], symbolSize: 15, label: {show: true, formatter: '{c}'},
        data: [['2017-02-01', 260], ['2017-02-08', 200], ['2017-02-18', 279], ['2017-03-20', 1]], links: [{source: 0, target: 1}, {source: 1, target: 2}, {source: 2, target: 3}]
    }]}),
    graphOnMatrix: still({matrix: {x: {data: ['a', 'b', 'c']}, y: {data: ['u', 'v']}}, series: [
        {type: 'graph', coordinateSystem: 'matrix', symbolSize: 20, data: [['a', 'u', 1], ['b', 'v', 2], ['c', 'u', 3]], links: [{source: 0, target: 1}, {source: 1, target: 2}], lineStyle: {curveness: 0.2}},
        graph({coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['c', 'v'], roam: true})
    ]}),
    graphConvert: {steps: [
        ['setOption', {animation: false, series: [graph({zoom: 1.5, center: [100, 100]})]}], ['frame', 16],
        ['convert', 'convertToPixel', {seriesIndex: 0}, [120, 160]], ['convert', 'convertFromPixel', {seriesIndex: 0}, [300, 200]],
        ['convert', 'containPixel', {seriesIndex: 0}, [300, 200]], ['convert', 'containPixel', {seriesIndex: 0}, [-900, 200]], ['frame', 16]
    ]},
    graphTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [graph({name: 'Net', symbolSize: 30, lineStyle: {width: 6}})]}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, name: 'B'}], ['frame', 16], ['frame', 300],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataType: 'edge', dataIndex: 0}], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 60, 52], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: p => p.dataType + ' ' + p.name + ' ' + p.value}}], ['frame', 16],
            ['mouse', 'mousemove', 245, 71], ['frame', 16], ['frame', 300], ['mouse', 'mousemove', 429, 89], ['frame', 16], ['frame', 300]
        ]
    },
    graphRemove: animated({legend: {}, series: [graph({name: 'one', roam: true}), {type: 'line', name: 'two', data: [1]}], xAxis: {}, yAxis: {}},
        {legend: {selected: {one: false}}}, {legend: {selected: {one: true}}}, {series: [{type: 'graph', name: 'one', layout: 'circular'}]}),
    /** Laid out in a cell of a matrix, and in one of a calendar */
    graphInMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'graph', data: [{name: 'a', x: 0, y: 0}, {name: 'b', x: 30, y: 40}], links: [{source: 'a', target: 'b'}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    graphInCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'graph', data: [{name: 'a', x: 0, y: 0}, {name: 'b', x: 30, y: 40}], links: [{source: 'a', target: 'b'}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    graphOnPolar: {
        steps: [
            ['setOption', {
                animation: false, polar: {}, angleAxis: {max: 10}, radiusAxis: {max: 10},
                series: [{type: 'graph', coordinateSystem: 'polar', data: [[2, 3], [5, 6], {name: 'c', value: [8, 1]}], links: [{source: 0, target: 1}, {source: 1, target: 'c'}]}]
            }],
            ['frame', 16], ['setOption', {angleAxis: {startAngle: 0}}], ['frame', 16]
        ]
    }
};
