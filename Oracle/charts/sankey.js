'use strict';

const nodes = ['a', 'b', 'a1', 'a2', 'b1', 'c'].map(name => ({name}));
const links = [
    {source: 'a', target: 'a1', value: 5}, {source: 'a', target: 'a2', value: 3}, {source: 'b', target: 'b1', value: 8},
    {source: 'a', target: 'b1', value: 3}, {source: 'b1', target: 'a1', value: 1}, {source: 'b1', target: 'c', value: 2}
];
const sankey = option => ({type: 'sankey', data: nodes, links, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const levels = [
    {depth: 0, itemStyle: {color: '#fbb4ae'}, lineStyle: {color: 'source', opacity: 0.6}},
    {depth: 1, itemStyle: {color: '#b3cde3'}, lineStyle: {color: 'target', opacity: 0.4}, label: {position: 'left'}},
    {depth: 2, itemStyle: {color: '#ccebc5', borderWidth: 1}, label: {color: 'red'}}
];

module.exports = {
    sankeyBasic: animated({series: [sankey()]}),
    sankeyVertical: still({series: [sankey({
        orient: 'vertical', left: 20, right: 30, top: 10, bottom: 40, nodeWidth: 10, nodeGap: 20, label: {position: 'top'},
        lineStyle: {color: 'gradient', curveness: 0.7}
    })]}),
    sankeyLevels: still({series: [sankey({levels})]}),
    sankeyAlignLeft: still({series: [sankey({nodeAlign: 'left', lineStyle: {color: 'source'}})]}),
    sankeyAlignRight: still({series: [sankey({nodeAlign: 'right', lineStyle: {color: 'target'}})]}),
    sankeyDepth: still({series: [sankey({
        sort: null, layoutIterations: 0, lineStyle: {color: 'gradient'},
        data: [{name: 'a', depth: 1}, {name: 'b'}, {name: 'a1', depth: 4}, {name: 'a2'}, {name: 'b1', depth: 2}, {name: 'c'}]
    })]}),
    sankeyOldNames: still({series: [{
        type: 'sankey', layoutIterations: 3,
        nodes: [{name: 'x', value: 20, itemStyle: {color: '#abc', borderRadius: 5}}, {name: 'y', localX: 0.5, localY: 0.2}, {name: 'z'}],
        edges: [
            {source: 0, target: 1, value: 4, lineStyle: {color: 'red', curveness: 0.1}}, {source: 'x', target: 'z', value: 6},
            {source: 'x', target: 'nobody', value: 6}
        ]
    }]}),
    sankeyLabels: still({series: [sankey({
        label: {formatter: '{b}={c}', fontSize: 14, position: 'inside'}, edgeLabel: {show: true, color: '#333'},
        links: links.map((link, i) => i === 1 ? {...link, edgeLabel: {formatter: p => p.name + ' ' + p.value + ' ' + p.dataType}} : link)
    })]}),
    sankeyZero: still({series: [sankey({
        data: [...nodes, {name: 'lonely'}, {id: 7, name: 'seven', value: 3}],
        links: [...links, {source: 'a', target: '7', value: 0}, {source: 'b', target: 'c'}, {source: 'b', target: 'a2', value: NaN}]
    })]}),
    sankeyEmpty: animated({series: [sankey({data: [], links: []})]}, {series: [sankey()]}, {series: [sankey({data: [], links: []})]}),
    sankeyUpdate: animated(
        {series: [sankey()]},
        {series: [{data: [...nodes, {name: 'd'}], links: [...links.slice(1), {source: 'c', target: 'd', value: 5}]}]},
        {series: [{nodeGap: 30, top: 60, lineStyle: {opacity: 0.8}}]}
    ),
    sankeyHighlight: {
        steps: [
            ['setOption', {animation: false, series: [sankey({
                emphasis: {focus: 'adjacency', itemStyle: {color: 'red'}, lineStyle: {color: 'source', opacity: 0.9}, label: {fontSize: 16}},
                blur: {itemStyle: {opacity: 0.1}, lineStyle: {opacity: 0.05}}
            })]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 4}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 4}], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataType: 'edge', dataIndex: 2}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataType: 'edge', dataIndex: 2}], ['frame', 16],
            ['setOption', {series: [{emphasis: {focus: 'trajectory'}, selectedMode: 'single', select: {itemStyle: {borderWidth: 3}}}]}], ['frame', 16],
            ['mouse', 'mousemove', 35, 60], ['frame', 16], ['mouse', 'mousemove', 130, 100], ['frame', 16], ['mouse', 'mousemove', 1, 1], ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataType: 'edge', dataIndex: 0}], ['frame', 16],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataType: 'edge', dataIndex: 0}], ['frame', 16],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'b'}], ['frame', 16],
            ['setOption', {series: [{emphasis: {disabled: true}}]}], ['frame', 16], ['mouse', 'mousemove', 35, 60], ['frame', 16]
        ]
    },
    sankeyDrag: {
        steps: [
            ['setOption', {animation: false, series: [sankey()]}], ['frame', 16],
            ['mouse', 'mousemove', 38, 80], ['mouse', 'mousedown', 38, 80], ['mouse', 'mousemove', 60, 100], ['frame', 16],
            ['mouse', 'mousemove', 90, 130], ['frame', 16], ['mouse', 'mouseup', 90, 130], ['frame', 16],
            ['dispatchAction', {type: 'dragNode', seriesIndex: 0, dataIndex: 2, localX: 0.8, localY: 0.5}], ['frame', 16],
            ['setOption', {series: [{nodeWidth: 30}]}], ['frame', 16],
            ['setOption', {series: [{data: nodes, draggable: false}]}], ['frame', 16],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    sankeyRoam: {
        steps: [
            ['setOption', {animation: false, series: [sankey({roam: true, zoom: 1.2, draggable: false, scaleLimit: {max: 3}})]}], ['frame', 16],
            ['dispatchAction', {type: 'sankeyRoam', seriesIndex: 0, zoom: 1.6, originX: 200, originY: 150}], ['frame', 16],
            ['dispatchAction', {type: 'sankeyRoam', seriesIndex: 0, dx: 40, dy: -20}], ['frame', 16],
            ['mouse', 'mousewheel', 250, 200, {zrDelta: -1}], ['frame', 16], ['pinch', 200, 150, 1.4], ['frame', 16],
            ['mouse', 'mousedown', 300, 100], ['mouse', 'mousemove', 310, 110], ['mouse', 'mousemove', 360, 130],
            ['mouse', 'mouseup', 360, 130], ['frame', 16],
            ['setOption', {series: [{zoom: 1, center: ['40%', '50%']}]}], ['frame', 16]
        ]
    },
    sankeyTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {trigger: 'item', triggerOn: 'mousemove'}, series: [sankey({name: 'Flow'})]}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 130, 100], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: p => p.dataType + ' ' + p.name + ' ' + p.value}}], ['frame', 16],
            ['mouse', 'mousemove', 38, 80], ['frame', 16], ['frame', 300], ['mouse', 'mousemove', 150, 80], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    sankeyOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'sankey', data: [{name: 'a'}, {name: 'b'}, {name: 'c'}], links: [{source: 'a', target: 'b', value: 5}, {source: 'a', target: 'c', value: 3}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    sankeyOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'sankey', data: [{name: 'a'}, {name: 'b'}, {name: 'c'}], links: [{source: 'a', target: 'b', value: 5}, {source: 'a', target: 'c', value: 3}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
