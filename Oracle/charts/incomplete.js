'use strict';
/*
 * Options and data that are incomplete, wrong or strange. A chart has to live with all of them, also if they are set again,
 * and when it is resized. With `throws`, the real ECharts ends one of the steps with an exception: then the test only wants
 * that the Rust core survives the steps, and that a pie next to the broken part, or the next option, is drawn.
 */

const pie = {type: 'pie', radius: 40, center: ['90%', 60], data: [1, 2]};
const names = {type: 'category', data: ['a', 'b', 'c']};
const cartesian = {xAxis: names, yAxis: {}};
const square = {
    type: 'FeatureCollection',
    features: [{
        type: 'Feature', properties: {name: 'square'},
        geometry: {type: 'Polygon', coordinates: [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]]}
    }]
};

/** The option is set twice, and the chart gets another size. */
const shown = (option, more) => ({
    width: 400, height: 300,
    steps: [
        ['setOption', {animation: false, ...option}], ['frame', 16],
        ['setOption', {animation: false, ...option}], ['frame', 16],
        ['resize', 360, 280], ['frame', 16]
    ],
    ...more
});
/** One option after the other, in the same chart */
const sequence = (options, more) => ({
    width: 400, height: 300,
    steps: options.flatMap(option => [['setOption', {animation: false, ...option}, {notMerge: true}], ['frame', 16]]),
    ...more
});
const throws = {throws: true};
const cases = {};
/** A case for each of the options, because one that throws ends its case. */
function each(name, options, make = shown) {
    for (const [key, option] of Object.entries(options)) {
        const {throws, ...rest} = option;
        cases[name + key[0].toUpperCase() + key.slice(1)] = make(rest, throws && {throws});
    }
}

// A series without its coordinate system

each('without', Object.fromEntries([
    ...['bar', 'line', 'pictorialBar', 'scatter', 'effectScatter', 'custom'].map(type => [type + 'Axes', {
        ...throws, series: [{type, data: [1, 2], renderItem: () => ({type: 'circle', shape: {r: 5}})}, pie]
    }]),
    ...['bar', 'line'].map(type => [type + 'YAxis', {...throws, xAxis: names, series: [{type, data: [1, 2]}, pie]}]),
    ['boxplotAxes', {...throws, series: [{type: 'boxplot', data: [[1, 2, 3, 4, 5]]}, pie]}],
    ['candlestickAxes', {...throws, series: [{type: 'candlestick', data: [[1, 2, 3, 4]]}, pie]}],
    ['heatmapAxes', {...throws, visualMap: {max: 3}, series: [{type: 'heatmap', data: [[0, 0, 1]]}, pie]}],
    ['linesAxes', {...throws, series: [{type: 'lines', coordinateSystem: 'cartesian2d', data: [{coords: [[0, 1], [1, 2]]}]}, pie]}],
    ['axisOfTheIndex', {...throws, ...cartesian, series: [{type: 'bar', xAxisIndex: 5, data: [1]}, pie]}],
    ['oneOfTwo', {
        ...throws, xAxis: {}, yAxis: {}, series: [{type: 'scatter', yAxisIndex: 2, data: [[1, 2]]}, {type: 'scatter', data: [[1, 2]]}]
    }],
    ['polar', {...throws, series: [{type: 'line', coordinateSystem: 'polar', data: [1, 2]}, pie]}],
    ['polarAxes', {...throws, polar: {}, series: [{type: 'line', coordinateSystem: 'polar', data: [1, 2]}, pie]}],
    ['radiusAxis', {...throws, polar: {}, angleAxis: {}, series: [{type: 'line', coordinateSystem: 'polar', data: [1, 2]}, pie]}],
    ['angleAxis', {...throws, polar: {}, radiusAxis: {}, series: [{type: 'line', coordinateSystem: 'polar', data: [1, 2]}, pie]}],
    ...['singleAxis', 'calendar', 'matrix', 'geo'].map(coordinateSystem => [coordinateSystem, {
        throws: ['singleAxis', 'matrix'].includes(coordinateSystem), series: [{type: 'scatter', coordinateSystem, data: [[1, 2]]}, pie]
    }]),
    ['radar', {...throws, series: [{type: 'radar', data: [{value: [1, 2]}]}, pie]}],
    ['themeRiverAxis', {...throws, series: [{type: 'themeRiver', data: [['2015/11/08', 10, 'a']]}, pie]}],
    ['parallel', {series: [{type: 'parallel', data: [[1, 2]]}, pie]}],
    ['type', {...throws, series: [{type: 'nope', data: [1]}, pie, {data: [1]}, pie]}]
]));

// An axis without the other one

