'use strict';
/* Charts whose coordinate system is a geo */

const {
    toy, svg, registerMap, mouse, click, act, convert, places: {A}, onLeft, onRight, leftA
} = require('../maps');

const show = {show: true};
const setup = [registerMap('toy', toy), registerMap('svg', {svg})];
const geo = option => ({map: 'toy', roam: true, ...option});
const still = (option, ...more) => ({steps: [...setup, ['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: [...setup, ...options.flatMap(option => [['setOption', option], ...[16, 300, 1500].map(ms => ['frame', ms])])]
});
const cities = [{name: 'Anton', value: [101, 21, 5]}, {name: 'Berta', value: [114, 22, 20]}, {name: 'Caesar', value: [104, 33, 35]}, [116, 34, 12]];
const on = (type, option) => ({type, coordinateSystem: 'geo', ...option});
const scatter = option => on('scatter', {data: cities, symbolSize: value => value[2], ...option});
const wheel = mouse('mousewheel', 200, 200, {zrDelta: 1});
const drag = [['mouse', 'mousedown', 330, 100], ['mouse', 'mousemove', 350, 130], ['frame', 16], ['mouse', 'mouseup', 350, 130], ['frame', 16]];
const visualMap = {min: 0, max: 40, left: 5, bottom: 5};
const routes = [{coords: [[101, 21], [114, 22]], value: 4}, {coords: [[114, 22], [104, 33], [116, 34]], lineStyle: {color: 'red'}}, {coords: [[104, 33], [101, 21]]}];
const points = Array.from({length: 40}, (_, i) => [99 + i * 7 % 20, 19 + i * 3 % 17, 1 + i % 6]);

module.exports = {
    scatterOnGeo: animated({geo: geo(), series: [scatter({label: {show: true, formatter: '{b}', position: 'right'}})]}, {series: [{data: cities.slice(1)}]}, {geo: {center: [105, 25], zoom: 2}}),
    scatterRoam: still({geo: geo(), visualMap, tooltip: {}, series: [scatter({label: show, emphasis: {scale: 2}})]}, ...wheel, ...drag, ...mouse('mousemove', 200, 210), ...convert({seriesIndex: 0}, [101, 21]), ['frame', 16]),
    scatterEncode: still({geo: geo(), dataset: {source: [['lat', 'size', 'lng', 'who'], [21, 10, 101, 'a'], [33, 20, 104, 'c']]}, tooltip: {}, series: [
        on('scatter', {encode: {lng: 'lng', lat: 'lat', value: 'size', itemName: 'who', tooltip: ['who', 'size']}, label: {show: true, formatter: '{b}{@size}'}, symbolSize: 20})
    ]}, ...act({type: 'showTip', seriesIndex: 0, dataIndex: 1})),
    scatterClip: still({geo: geo({clip: true, ...onLeft, center: [105, 25], zoom: 3}), series: [scatter({clip: true}), scatter({symbol: 'rect', symbolSize: 10})]}, ...mouse('mousewheel', ...leftA, {zrDelta: 1})),
    scatterSeveral: still({geo: [geo(onLeft), geo({...onRight, id: 'right', map: 'svg'})], series: [scatter({geoIndex: 0}), scatter({geoId: 'right', data: [[20, 15, 10], [80, 70, 20]]}), scatter({geoIndex: 5, data: [[100, 30, 5]]})]}),
    scatterOverMap: still({visualMap: {...visualMap, seriesIndex: 1}, geo: geo(), series: [scatter(), {type: 'map', geoIndex: 0, data: [{name: 'A', value: 4}, {name: 'B', value: 30}]}]}, ...mouse('mousemove', ...A), ...wheel),
    scatterMissing: still({geo: geo(), series: [scatter({data: [[100, null], ['-', 20], null, [105, 25, 9], 'A', {name: 'x', value: ['101', '30', 5]}], symbolSize: 15})]}),
    scatterStates: still({geo: geo(), series: [scatter({selectedMode: 'multiple', emphasis: {focus: 'self'}, select: {itemStyle: {color: 'red'}}})]}, ...click(158, 303), ...mouse('mousemove', 393, 217), ...act({type: 'highlight', seriesIndex: 0, dataIndex: 2})),
    scatterLarge: still({geo: geo(), series: [on('scatter', {large: true, largeThreshold: 10, data: points, symbolSize: 4})]}, ...wheel),
    scatterDuringRoam: {steps: [...setup, ['setOption', {geo: geo({animationDurationUpdate: 500}), series: [scatter()]}], ['frame', 1500], ...wheel, ['setOption', {geo: {zoom: 1}}], ['frame', 100], ['frame', 200], ['frame', 1000]]},

    effectScatterOnGeo: {steps: [...setup, ['setOption', {geo: geo(), series: [on('effectScatter', {data: cities, symbolSize: 12, rippleEffect: {period: 2, brushType: 'stroke'}, label: show})]}], ...[16, 500, 700].map(ms => ['frame', ms]), ...wheel, ...drag]},

    linesOnGeo: animated({geo: geo(), series: [on('lines', {data: routes, polyline: true, symbol: ['none', 'arrow'], symbolSize: 8, label: {show: true, formatter: '{c}'}})]}, {geo: {zoom: 1.5}}, {series: [{data: routes.slice(1)}]}),
    linesCurves: still({geo: geo(), tooltip: {}, series: [on('lines', {data: [routes[0], routes[2]], lineStyle: {curveness: 0.3, width: 3}}), on('lines', {data: [{fromName: 'a', toName: 'b', coords: routes[2].coords}], lineStyle: {type: 'dashed'}})]}, ...wheel, ...mouse('mousemove', 200, 285)),
    linesEffect: {steps: [...setup, ['setOption', {geo: geo(), series: [
        on('lines', {data: [routes[0], routes[2]], lineStyle: {curveness: 0.2}, effect: {show: true, period: 2, symbol: 'arrow', symbolSize: 8}}),
        on('lines', {data: routes, polyline: true, zlevel: 1, effect: {show: true, constantSpeed: 60, trailLength: 0.3, symbolSize: 4}})
    ]}], ...[16, 500, 700].map(ms => ['frame', ms]), ...wheel, ['frame', 300]]},
    linesLarge: still({geo: geo(), series: [on('lines', {large: true, largeThreshold: 5, polyline: true, data: points.slice(1).map((point, i) => ({coords: [points[i].slice(0, 2), point.slice(0, 2)]}))})]}, ...wheel),
    linesOnSVG: still({geo: geo({map: 'svg'}), series: [on('lines', {data: [{coords: [[20, 15], [80, 70]]}, {coords: [[110, 20], [60, 25], [20, 60]]}], polyline: true})]}, ...wheel),

    heatmapOnGeo: still({geo: geo(), visualMap: {...visualMap, max: 6, inRange: {color: ['blue', 'yellow', 'red']}}, series: [on('heatmap', {data: points, pointSize: 12, blurSize: 10})]}, ...wheel, ...drag),
    heatmapOpacity: still({geo: geo(onLeft), visualMap: {type: 'piecewise', min: 0, max: 6, splitNumber: 3, inRange: {color: ['blue', 'red']}}, series: [on('heatmap', {data: points, minOpacity: 0.2, maxOpacity: 0.7})]},
        ['setOption', {visualMap: {selected: {1: false}}}], ['frame', 16], ['setOption', {series: [{data: points.slice(0, 10)}]}], ['frame', 16]),

    pieOnGeo: still({geo: geo(), legend: {}, series: [
        {type: 'pie', coordinateSystem: 'geo', coordinateSystemUsage: 'box', center: [105, 25], radius: 30, data: [{name: 'x', value: 1}, {name: 'y', value: 2}], label: {show: false}},
        {type: 'pie', coordinateSystem: 'geo', center: [115, 32], radius: ['5%', '10%'], data: [{name: 'x', value: 3}, {name: 'y', value: 2}]}
    ]}, ...wheel, ...drag, ...mouse('mousemove', 300, 200)),
    pieOnRegion: still({geo: geo(), series: ['A', 'C', 'River'].map(center => ({type: 'pie', coordinateSystem: 'geo', center, radius: 20, data: [1, 2], label: {show: false}}))}, ...wheel),
    pieOnGeoAnimated: animated({geo: geo(), series: [{type: 'pie', coordinateSystem: 'geo', center: [105, 25], radius: 30, data: [1, 2]}]}, {geo: {zoom: 2, center: [105, 25]}}, {series: [{center: [115, 32]}]}),

    graphOnGeo: animated({geo: geo(), series: [on('graph', {data: cities, links: [{source: 'Anton', target: 'Berta'}, {source: 'Berta', target: 'Caesar', lineStyle: {curveness: 0.3}}], edgeSymbol: ['none', 'arrow'], symbolSize: 14, label: show})]}, {geo: {zoom: 1.6}}),
    graphRoam: still({geo: geo(), tooltip: {}, series: [on('graph', {data: cities, edges: [{source: 0, target: 1}, {source: 1, target: 2}], emphasis: {focus: 'adjacency'}, symbolSize: 20, roam: true})]}, ...wheel, ...drag, ...mouse('mousemove', 418, 245)),
    graphOnMap: still({series: [{type: 'map', map: 'toy', roam: true}, {type: 'graph', layout: 'circular', data: cities, links: []}]}, ...wheel),

    customOnGeo: still({geo: geo(), tooltip: {}, series: [on('custom', {
        encode: {x: 0, y: 1}, data: cities,
        renderItem(params, api) {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            const [width, height] = api.size([2, 2], [api.value(0), api.value(1)]);
            const named = api.coord('A');
            const {x: left, y: top, zoom} = params.coordSys;
            return {type: 'group', children: [
                {type: 'rect', shape: {x: x - width / 2, y: y - height / 2, width, height}, style: api.style(), emphasis: {style: {fill: 'red'}}},
                {type: 'line', shape: {x1: x, y1: y, x2: named ? named[0] : 0, y2: named ? named[1] : 0}, style: {stroke: '#333', lineWidth: zoom}},
                {type: 'circle', shape: {cx: left, cy: top, r: 3}, style: {fill: 'blue'}}
            ]};
        }
    })]}, ...wheel, ...mouse('mousemove', 180, 290), ...drag),
    customPolygons: animated({geo: geo(), series: [on('custom', {
        clip: true, data: [0, 1], renderItem: (params, api) => ({
            type: 'polygon', transition: ['shape'], shape: {points: [[100, 20], [110, 20], [105, 30]].map(([x, y]) => api.coord([x + api.value(0) * 8, y]))}, style: api.style({fill: '#6cf', stroke: 'blue'})
        })
    })]}, {geo: {zoom: 2}}),

    markersOnGeo: still({geo: geo(), series: [scatter({
        markPoint: {data: [{coord: [110, 25], value: 'x'}, {name: 'corner', x: 40, y: 40}], symbolSize: 30}, markLine: {data: [[{coord: [100, 20]}, {coord: [118, 34], name: 'end'}]]}
    })]}, ...wheel),

    brushOnGeo: still({geo: geo(), brush: {geoIndex: 0, brushLink: 'all', inBrush: {color: 'red'}, throttleType: 'debounce', throttleDelay: 0}, series: [scatter({symbolSize: 10}), scatter({symbolSize: 6, data: points.slice(0, 12)})]},
        ...act({type: 'brush', areas: [{geoIndex: 0, brushType: 'rect', coordRange: [[100, 108], [20, 34]]}]}), ['timers', 100], ...wheel, ['timers', 100],
        ...act({type: 'brush', areas: [{geoIndex: 0, brushType: 'polygon', coordRange: [[99, 19], [118, 19], [116, 26]]}]}), ['timers', 100], ...act({type: 'brush', areas: []})),
    brushDraw: still({geo: geo({roam: false}), brush: {geoIndex: 'all', toolbox: ['rect', 'polygon', 'keep', 'clear']}, toolbox: show, series: [scatter({symbolSize: 10})]},
        ...act({type: 'takeGlobalCursor', key: 'brush', brushOption: {brushType: 'rect', brushMode: 'multiple'}}),
        ['mouse', 'mousedown', 175, 330], ['mouse', 'mousemove', 200, 300], ['mouse', 'mousemove', 300, 40], ['frame', 16], ['mouse', 'mouseup', 300, 40], ['frame', 16], ['timers', 1000], ['frame', 16],
        ['mouse', 'mousedown', 5, 5], ['mouse', 'mousemove', 100, 100], ['mouse', 'mouseup', 100, 100], ['frame', 16]),

    onMatrix: still({matrix: {x: {data: ['a', 'b']}, y: {data: ['u']}}, geo: [geo({coordinateSystem: 'matrix', coord: ['a', 'u']}), geo({coordinateSystem: 'matrix', coord: ['b', 'u'], map: 'svg'})],
        series: [scatter({geoIndex: 0, symbolSize: 8}), on('lines', {geoIndex: 1, data: [{coords: [[20, 15], [80, 70]]}]})]}, ...mouse('mousewheel', 260, 300, {zrDelta: 1})),
    onSVG: still({geo: geo({map: 'svg'}), tooltip: {}, series: [
        scatter({data: [[20, 15, 10], [60, 25, 24], [110, 20, 8]]}), on('effectScatter', {data: [[80, 70, 3]]}),
        on('custom', {data: [[20, 60]], renderItem: (params, api) => ({type: 'circle', shape: {cx: api.coord([api.value(0), api.value(1)])[0], cy: api.coord([api.value(0), api.value(1)])[1], r: api.size([10, 10], [20, 60])[0]}, style: {fill: 'none', stroke: 'red'}})})
    ]}, ...wheel, ...mouse('mousemove', 252, 120)),
    hiddenGeo: still({geo: geo({show: false}), series: [scatter()]}, ...wheel)
};
