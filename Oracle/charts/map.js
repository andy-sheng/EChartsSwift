'use strict';

const {
    box, feature, collection, toy, svg, registerMap, mouse, click, act, convert, places: {A, B, C, nowhere},
    placesOfSVG: {seat, seat2, wing, round, word}, onLeft, onRight, leftA, leftB, leftC, rightA, rightB, rightC
} = require('../maps');

const show = {show: true};
const setup = [registerMap('toy', toy), registerMap('svg', {svg})];
const values = [{name: 'A', value: 10}, {name: 'B', value: 30}, {name: 'River', value: 5}];
const map = (option, data = values) => ({type: 'map', map: 'toy', data, ...option});
const onSVG = (option, data) => map({map: 'svg', ...option}, data || [{name: 'seat', value: 10}, {name: 'wing', value: 20}, {name: 'round', value: 30}, {name: 'word', value: 5}]);
const still = (option, ...more) => ({steps: [...setup, ['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: [...setup, ...options.flatMap(option => [['setOption', ...(Array.isArray(option) ? option : [option])], ...[16, 300, 1500].map(ms => ['frame', ms])])]
});
const visualMap = {min: 0, max: 40, left: 5, bottom: 5, calculable: true};
/** With other names, and with styles of its own */
const named = collection(
    feature('A', 'Polygon', [box(0, 0, 10, 10)], {code: 'a', echartsStyle: {itemStyle: {areaColor: '#fc0'}, label: {show: true, color: 'blue'}}}),
    feature('B', 'Polygon', [box(12, 0, 10, 10)], {code: 'b', echartsStyle: {itemStyle: {areaColor: '#0cf', borderWidth: 3}, emphasis: {itemStyle: {areaColor: 'red'}}}}),
    feature('C', 'Polygon', [box(0, 12, 22, 4)], {code: 3})
);
const onNamed = (option, ...more) => ({steps: [registerMap('named', named), ['setOption', {animation: false, ...option}], ['frame', 16], ...more]});

module.exports = {
    mapBasic: animated({series: [map()]}),
    mapLabels: still({series: [map({label: show, itemStyle: {areaColor: '#eee', borderColor: '#111'}})]}),
    mapNoData: still({series: [map({label: {show: true, formatter: '{b}: {c}'}}, undefined), map({left: 0, width: 100}, [])]}),
    mapFormatter: still({series: [map({name: 'people', label: {show: true, formatter: '{a}|{b}|{c}|{d}'}, emphasis: {label: {formatter: ({name, value, dataIndex, status}) => [name, value, dataIndex, status].join()}}})]},
        ...act({type: 'highlight', seriesIndex: 0, name: 'A'}), ...act({type: 'highlight', seriesIndex: 0, name: 'C'})),
    mapValues: still({visualMap, series: [map({label: {show: true, formatter: '{b} {c}'}}, [
        {name: 'A', value: '12'}, {name: 'B', value: '-'}, {name: 'C', value: null}, {name: 'River', value: [7, 8]}, {name: 'Roads'}, {name: 'unknown', value: 99}, 13, [14, 15], {value: 3}
    ])]}),
    mapItemStyles: still({series: [map({itemStyle: {areaColor: '#eef', borderWidth: 2}}, [
        {name: 'A', value: 1, itemStyle: {areaColor: 'orange', borderColor: 'red', borderWidth: 3}, label: {show: true, position: 'inside', fontSize: 20}},
        {name: 'B', value: 2, itemStyle: {color: 'green'}, cursor: 'help', emphasis: {disabled: true}, label: {show: true, formatter: 'bee', rotate: 20}},
        {name: 'C', value: 3, silent: true, itemStyle: {opacity: 0.4, shadowBlur: 4, shadowColor: '#000'}},
        {name: 'River', itemStyle: {borderColor: 'blue', borderWidth: 3, borderType: 'dotted'}}
    ])]}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...C)),
    mapBox: still({series: [
        map({left: 10, top: 10, width: 200}), map({right: 10, top: '10%', height: 100, aspectScale: 1.4}), map({layoutCenter: ['30%', '70%'], layoutSize: 150}),
        map({left: 330, top: 220, width: 240, height: 100, preserveAspect: true, itemStyle: {borderWidth: 2}})
    ]}),
    mapCenterZoom: still({series: [map({center: [105, 25], zoom: 2, ...onLeft, clip: true}), map({boundingCoords: [[98, 38], [112, 16]], ...onRight, roam: true, zoom: 1.4, scaleLimit: {max: 1.6}})]},
        ...mouse('mousewheel', 450, 200, {zrDelta: 1})),
    mapNameMap: onNamed({series: [
        map({map: 'named', nameMap: {A: 'Ay', C: 'Sea'}, label: {show: true, formatter: '{b}={c}'}, left: 0, width: 180}, [{name: 'Ay', value: 1}, {name: 'Sea', value: 2}, {name: 'A', value: 3}]),
        map({map: 'named', nameProperty: 'code', label: {show: true, formatter: '{b}={c}'}, left: 200, width: 180}, [{name: 'a', value: 1}, {name: '3', value: 2}, {name: 3, value: 4}]),
        map({map: 'named', nameProperty: 'code', nameMap: {b: 'B!'}, label: show, left: 400, width: 180}, [{name: 'B!', value: 1, itemStyle: {areaColor: 'lime'}}, {name: 'C', value: 4}])
    ]}),
    /** The style of a map is for the regions of the series, also without data */
    mapEchartsStyle: onNamed({series: [
        map({map: 'named', left: 0, width: 280, itemStyle: {areaColor: '#ccc'}}, [{name: 'A', value: 1, itemStyle: {areaColor: 'green', borderColor: 'red'}, label: {color: 'black'}}, 3]),
        map({map: 'named', left: 300, width: 280, dimensions: ['name', 'value']}, [{name: 'B', value: 3}])
    ]}, ...act({type: 'highlight', name: 'B'})),
    /** A region without a row has the data index -1 */
    mapDataset: still({
        dataset: {source: [['region', 'people', 'area'], ['A', 10, 5], ['C', 20, 7], ['Roads', 30, 9]]}, visualMap,
        series: [map({...onLeft, label: {show: true, formatter: '{b} {@people}'}, data: undefined}), map({...onRight, encode: {itemName: 'region', value: 'area'}, label: {show: true, formatter: '{b} {@area} {@[1]}'}, data: undefined})]
    }, ...mouse('mousemove', ...leftA), ...click(...leftB), ...click(...rightB)),
    mapDatasetObjects: still({
        dataset: {dimensions: ['area', 'name', 'people'], source: [{name: 'B', people: 4, area: 5}, {name: 'C', people: 24, area: 6}]}, visualMap: {...visualMap, dimension: 'people'},
        series: [map({encode: {value: 'people', tooltip: ['area', 'people']}, label: {show: true, formatter: ({data, value, name}) => `${name}${value && value.people}${data && data.area}`}, data: undefined})], tooltip: {}
    }, ...mouse('mousemove', ...B), ...click(...A), ...mouse('mousemove', ...C)),
    mapVisualMap: animated({visualMap, series: [map({label: show})]}, {visualMap: {inRange: {color: ['white', 'red']}, range: [6, 40]}}, {series: [{data: [{name: 'C', value: 40}, {name: 'A', value: 20}]}]}),
    mapPiecewise: still({visualMap: {type: 'piecewise', pieces: [{max: 8}, {min: 8, max: 20, color: 'gold', label: 'mid'}, {min: 20}]}, series: [map()]},
        ...click(...A), ['dispatchAction', {type: 'selectDataRange', selected: {1: false}}], ['frame', 16]),
    mapVisualMapOpacity: still({visualMap: {...visualMap, inRange: {opacity: [0.2, 1], colorLightness: [0.9, 0.2]}}, series: [map({itemStyle: {areaColor: 'blue', color: 'red'}})]}),

    mapStatesHover: still({visualMap, series: [map({label: {show: true}, emphasis: {label: {color: 'red', fontSize: 16}, itemStyle: {areaColor: 'yellow', borderWidth: 3}}})]},
        ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...nowhere), ...mouse('mousemove', ...C), ...mouse('mouseout', 700, 5)),
    mapFocus: still({series: [
        map({name: 'one', ...onLeft, emphasis: {focus: 'self'}, blur: {itemStyle: {opacity: 0.1}, label: {show: false}}, label: show}), map({name: 'two', ...onRight, emphasis: {focus: 'series', blurScope: 'global'}})
    ]}, ...mouse('mousemove', ...leftA), ...mouse('mousemove', ...rightA), ...mouse('mousemove', ...nowhere)),
    mapSelect: still({series: [
        map({selectedMode: 'multiple', ...onLeft, select: {itemStyle: {areaColor: 'pink'}, label: {show: true, color: 'red'}}}, [{name: 'A', value: 1, selected: true}, {name: 'B', value: 2}]),
        map({selectedMode: 'single', ...onRight})
    ]}, ...click(...leftA), ...click(...leftC), ...click(...rightA), ...click(...rightC), ...act({type: 'select', seriesIndex: 0, name: ['River', 'B']}), ...act({type: 'unselect', seriesIndex: 0, name: 'B'}),
    ...act({type: 'toggleSelect', seriesIndex: 1, dataIndex: 0}), ['setOption', {series: [{data: [{name: 'B', value: 4}]}]}], ['frame', 16]),
    mapSelectSeries: still({series: [map({selectedMode: 'series'})]}, ...click(...A), ...click(...A)),
    mapSelectedMap: still({series: [map({selectedMode: true, selectedMap: {A: true, C: true}})]}, ...click(...B)),
    mapLegacyActions: still({series: [map({id: 'm', selectedMode: 'multiple'}), {type: 'pie', data: [1, 2], radius: 20, left: '80%'}]},
        ...act({type: 'mapSelect', seriesId: 'm', name: 'A'}), ...act({type: 'mapToggleSelect', name: 'B'}), ...act({type: 'mapUnSelect', seriesIndex: 0, dataIndex: 0}), ...act({type: 'mapToggleSelect', seriesIndex: 0, name: 'nobody'})),
    mapHighlight: still({series: [map({name: 'one'})]}, ...act({type: 'highlight', seriesIndex: 0, name: 'A'}), ...act({type: 'highlight', seriesName: 'one', dataIndex: [1, 3]}), ...act({type: 'downplay', seriesIndex: 0, name: 'A'}), ...act({type: 'downplay'})),
    mapSilent: still({series: [map({silent: true})]}, ...click(...A)),

    mapTooltip: still({tooltip: {}, series: [map({name: 'people'}, [{name: 'A', value: 1234.5}, {name: 'B', value: 3, tooltip: {formatter: '{a}|{b}|{c}', backgroundColor: '#ffc'}}, {name: '', value: 3}])]},
        ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...C), ...act({type: 'showTip', seriesIndex: 0, name: 'River'}), ...act({type: 'showTip', seriesIndex: 0, dataIndex: 0}), ...act({type: 'hideTip'})),
    mapTooltipCallback: still({tooltip: {trigger: 'item', formatter: ({seriesName, name, value, data}) => `${seriesName} ${name} ${value} ${JSON.stringify(data)}`}, series: [map({name: 'people'})]}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...C)),
    /** The names of all series with a value for the region */
    mapTooltipSeveral: still({tooltip: {}, series: [map({name: 'men'}), map({name: 'women'}, [{name: 'A', value: 11}, {name: 'C', value: 12}]), map({name: 'none'}, [{name: 'A', value: '-'}])]},
        ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...C)),

    ...Object.fromEntries([undefined, 'sum', 'average', 'min', 'max'].map(mapValueCalculation => ['mapCalculation' + mapValueCalculation, still({
        visualMap: {...visualMap, max: 60}, series: [
            map({name: 'men', mapValueCalculation, label: {show: true, formatter: '{b} {c}'}}), map({name: 'women', mapValueCalculation: 'max'}, [{name: 'A', value: 11}, {name: 'C', value: 12}, {name: 'B', value: null}])
        ]
    })])),
    mapLegend: still({legend: {}, series: [
        map({name: 'men', label: show, itemStyle: {color: 'red'}}), map({name: 'women', label: {show: true, color: 'blue'}}, [{name: 'A', value: 11}, {name: 'C', value: 12}, {name: 'Roads', value: '-'}]),
        map({name: 'others', showLegendSymbol: false}, [{name: 'A', value: 11}, {name: 'Roads', value: 11}]), map({name: 'more'}, [{name: 'A', value: 11, label: {show: true, position: 'top'}}, {name: 'Roads', value: 11, label: {show: true, position: 'top'}}])
    ]}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...C), ...act({type: 'legendUnSelect', name: 'men'}), ...act({type: 'legendUnSelect', name: 'women'}), ...act({type: 'legendUnSelect', name: 'more'}),
    ...act({type: 'legendUnSelect', name: 'others'}), ...act({type: 'legendSelect', name: 'women'}), ...act({type: 'legendAllSelect'})),
    mapLegendIcons: still({legend: {data: [{name: 'men', icon: 'emptyCircle'}, {name: 'women', icon: 'triangle'}, 'more'], orient: 'vertical', left: 5}, series: [
        map({name: 'men', itemStyle: {borderColor: 'red', borderWidth: 4}}), map({name: 'women'}, [{name: 'A', value: 11}]), map({name: 'more', legendIcon: 'emptyRect'}, [{name: 'A', value: 11}])
    ]}, ...mouse('mousemove', 20, 20)),
    mapLegendOnGeo: still({legend: {}, geo: {map: 'toy'}, series: [map({name: 'men', geoIndex: 0, map: undefined, label: show}), map({name: 'women', geoIndex: 0}, [{name: 'A', value: 11}, {name: 'C', value: 12}])]},
        ...act({type: 'legendUnSelect', name: 'men'}), ...act({type: 'legendUnSelect', name: 'women'})),
    mapLegendAnimated: animated({legend: {}, visualMap, series: [map({name: 'men', label: show}), map({name: 'women'}, [{name: 'A', value: 11}])]}, {legend: {selected: {men: false}}}, {legend: {selected: {men: true}}}),

    mapOnGeo: still({visualMap, tooltip: {}, geo: {map: 'toy', roam: true, label: show, itemStyle: {areaColor: '#efe'}, emphasis: {itemStyle: {areaColor: '#f0f'}}, selectedMode: true, regions: [{name: 'A', itemStyle: {borderColor: 'red'}}]},
        series: [map({geoIndex: 0, map: 'ignored', name: 'people', label: {show: true, color: 'red'}, emphasis: {itemStyle: {areaColor: 'gold'}}})]
    }, ...mouse('mousemove', ...A), ...click(...B), ...mouse('mousewheel', 300, 200, {zrDelta: 1}), ...act({type: 'highlight', seriesIndex: 0, name: 'A'}), ...act({type: 'highlight', geoIndex: 0, name: 'C'})),
    mapOnGeoId: still({visualMap, geo: [{map: 'toy', id: 'left', ...onLeft}, {map: 'toy', id: 'right', ...onRight, tooltip: show}], series: [map({geoId: 'right'}), map({geoId: 'right'}, [{name: 'C', value: 3}, {name: 'A', value: 5}]), map({geoIndex: 7, itemStyle: {opacity: 0.5}})]}),
    mapOnGeoUpdate: animated({visualMap, geo: {map: 'toy'}, series: [map({geoIndex: 0})]}, {series: [{data: [{name: 'C', value: 30}]}]}, [{geo: {map: 'toy', zoom: 1.5}}, {notMerge: true}]),

    mapOnMatrix: still({matrix: {x: {data: ['a', 'b', 'c']}, y: {data: ['u', 'v']}}, geo: {map: 'toy'}, series: [
        map({coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['a', 'u']}), map({coordinateSystem: 'matrix', coord: ['b', 'v'], geoIndex: 0, label: show, left: 5, right: 5})
    ]}),
    mapOnCalendar: still({calendar: {range: '2024-02', cellSize: 60, orient: 'vertical'}, series: [map({coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2024-02-08'}), map({coordinateSystem: 'calendar', coord: '2024-02-13'})]}),

    mapRoam: still({legend: {}, series: [map({name: 'men', roam: true, label: show, selectedMode: true})]},
        ...mouse('mousewheel', 200, 200, {zrDelta: 1}), ['mouse', 'mousedown', ...B], ['mouse', 'mousemove', 380, 235], ['frame', 16], ['mouse', 'mouseup', 380, 235], ['frame', 16],
        ...mouse('mousemove', ...A), ['pinch', 300, 200, 0.6], ['frame', 16], ['setOption', {series: [{data: values.slice(0, 1)}]}], ['frame', 16]),
    mapRoamAction: still({series: [map({id: 'one', roam: true, ...onLeft}), map({id: 'two', roam: 'move', ...onRight, label: show, labelLayout: {hideOverlap: true}})]},
        ...act({type: 'geoRoam', seriesId: 'one', componentType: 'series', dx: 10, dy: 20}), ...act({type: 'geoRoam', seriesId: 'two', componentType: 'series', zoom: 1.5, originX: 400, originY: 200}), ...act({type: 'geoRoam', seriesIndex: 0, zoom: 0.8, originX: 0, originY: 0})),
    /** Series of one group share the roaming */
    mapRoamGroup: still({visualMap, series: [map({name: 'men', roam: true}), map({name: 'women', roam: true}, [{name: 'C', value: 3}])]}, ...mouse('mousewheel', 200, 200, {zrDelta: 1}), ...act({type: 'geoRoam', seriesName: 'women', componentType: 'series', dx: 10, dy: 20})),
    mapNodeScaleRatio: still({series: [map({roam: true, nodeScaleRatio: 0.2, label: show})]}, ...mouse('mousewheel', 200, 200, {zrDelta: 1})),

    mapUpdate: animated({series: [map({label: show})]}, {series: [{itemStyle: {areaColor: 'red'}, label: {show: false}}]}, {series: [{center: [105, 25], zoom: 2}]}, {series: [{map: 'svg', data: [{name: 'seat', value: 3}]}]}, [{series: []}, {replaceMerge: 'series'}]),
    /** The option has the regions of the first map from then on. */
    mapOther: still({visualMap, legend: {}, series: [map({label: {show: true, formatter: ({name, dataIndex}) => name + dataIndex}})]}, registerMap('named', named),
        ['setOption', {series: [{map: 'named', nameMap: {A: 'Ay', C: 'Sea'}}]}], ['frame', 16]),
    mapOtherDataset: still({dataset: {source: [['region', 'people'], ['A', 10], ['C', 20]]}, series: [
        map({data: undefined, label: {show: true, formatter: ({name, dataIndex}) => name + dataIndex}})]}, registerMap('named', named),
        ['setOption', {series: [{map: 'named', nameMap: {A: 'Ay', C: 'Sea'}}]}], ['frame', 16],
        ['setOption', {xAxis: {type: 'category'}, yAxis: {}, series: [{}, {type: 'bar', dimensions: ['region', 'people']}]}], ['frame', 16]),
    mapReplace: animated({series: [map()]}, [{series: [{type: 'bar', data: [1, 2]}], xAxis: {data: ['A', 'B']}, yAxis: {}}, {notMerge: true}], [{series: [map({id: 'again'})]}, {notMerge: true}]),
    mapResize: still({series: [map({label: show, left: '10%', width: '70%'})]}, ['resize', 400, 500], ['frame', 16]),
    mapRegisteredAgain: still({series: [map({label: show})]}, registerMap('toy', named), ['setOption', {series: [map({}, [{name: 'A', value: 4}])]}], ['frame', 16]),
    mapDecal: still({aria: {enabled: true, decal: show}, series: [map()]}),
    mapDark: {...still({visualMap, series: [map({label: show})]}), theme: 'dark'},
    mapColorBy: still({color: ['red', 'green', 'blue'], legend: {}, series: [map({name: 'one', colorBy: 'data'}), map({name: 'two', left: 0, width: 150, colorBy: 'series'})]}),
    mapGradient: still({series: [map({itemStyle: {areaColor: {type: 'linear', x: 0, y: 0, x2: 1, y2: 0, colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}}})]}),
    mapLabelLayout: still({series: [map({label: show, labelLayout: ({dataIndex}) => ({x: 20 + dataIndex, dy: 5, draggable: true, moveOverlap: 'shiftY'}), labelLine: {show: true}})]}),
    mapMarkPoint: still({series: [map({markPoint: {data: [{coord: [105, 25], value: 3}, {x: 30, y: 40, name: 'corner'}], symbolSize: 20}})]}),
    mapMarkLine: still({series: [map({markLine: {data: [[{coord: [100, 20]}, {coord: [118, 34]}]]}})]}),
    mapGeoCoord: still({series: [map({geoCoord: {Town: [105, 25], A: [112, 33]}})]}, ...convert({seriesIndex: 0}, 'Town', 'A', 'B'), ['frame', 16]),
    mapEvents: still({series: [map({triggerEvent: true, name: 'people'})]}, ...click(...A), ...mouse('dblclick', ...B)),

    svgMap: still({visualMap, series: [onSVG({label: show, itemStyle: {areaColor: null}})]}),
    svgMapStates: still({tooltip: {}, visualMap, series: [onSVG({selectedMode: 'multiple', emphasis: {focus: 'self', itemStyle: {color: 'gold'}, label: show}, select: {itemStyle: {color: 'black'}}})]},
        ...mouse('mousemove', ...seat), ...click(...wing), ...click(...seat2), ...mouse('mousemove', ...round), ...mouse('mousemove', ...word), ...mouse('mousemove', ...nowhere)),
    svgMapRoam: still({series: [onSVG({roam: true, label: show})]}, ...mouse('mousewheel', 200, 200, {zrDelta: 1}), ...act({type: 'geoRoam', seriesIndex: 0, componentType: 'series', dx: 10, dy: 20})),
    svgMapUpdate: animated({visualMap, series: [onSVG()]}, {series: [{data: [{name: 'seat', value: 40}]}]}, {series: [onSVG({id: 'other', left: 0, width: 200})]}, [{series: [map()]}, {notMerge: true}]),
    svgMapLegend: still({legend: {}, series: [onSVG({name: 'one', label: show}), onSVG({name: 'two'}, [{name: 'seat', value: 3}])]}, ...mouse('mousemove', ...seat)),
    svgMapSeveral: still({geo: {map: 'svg', ...onLeft}, series: [onSVG({geoIndex: 0}), onSVG({...onRight, label: show}), onSVG({left: 330, top: '60%', width: 100})]}, ['setOption', {series: [{geoIndex: 0}, {data: []}]}], ['frame', 16], ['setOption', {series: []}, {replaceMerge: 'series'}], ['frame', 16])
};