each('only', Object.fromEntries(['xAxis', 'yAxis', 'radiusAxis', 'angleAxis', 'parallelAxis', 'singleAxis'].map(axis => [axis, {
    throws: axis !== 'singleAxis', [axis]: {}, tooltip: {trigger: 'axis'}, series: [pie]
}])));
each('onlyZoomed', Object.fromEntries(['slider', 'inside'].flatMap(type => ['xAxis', 'yAxis'].map(axis => [type + axis, {
    ...throws, [axis]: names, dataZoom: [{type, [axis + 'Index']: 0, start: 10, end: 60}], series: [pie]
}]))));
cases.parallelAxisOfAnother = shown({
    parallelAxis: [{dim: 0, name: 'first'}, {dim: 1, name: 'stray', parallelIndex: 3}], series: [{type: 'parallel', data: [[1, 2], [3, 4]]}]
}, throws);
cases.parallelAsOneObject = shown({
    parallelAxis: [{dim: 0, name: 'first'}, {dim: 1, name: 'second'}], series: {type: 'parallel', data: [[1, 2], [3, 4]]}
});

// A chart that works, and that a merge breaks

const broken = (option, series, merged, replaceMerge) => ({
    ...throws, width: 400, height: 300,
    steps: [
        ['setOption', {animation: false, ...option, series: [series, pie]}], ['frame', 16],
        ['setOption', merged, {replaceMerge}], ['frame', 16], ['resize', 360, 280], ['frame', 16]
    ]
});
const bar = {type: 'bar', data: [1, 2]};
const polar = {polar: {}, angleAxis: {data: ['a', 'b']}, radiusAxis: {}};
Object.assign(cases, {
    brokenGridIndex: broken({...cartesian, grid: [{}, {}]}, bar, {yAxis: {gridIndex: 1}}),
    brokenAxisIndex: broken(cartesian, bar, {series: [{xAxisIndex: 3}]}),
    brokenXAxis: broken(cartesian, bar, {xAxis: []}, ['xAxis']),
    brokenYAxis: broken(cartesian, bar, {yAxis: []}, ['yAxis']),
    brokenPolar: broken(polar, {...bar, coordinateSystem: 'polar'}, {polar: []}, ['polar']),
    brokenAngleAxis: broken(polar, {...bar, coordinateSystem: 'polar'}, {angleAxis: []}, ['angleAxis']),
    brokenSingleAxis: broken({singleAxis: {}}, {type: 'scatter', coordinateSystem: 'singleAxis', data: [[1, 2]]}, {singleAxis: []}, ['singleAxis']),
    brokenMatrix: broken(
        {matrix: {x: {data: ['a']}, y: {data: ['b']}}, visualMap: {show: false, seriesIndex: 0}},
        {type: 'heatmap', coordinateSystem: 'matrix', data: [['a', 'b', 1]]}, {matrix: []}, ['matrix']
    )
});

// Maps that are not registered

each('noMap', {
    geo: {geo: {map: 'nope'}, series: [{type: 'scatter', coordinateSystem: 'geo', data: [[1, 2]]}, pie], ...throws},
    name: {geo: {}, series: [{type: 'scatter', coordinateSystem: 'geo', data: [[1, 2]]}, pie], ...throws},
    tooltip: {geo: {map: 'nope', roam: true}, tooltip: {}, series: [pie], ...throws},
    series: {series: [{type: 'map', map: 'nope', data: [{name: 'a', value: 1}]}, pie], ...throws},
    seriesOnGeo: {geo: {map: 'nope'}, series: [{type: 'map', geoIndex: 0, data: []}, pie], ...throws},
    visualMap: {visualMap: {max: 5}, series: [{type: 'map', map: 'nope', data: []}, pie], ...throws}
});
cases.otherMap = {
    ...throws,
    steps: [
        ['registerMap', 'square', square], ['setOption', {geo: {map: 'square'}}], ['frame', 16],
        ['setOption', {geo: {map: 'nope'}}], ['frame', 16], ['setOption', {geo: {map: 'square'}}], ['frame', 16]
    ]
};

// Data that are empty, too short, or something else

const nothing = {empty: [], emptyItem: [[]], oneNumber: [[0]], twoNumbers: [[0, 1]], null: [null], dash: ['-'], text: ['abc'], object: [{}],
    nullValue: [{value: null}], emptyValue: [{value: []}]};
