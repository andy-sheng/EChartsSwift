'use strict';

const frames = (...times) => times.map(ms => ['frame', ms]);
const nodes = [
    {name: 'a', x: 0, y: 0, value: 10}, {name: 'b', x: 200, y: 40, value: 20, symbol: 'rect'}, {name: 'c', x: 120, y: 160, value: 30, symbolSize: [30, 14]},
    {name: 'd', x: 320, y: 200, value: 5, symbol: 'diamond', symbolRotate: 30}, {name: 'e', x: 40, y: 260, value: 15, itemStyle: {color: 'red', borderColor: 'black', borderWidth: 2}}
];
const links = [{source: 'a', target: 'b'}, {source: 'b', target: 'c'}, {source: 'c', target: 'd'}, {source: 'e', target: 'a', lineStyle: {width: 4, color: 'blue'}}];
const graph = option => ({type: 'graph', roam: true, symbolSize: 24, data: nodes, links, ...option});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const interact = (option, ...steps) => ({steps: [['setOption', {animation: false, ...option}], ...frames(16), ...steps]});
const wheel = (x, y, zrDelta) => [['mouse', 'mousewheel', x, y, {zrDelta}], ...frames(16)];
const drag = (...points) => [
    ['mouse', 'mousemove', ...points[0]], ['mouse', 'mousedown', ...points[0]],
    ...points.slice(1).flatMap(point => [['mouse', 'mousemove', ...point], ...frames(16)]),
    ['mouse', 'mouseup', ...points[points.length - 1]], ...frames(16)
];
const act = action => [['dispatchAction', action], ...frames(16, 300)];