const hierarchies = ['treemap', 'sunburst'];
const thrown = {
    empty: ['tree'], dash: hierarchies, text: hierarchies,
    null: ['candlestick', 'boxplot', 'lines', 'tree', 'graph', 'chord', 'sankey', ...hierarchies]
};
/** All these data one after the other. The ones for which upstream throws have a case of their own. */
function withData(name, type, make) {
    const throwing = Object.keys(nothing).filter(key => (thrown[key] || []).includes(type));
    cases[name + 'Data'] = sequence(Object.keys(nothing).filter(key => !throwing.includes(key)).map(key => make(nothing[key])));
    each(name + 'Data', Object.fromEntries(throwing.map(key => [key, {...throws, ...make(nothing[key])}])));
}
for (const type of ['bar', 'line', 'scatter', 'effectScatter', 'pictorialBar', 'candlestick', 'boxplot', 'lines']) {
    withData(type, type, data => ({...cartesian, series: [{type, data, areaStyle: {}}, pie]}));
}
for (const type of ['pie', 'funnel', 'gauge', 'treemap', 'sunburst', 'tree', 'graph', 'chord', 'sankey']) {
    withData(type, type, data => ({series: [{type, data}]}));
}
cases.radarData = sequence([[], [[5, 5], [1]], [null], [[null, '-', 'x']]].map(values => ({
    radar: {indicator: ['a', 'b', 'c'].map(name => ({name, max: 10}))}, series: [{type: 'radar', data: values.map(value => ({value}))}, pie]
})));
const heatmaps = {
    cartesian2d: {...cartesian, yAxis: names}, calendar: {calendar: {range: '2024-01'}}, matrix: {matrix: {x: {data: ['a', 'b']}, y: {data: ['c', 'd']}}}
};
for (const coordinateSystem of Object.keys(heatmaps)) {
    withData(coordinateSystem + 'Heatmap', 'heatmap', data => ({
        ...heatmaps[coordinateSystem], visualMap: {min: 0, max: 10, show: false}, series: [{type: 'heatmap', coordinateSystem, data}, pie]
    }));
}
cases.calendarDaysWithoutValue = shown({
    calendar: {range: '2024-01'}, visualMap: {min: 0, max: 10, show: false},
    series: [{type: 'heatmap', coordinateSystem: 'calendar', data: [['2024-01-01', 1], ['2024-01-02', null], ['2024-01-03', '-'], ['', 2], ['2024-01-04', 4]]}]
});
withData('parallel', 'parallel', data => ({parallelAxis: [{dim: 0}, {dim: 1}], series: [{type: 'parallel', data}, pie]}));
cases.themeRiverOneTimeTwice = shown({
    singleAxis: {type: 'time'}, series: [{type: 'themeRiver', data: [['2015/11/08', 10, 'a'], ['2015/11/08', 5, 'a'], ['2015/11/09', 7, 'b']]}]
}, throws);
cases.lineWithoutValues = sequence([false, true].map(step => ({...cartesian, series: [{type: 'line', data: [null, null], areaStyle: {}, step}]})));
cases.polarBarWithoutBase = shown({
    polar: {}, angleAxis: names, radiusAxis: {},
    series: [0, 1].map(() => ({type: 'bar', coordinateSystem: 'polar', stack: 's', data: [[], [1, 0]]}))
});
cases.beyondTheCategories = shown({...cartesian, legend: {}, series: [{type: 'bar', name: 's', label: {show: true, formatter: '{b}'}, data: [1, 2, 3, 4, 5]}]});
cases.rowWithoutCategory = shown({
    xAxis: {type: 'category'}, yAxis: {}, dataset: {source: [{p: 'a', v: 1}, {v: 2}, {p: 'c', v: 3}]}, series: [{type: 'bar'}]
});
const incompleteLines = {
    empty: [], pointsWithoutNumbers: [[[0], [1]]], coordsOfNumbers: [{coords: [[0], [1]]}], coordsOfOne: [{coords: [[0, 1]]}],
    emptyCoords: [{coords: []}], nullCoords: [{coords: [null, [1, 2]]}], coordsAreNull: [{coords: null}], empties: [[]], null: [null], number: [0],
    object: [{}]
};
for (const [key, data] of Object.entries(incompleteLines)) {
    for (const polyline of [false, true]) {
        cases[(polyline ? 'polyline' : 'lines') + key[0].toUpperCase() + key.slice(1)] = {
            ...sequence([
                {...cartesian, series: [{type: 'lines', coordinateSystem: 'cartesian2d', polyline, data: [{coords: [[0, 1], [1, 2]]}]}]},
                {...cartesian, series: [{type: 'lines', coordinateSystem: 'cartesian2d', polyline, data}, pie]}
            ]),
            throws: !['empty', 'pointsWithoutNumbers', 'coordsOfNumbers'].includes(key)
        };
    }
}
cases.linesBetweenCategories = shown({...cartesian, series: [{type: 'lines', coordinateSystem: 'cartesian2d', data: [{coords: [['a', 0], ['c', 10]]}]}]});
cases.linesOnPolar = shown({
    polar: {}, angleAxis: names, radiusAxis: {max: 10}, series: [{type: 'lines', coordinateSystem: 'polar', data: [{coords: [[0, 'a'], [10, 'c']]}]}]
});
each('flatLines', Object.fromEntries(Object.entries({
    oneMissing: [2, 0, 0, 1, 1, 2, 2, 5, 1], negativeCount: [-1, 0, 0]
}).map(([key, data]) => [key, {
    ...throws, ...cartesian, series: [{type: 'lines', coordinateSystem: 'cartesian2d', polyline: true, data}]
}])));

// Nodes and links

const nodeLists = {null: [null], number: [3], children: [{name: 'a', children: [null, 1, 'b']}], emptyChildren: [{name: 'a', children: []}], zero: [{value: 0}]};
for (const type of ['tree', 'treemap', 'sunburst']) {
    each(type + 'Nodes', Object.fromEntries(Object.entries(nodeLists).map(([key, data]) => [key, {
        throws: ['null', 'children', ...(type === 'tree' ? [] : ['number'])].includes(key), series: [{type, data}, pie]
    }])));
}
const abc = ['a', 'b', 'c'].map(name => ({name}));
const links = (...pairs) => pairs.map(([source, target]) => ({source, target, value: 1}));
each('sankey', {
    cycle: {series: [{type: 'sankey', data: abc, links: links('ab', 'ba')}, pie], ...throws},
    self: {series: [{type: 'sankey', data: abc, links: links('aa')}, pie], ...throws},
    unknown: {series: [{type: 'sankey', data: abc, links: links('ax', 'ab')}, pie]}
});
each('graph', {
    category: {
        legend: {data: ['A', 'B']},
        series: [{
            type: 'graph', layout: 'none', categories: [{name: 'A'}, {name: 'B'}], links: [{source: 'n1', target: 'n2'}],
            data: [{name: 'n1', x: 10, y: 10, category: 0}, {name: 'n2', x: 50, y: 40, category: 5}, {name: 'n3', x: 80, y: 20, category: 1.5}]
        }]
    },
    takenName: {series: [{type: 'graph', layout: 'none', data: [{name: 'a', x: 0, y: 0}, {name: 'a', x: 5, y: 5}, {name: 'b', x: 9, y: 9}], links: links('ab')}], ...throws},
    ids: {
        series: [{type: 'graph', layout: 'none', data: [{id: 1, x: 0, y: 0}, {id: 2, x: 5, y: 5}],
            links: [{source: '1', target: '2'}, {source: 1, target: 0}]}]
    },
    unknownLink: {series: [{type: 'graph', layout: 'circular', data: abc, links: links('ax', 'xy', 'ab')}]}
});
for (const coordinateSystem of ['none', 'nope', 'view']) {
    for (const layout of ['none', 'circular', 'force', 'nope']) {
        cases[`graphOn_${coordinateSystem}_${layout}`] = shown({
            series: [{
                type: 'graph', coordinateSystem, layout, edgeSymbol: ['none', 'arrow'], force: {layoutAnimation: false},
                data: [{name: 'a', x: 0, y: 0}, {name: 'b', x: 1, y: 1}], links: links('ab')
            }, pie]
        }, {throws: coordinateSystem !== 'view' || layout === 'nope'});
    }
}

// Lists that are too short, and values of another type