module.exports = {
    thumbnail: {steps: [['setOption', {thumbnail: {}, series: [graph()]}], ...frames(16, 300, 1500), ['setOption', {series: [{data: nodes.slice(1)}]}], ...frames(16, 300, 1500)]},
    thumbnailLayouts: still(
        {thumbnail: {left: 10, top: 20, width: 200, height: 100}, series: [graph({layout: 'circular', lineStyle: {curveness: 0.3}})]},
        {thumbnail: {left: null, top: null, right: 30, bottom: '10%', width: '30%', height: '40%'}},
        {series: [{layout: 'none', edgeSymbol: ['circle', 'arrow'], lineStyle: {curveness: 0}}]},
        {series: [{zoom: 2, center: [100, 100]}]},
        {series: [{left: 0, top: 0, width: 300, height: 300, zoom: 1, center: null}]}
    ),
    thumbnailStyles: still(
        {
            backgroundColor: '#eee',
            thumbnail: {
                itemStyle: {borderColor: 'red', borderWidth: 6, borderRadius: 10, shadowBlur: 5, shadowColor: 'black'},
                windowStyle: {color: 'green', borderColor: 'blue', borderWidth: 3, opacity: 0.5, borderRadius: [5, 0]}, z: 3, zlevel: 1
            },
            series: [graph({zoom: 1.5})]
        },
        {thumbnail: {itemStyle: {color: 'yellow', borderWidth: 0}, z: 20}},
        {thumbnail: {show: false}},
        {thumbnail: {show: true}}
    ),
    thumbnailTargets: still(
        {thumbnail: {seriesIndex: 1}, series: [graph({data: nodes.slice(0, 2), links: []}), graph({id: 'other', color: ['green']})]},
        {thumbnail: {seriesIndex: 0}},
        {thumbnail: {seriesIndex: null, seriesId: 'other'}},
        {thumbnail: [{}, {seriesId: 'other', left: 1, right: null}]}
    ),
    thumbnailWithoutGraph: still(
        {thumbnail: {}, series: [{type: 'pie', data: [1, 2]}]},
        // (Upstream fails with a `seriesIndex` of another series.)
        {series: [{type: 'pie'}, graph()]}
    ),
    thumbnailOnCoordSys: still(
        {thumbnail: {}, xAxis: {}, yAxis: {}, series: [graph({coordinateSystem: 'cartesian2d', data: [{name: 'a', value: [1, 2]}, {name: 'b', value: [3, 4]}], links: []})]}
    ),
    thumbnailOnMatrix: still({
        matrix: {x: {data: ['A', 'B']}, y: {data: ['a', 'b']}},
        thumbnail: {coordinateSystem: 'matrix', coord: ['B', 'b'], left: 5, right: 5, top: 5, bottom: 5, width: null, height: null},
        series: [graph({coordinateSystemUsage: 'box', coordinateSystem: 'matrix', coord: ['A', 'a']})]
    }),
    thumbnailRoamGraph: interact(
        {thumbnail: {}, series: [graph()]},
        ...wheel(200, 150, 1), ...wheel(200, 150, 1), ...drag([200, 200], [230, 170], [280, 120]), ...wheel(200, 100, -1),
        ...act({type: 'graphRoam', seriesIndex: 0, dx: 40, dy: -30}), ...act({type: 'graphRoam', seriesIndex: 0, zoom: 1.4, originX: 100, originY: 90})
    ),
    thumbnailRoam: interact(
        {thumbnail: {}, series: [graph()]},
        ...wheel(520, 340, 1), ...wheel(520, 340, -1), ...wheel(560, 370, -1), ...drag([520, 350], [530, 355], [560, 380], [400, 200]),
        ['setOption', {series: [{roam: false}]}], ...frames(16), ...wheel(520, 340, 1),
        ['setOption', {series: [{roam: 'move'}]}], ...frames(16), ...wheel(520, 340, 1), ...drag([520, 350], [530, 355])
    ),
    thumbnailRoamLimit: interact(
        {thumbnail: {width: '40%', height: '40%'}, series: [graph({scaleLimit: {min: 0.8, max: 2}, nodeScaleRatio: 0.2})]},
        ...wheel(450, 300, 1), ...wheel(450, 300, -1), ...wheel(450, 300, -1), ...wheel(450, 300, -1), ...wheel(450, 300, 1)
    ),
    thumbnailForce: {
        steps: [
            ['setOption', {thumbnail: {}, series: [graph({layout: 'force', data: nodes.map(({name}) => ({name})), force: {friction: 0.2}})]}],
            ...frames(16), ...[1, 2, 3].flatMap(() => [['timers', 16], ...frames(16)]), ...wheel(520, 340, 1),
            ['timers', 3000], ...frames(16), ...wheel(520, 340, -1), ['setOption', {series: [{force: {layoutAnimation: false}}]}], ...frames(16)
        ]
    },
    thumbnailDragNode: interact(
        {thumbnail: {}, series: [graph({draggable: true})]},
        ...drag([349, 89], [320, 90], [350, 160]), ...act({type: 'highlight', seriesIndex: 0, dataIndex: 1})
    ),
    thumbnailHover: interact(
        {thumbnail: {}, tooltip: {}, series: [graph({emphasis: {focus: 'adjacency'}})]},
        ['mouse', 'mousemove', 525, 350], ...frames(16, 300), ['mouse', 'mousemove', 349, 90], ...frames(16, 300), ['mouse', 'mousemove', 478, 315], ...frames(16, 300)
    ),
    thumbnailLegend: interact(
        {thumbnail: {}, legend: {data: ['x', 'y']}, series: [graph({categories: [{name: 'x'}, {name: 'y'}], data: nodes.map((node, i) => ({...node, category: i % 2}))})]},
        ...act({type: 'legendToggleSelect', name: 'x'}), ...act({type: 'legendToggleSelect', name: 'x'}), ...wheel(520, 340, 1)
    ),
    thumbnailResize: {
        steps: [['setOption', {animation: false, thumbnail: {}, series: [graph()]}], ['frame', 16], ['resize', 400, 500], ['frame', 16], ...wheel(350, 440, 1)]
    },
    thumbnailNotMerge: {
        steps: [
            ['setOption', {animation: false, thumbnail: {}, series: [graph()]}], ['frame', 16], ['setOption', {series: [graph()]}, {notMerge: true}], ['frame', 16],
            ['setOption', {animation: false, thumbnail: {}, series: [graph()]}], ['frame', 16], ['setTheme', 'dark'], ['frame', 16]
        ]
    }
};