for (const [key, list] of [['empty', []], ['one', [4]]]) {
    for (const type of ['scatter', 'effectScatter', 'line', 'pictorialBar', 'bar']) {
        cases[key + 'Lists' + type[0].toUpperCase() + type.slice(1)] = shown({
            ...cartesian,
            series: [{type, symbolSize: list, symbolOffset: list, symbolMargin: list, symbol: 'rect', itemStyle: {borderRadius: list, borderColor: '#123'},
                label: {show: true, padding: list, borderRadius: list}, data: [5]}]
        });
    }
    for (const type of ['pie', 'sunburst', 'tree', 'graph', 'chord', 'treemap']) {
        cases[key + 'Lists' + type[0].toUpperCase() + type.slice(1)] = shown({
            series: [{type, center: list, radius: list, edgeSymbol: list, label: {position: list}, data: [{name: 'a', value: 1}], links: []}]
        });
    }
    cases[key + 'ListsPadding'] = shown({
        title: {text: 'x', padding: list}, legend: {padding: list}, toolbox: {padding: list, feature: {restore: {}}},
        visualMap: {padding: list, max: 5}, ...cartesian, series: [{type: 'line', name: 'a', data: [1, 2]}]
    });
}
const bars = option => ({...cartesian, ...option, series: [{type: 'bar', data: [1, 25, 2]}]});
each('axis', {
    noColors: bars({
        xAxis: {...names, splitLine: {show: true, lineStyle: {color: []}}}, yAxis: {splitLine: {show: true, lineStyle: {color: []}}}
    }),
    noAreaColors: bars({yAxis: {splitArea: {show: true, areaStyle: {color: []}}}}),
    boundaryGapEmpty: bars({yAxis: {boundaryGap: []}}),
    boundaryGapOne: bars({yAxis: {boundaryGap: ['0%']}}),
    breakOfAList: bars({yAxis: {breaks: [{start: [], end: 20}]}}),
    breakOfText: {...throws, ...bars({yAxis: {breaks: [{start: 'abc', end: 20}]}})},
    breakOfEverything: {...throws, xAxis: {min: 0, max: 10, breaks: [{start: 0, end: 10, gap: 0}]}, yAxis: {}, series: [{type: 'scatter', data: [[1, 1], [5, 2]]}]},
    breakBeyondTheAxis: {...throws, xAxis: {min: 0, max: 10, breaks: [{start: -5, end: 20, gap: 0}]}, yAxis: {}, series: [{type: 'scatter', data: [[1, 1], [5, 2]]}]},
    breakOfALogFromZero: {...throws, xAxis: {type: 'log', breaks: [{start: 0, end: 7}]}, yAxis: {}, series: [{type: 'scatter', data: [[1, 1], [5, 2], [10, 3]]}]},
    emptyDate: {
        xAxis: {type: 'time'}, yAxis: {},
        series: [{type: 'line', data: [['2024-01-01', 1], ['', 2], ['2024-01-03', 3]]}, {type: 'scatter', data: ['', {value: ''}]}]
    },
    millisecond: {xAxis: {type: 'time'}, yAxis: {}, series: [{type: 'line', data: [[1577836800000, 1], [1577836800007, 2]]}]},
    hugeCategory: {xAxis: {type: 'category', data: [1e20]}, yAxis: {}, series: [{type: 'bar', label: {show: true}, data: [1.2e19]}]},
    numbersAsCategories: {xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'bar', data: [[2012, 5], [2013.5, 6]]}]},
    textAsType: {xAxis: {type: 'nope'}, yAxis: {}, series: [pie], ...throws},
    nullAnimation: {xAxis: {...names, animation: null}, yAxis: {animation: false}, legend: {animation: null}, series: [{type: 'bar', animation: null, data: [1]}]}
});
each('calendar', {
    dayLabelFalse: {calendar: {range: '2024-02', dayLabel: false, monthLabel: 3, yearLabel: 'x'}, series: [pie]},
    firstDayText: {...throws, calendar: {range: '2024-02', dayLabel: {firstDay: 'abc'}}, series: [pie]},
    cellSizeEmpty: {calendar: {range: ['2017-01-02', '2017-03-15'], cellSize: []}, series: [pie]}
});
each('radar', {
    noColors: {
        radar: {indicator: ['A', 'B', 'C'].map(name => ({name, max: 10})), splitArea: {areaStyle: {color: []}}, splitLine: {lineStyle: {color: []}}},
        series: [{type: 'radar', data: [{value: [1, 2, 3]}]}]
    },
    tinyMax: {
        radar: {axisTick: {show: true}, axisLabel: {show: true}, indicator: [{name: 'a', max: 1e-300}, {name: 'b', max: 110}, {name: 'c', max: 120}]},
        series: [{type: 'radar', data: [{value: [10, 20, 30]}]}]
    }
});
each('visualMap', {
    rangeOfOne: {
        xAxis: {}, yAxis: {}, visualMap: {min: 0, max: 10, calculable: true, range: [3], inRange: {color: ['#f00', '#00f']}},
        series: [{type: 'scatter', data: [[1, 2], [2, 5]]}]
    },
    ...Object.fromEntries(['bar', 'scatter', 'pie', 'funnel'].map(type => ['otherDimension_' + type, {
        ...cartesian, visualMap: {show: false, min: 0, max: 10, dimension: 7, inRange: {color: ['#f00', '#00f']}}, series: [{type, data: [1, 2]}]
    }])),
    splitNumberNull: {...bars(), visualMap: {type: 'piecewise', min: 0, max: 5, splitNumber: null}},
    splitNumberText: {...bars(), visualMap: {type: 'piecewise', min: 0, max: 5, splitNumber: 'auto'}},
    splitNumberZero: {...bars(), visualMap: {type: 'piecewise', min: 0, max: 5, splitNumber: 0}},
    categoriesOfLists: {...bars(), visualMap: {type: 'piecewise', categories: [[1]]}},
    categoriesWithNull: {...bars(), visualMap: {type: 'piecewise', categories: [null, 2]}},
    pieceOfAList: {...bars(), visualMap: {type: 'piecewise', pieces: [{value: [1]}]}},
    piecesOfALine: {
        ...throws, ...cartesian, visualMap: {show: false, pieces: [{gt: 0, color: 'red'}, {gt: 10, color: 'blue'}]}, series: [{type: 'line', data: [5, 15, 25]}]
    }
});

// Markers

const marked = (type, item) => ({...cartesian, series: [{type: 'bar', data: [1, 2, 4], [type]: {data: [item]}}]});
each('marker', {
    pointOfADimension: {...throws, ...marked('markPoint', {type: 'max', valueDim: 'nope'})},
    lineOfADimension: {...throws, ...marked('markLine', {type: 'min', valueDim: 'nope'})},
    areaOfACategory: marked('markArea', [{xAxis: 'a'}, {xAxis: 'nope'}]),
    areaOfNull: marked('markArea', [{xAxis: null}, {xAxis: 'b'}]),
    areaOfNoCoord: marked('markArea', [{coord: []}, {}]),
    lineOfNoCoord: marked('markLine', [{coord: []}, {}]),
    ...Object.fromEntries([[null, 1], [null, null], [1, null, 3, null, 5]].map((data, i) => ['medianWithNulls' + i, {
        xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'bar', data, markLine: {data: [{type: 'median'}]}}]
    }])),
    ...Object.fromEntries(Object.entries({
        pie: {data: [1, 2]}, funnel: {data: [1, 2]}, gauge: {data: [1]}, treemap: {data: [{name: 'a', value: 1}]}, graph: {layout: 'circular', data: abc}
    }).map(([type, series]) => ['lineOn_' + type, {series: [{type, ...series, markLine: {data: [{type: 'max'}]}}], ...throws}]))
});

// Pictures that cannot be read, colors that are none

each('symbol', Object.fromEntries(Object.entries({
    minified: 'path://M0 16a16 16 0 0132 0 16 16 0 01-32 0z', endsEarly: 'path://M10,20 L30', onlyAnEnd: 'path://z', shortCurve: 'path://M0 0 C1 2 3',
    shortArc: 'path://M0 0 A1', empty: '', none: 'none', unknown: 'nope'
}).map(([key, symbol]) => [key, {xAxis: {max: 2}, yAxis: {max: 2}, series: [{type: 'scatter', data: [[1, 1]], symbol, symbolSize: 40}]}])));
cases.colorOfText = {
    ...shown({xAxis: {max: 2}, yAxis: {max: 2}, series: [{type: 'scatter', data: [[1, 1]], symbolSize: 40, itemStyle: {color: 'rgba(a,b,c,1)'}}]}),
};
cases.colorOfText.steps.push(['mouse', 'mousemove', 180, 150], ['frame', 300], ['mouse', 'mousemove', 5, 5], ['frame', 300]);
each('styleOfNull', Object.fromEntries(['bar', 'pictorialBar', 'scatter', 'funnel'].map(type => [type, {
    ...cartesian, series: [{type, symbol: 'rect', itemStyle: {color: '#123456', opacity: 0.4}, data: [{value: 1, itemStyle: {color: null, opacity: null}}, 2]}]
}])));

// More items than colors

each('fewColors', {
    ...Object.fromEntries(['pie', 'funnel'].map(type => [type, {
        legend: {}, series: [{type, data: abc.map(({name}, i) => ({name, value: i + 1}))},
            {type, color: ['#f00', '#0f0'], data: ['d', 'e', 'f', 'g'].map((name, i) => ({name, value: i + 1}))}]
    }])),
    ...Object.fromEntries(['graph', 'sunburst'].map(type => [type, {
        series: [['a', 'b', 'c'], ['d', 'e', 'f']].map((list, i) => ({
            type, layout: 'none', ...(i ? {color: ['#f00']} : {}), categories: list.map(name => ({name})),
            data: list.map((name, k) => ({name, value: 1, x: k, y: k, category: k}))
        }))
    }]))
});

// Datasets

const source = [['c', 'v'], ['a', 1], ['b', 2]];
each('dataset', {
    pieEncoded: {dataset: {source}, series: [{type: 'pie', encode: {x: 'c', y: 'v'}}]},
    funnelEncoded: {dataset: {source}, series: [{type: 'funnel', encode: {x: 'c', y: 'v'}}]},
    funnelHorizontal: {dataset: {source}, series: [{type: 'funnel', encode: {x: 'c', y: 'v'}, orient: 'horizontal', minSize: '10%', sort: 'none'}]},
    noColumn: {...throws, xAxis: {}, yAxis: {}, series: [{type: 'scatter', encode: {x: 0, y: [-1, 9, 0.5, 1]}, data: [[1, 2], [3, 4]]}]},
    nullCorner: {xAxis: {type: 'category'}, yAxis: {}, legend: {}, dataset: {source: [[null, '2015', '2016'], ['u', 1, 2], ['v', 3, 4]]},
        series: [{type: 'bar'}, {type: 'bar'}]},
    header: {xAxis: {type: 'category'}, yAxis: {}, dataset: {source: [['p', 'a'], ['unit', 'kg'], ['u', 1], ['v', 2]], sourceHeader: 2}, series: [{type: 'bar'}]},
    dimensions: {
        xAxis: {type: 'category'}, yAxis: {}, legend: {},
        dataset: {dimensions: [{name: 'p'}, {name: 'a', type: 'float'}, {name: 'b', displayName: 'BB'}], source: [['u', 1, 20], ['v', 2, 50]]},
        series: [{type: 'bar', encode: {x: 'p', y: 'b'}}, {type: 'bar'}]
    },
    keys: {xAxis: {type: 'category'}, yAxis: {}, dataset: {source: [{b: 1, 10: 2, 3: 4, '01': 5, '-1': 6}, {b: 2, 10: 3, 3: 5, '01': 6, '-1': 7}]},
        series: [{type: 'bar'}, {type: 'bar'}]},
    number: {xAxis: {type: 'category'}, yAxis: {}, dataset: {source: 5}, series: [{type: 'bar'}, pie], ...throws},
    text: {xAxis: {type: 'category'}, yAxis: {}, dataset: {source: 'text'}, series: [{type: 'bar'}, pie], ...throws},
    circle: {
        xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'bar', datasetId: 'a'}, pie],
        dataset: [['a', 'b'], ['b', 'a']].map(([id, fromDatasetId]) => ({id, fromDatasetId, transform: {type: 'sort', config: {dimension: 1, order: 'asc'}}})),
        ...throws
    },
    ofItself: {
        xAxis: {type: 'category'}, yAxis: {}, dataset: {source: [['a', 3], ['b', 1]], transform: {type: 'sort', config: {dimension: 1, order: 'asc'}}},
        series: [{type: 'bar'}, pie], ...throws
    }
});
const transformed = (transform, more) => ({
    xAxis: {type: 'category'}, yAxis: {}, dataset: [{source: [['a', 3], ['b', 1]]}, {transform}], series: [{type: 'bar', datasetIndex: 1}, pie], ...more
});
each('transform', Object.fromEntries(Object.entries({
    noConfig: {type: 'filter'}, noDimension: {type: 'filter', config: {dimension: 'nope', gt: 0}}, noOperator: {type: 'filter', config: {dimension: 1, between: 0}},
    text: {type: 'filter', config: 'text'}, and: {type: 'filter', config: {and: 5}}, order: {type: 'sort', config: {dimension: 1, order: 'up'}},
    sortDimension: {type: 'sort', config: {dimension: 7, order: 'asc'}}, type: {type: 'nope'}, nothing: {}, sortOfLists: {type: 'sort', config: [[]]},
    dimensionEmpty: {type: 'filter', config: {dimension: '', gte: 0}}, dimensionZeroOne: {type: 'filter', config: {dimension: '01', gte: 0}},
    dimensionTrue: {type: 'filter', config: {dimension: true, gte: 0}}, dimensionFraction: {type: 'filter', config: {dimension: 1.5, gte: 0}}
}).map(([key, transform]) => [key, transformed(transform, throws)])));

// Sorted bars

cases.sortedBarsFewer = {
    steps: [
        ['setOption', {animation: false, xAxis: {}, yAxis: {type: 'category', data: ['a', 'b', 'c', 'd'], inverse: true},
            series: [{type: 'bar', realtimeSort: true, data: [10, 20, 0]}]}], ['frame', 16], ['frame', 300],
        ['setOption', {series: [{type: 'bar', data: [10, 20, 0]}]}], ['frame', 16], ['frame', 300]
    ]
};
cases.sortedBarsOfRows = shown({
    xAxis: {}, yAxis: {type: 'category', data: ['a', 'b', 'c']}, series: [{type: 'bar', realtimeSort: true, data: [[1, 7], [3, 9], [5, 4]]}]
});
cases.repeatedSymbols = shown({
    ...cartesian,
    series: [{type: 'pictorialBar', symbol: 'rect', symbolRepeat: true,
        data: [{value: 10, symbolMargin: 'abc'}, {value: 20, symbolBoundingData: [1]}, {value: 30}]}]
});

// Timelines

for (const [key, data] of Object.entries({names: ['a', 'b'], numbers: ['1', '2'], dates: ['2002-01-01', '2003-01-01'], nothing: []})) {
    cases['timelineOf_' + key] = {
        steps: [undefined, 'category', 'time', 'value'].flatMap(axisType => [
            ['setOption', {baseOption: {animation: false, timeline: {data, axisType}, ...cartesian, series: [{type: 'bar', data: [1, 2]}]},
                options: [{title: {text: 'x'}}, {}]}, {notMerge: true}],
            ['frame', 16]
        ])
    };
}

// The pointer and the actions

const moves = (option, more, ...steps) => {
    const one = shown(option, more);
    return {...one, steps: [...one.steps.slice(0, 2), ...steps.flatMap(step => [step, ['frame', 100]])]};
};
cases.showTipWithoutCoordinates = moves(
    {tooltip: {}, xAxis: {}, yAxis: {}, series: [{type: 'lines', coordinateSystem: 'cartesian2d', data: [{coords: [[1, 1], [2, 3]]}, {coords: [[5, 1], [2, 8]]}]}]},
    {},
    ...[0, 1, 999].map(dataIndex => ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex}]),
    ['dispatchAction', {type: 'updateAxisPointer', seriesIndex: 0, dataIndex: 0}], ['dispatchAction', {type: 'hideTip'}]
);
for (const type of ['continuous', 'piecewise']) {
    cases[type + 'OfAnotherDimension'] = moves(
        {xAxis: {}, yAxis: {}, visualMap: {type, min: 0, max: 10, dimension: 9}, series: [{type: 'scatter', data: [[1, 2], [2, 5]]}]},
        {}, ...[180, 200, 220, 240, 260, 280].map(y => ['mouse', 'mousemove', 12, y])
    );
}
cases.unknownActions = moves(
    {...cartesian, tooltip: {}, legend: {}, dataZoom: {}, series: [{type: 'bar', name: 's', data: [1, 2, 3]}]}, {},
    ['dispatchAction', {type: 'highlight', seriesIndex: 9, dataIndex: 3}], ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 99}],
    ['dispatchAction', {type: 'highlight', seriesName: 'nope', name: 'nope'}], ['dispatchAction', {type: 'showTip', seriesIndex: 9, dataIndex: 0}],
    ['dispatchAction', {type: 'legendToggleSelect', name: 'nope'}], ['dispatchAction', {type: 'legendToggleSelect'}],
    ['dispatchAction', {type: 'dataZoom', dataZoomIndex: 7, start: 10}], ['dispatchAction', {type: 'dataZoom', start: 'x', end: null}],
    ['dispatchAction', {type: 'select', seriesIndex: 0}]
);

// A chart without a size

const tree = {name: 'r', children: [{name: 'A', value: 1}, {name: 'B', value: 2}]};
const every = {
    bar: bars(), line: {...cartesian, series: [{type: 'line', smooth: true, areaStyle: {}, data: [1, 2, 3]}]},
    components: {
        ...cartesian, legend: {}, title: {text: 'T'}, tooltip: {trigger: 'axis'}, toolbox: {feature: {restore: {}}}, visualMap: {min: 0, max: 3},
        dataZoom: [{type: 'slider', orient: 'horizontal'}, {type: 'slider', orient: 'vertical'}, {type: 'inside'}], series: [{type: 'bar', name: 's', data: [1, 2, 3]}]
    },
    candlestick: {...cartesian, dataZoom: {}, series: [{type: 'candlestick', data: [[1, 2, 0.5, 3], [1, 2, 0.5, 3], [1, 2, 0.5, 3]]}]},
    boxplot: {...cartesian, series: [{type: 'boxplot', data: [[1, 2, 3, 4, 5], [1, 2, 3, 4, 5]]}]},
    pictorialBar: {...cartesian, series: [{type: 'pictorialBar', symbol: 'rect', symbolRepeat: true, symbolSize: ['100%', 10], data: [1, 2, 3]}]},
    pie: {series: [{type: 'pie', data: [1, 2]}]}, funnel: {series: [{type: 'funnel', data: [1, 2]}]}, gauge: {series: [{type: 'gauge', data: [{value: 50}]}]},
    radar: {radar: {indicator: ['a', 'b', 'c'].map(name => ({name, max: 3}))}, series: [{type: 'radar', data: [{value: [1, 2, 3]}]}]},
    treemap: {series: [{type: 'treemap', data: [tree]}]}, tree: {series: [{type: 'tree', data: [tree]}]}, sunburst: {series: [{type: 'sunburst', data: [tree]}]},
    sankey: {series: [{type: 'sankey', data: abc, links: links('ab')}]}, chord: {series: [{type: 'chord', data: abc, links: links('ab')}]},
    graph: {series: [{type: 'graph', layout: 'force', force: {layoutAnimation: false}, data: abc, links: links('ab')}]},
    heatmap: {...cartesian, yAxis: names, visualMap: {max: 3}, series: [{type: 'heatmap', data: [[0, 0, 1], [1, 1, 2]]}]},
    calendar: {calendar: {range: '2017'}, visualMap: {max: 3}, series: [{type: 'heatmap', coordinateSystem: 'calendar', data: [['2017-01-02', 1]]}]},
    polar: {polar: {}, angleAxis: names, radiusAxis: {}, series: [{type: 'bar', coordinateSystem: 'polar', data: [1, 2]}]},
    parallel: {parallelAxis: [{dim: 0, name: 'a'}, {dim: 1, name: 'b'}], series: [{type: 'parallel', data: [[1, 2]]}]},
    themeRiver: {singleAxis: {type: 'time'}, series: [{type: 'themeRiver', data: [['2015/11/08', 10, 'DQ'], ['2015/11/09', 15, 'DQ']]}]},
    matrix: {matrix: {x: {data: ['a']}, y: {data: ['b']}}, visualMap: {max: 3}, series: [{type: 'heatmap', coordinateSystem: 'matrix', data: [['a', 'b', 1]]}]}
};
for (const [key, option] of Object.entries(every)) {
    cases['withoutSize_' + key] = {
        width: 0, height: 0,
        steps: [
            ['setOption', {animation: false, ...option}], ['frame', 16], ['resize', 0, 300], ['frame', 16], ['resize', 300, 0], ['frame', 16],
            ['resize', 0.5, 0.5], ['frame', 16], ['resize', 400, 300], ['frame', 16]
        ],
        throws: ['sankey', 'graph'].includes(key)
    };
}

module.exports = cases;
