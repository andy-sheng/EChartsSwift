'use strict';

const axes = {grid: {left: 40, right: 20, top: 30, bottom: 30}, xAxis: {type: 'category'}, yAxis: {}};
const values = {xAxis: {}, yAxis: {}, grid: axes.grid};
const tree = [
    {name: 'a', value: 9, children: [{name: 'a1', value: 4}, {name: 'a2', value: 5, children: [{name: 'a21', value: 2}]}]},
    {name: '', value: 6, children: [{name: 'b1', value: 6}]},
    {name: 'c', value: 3}
];
const nodes = [{name: 'x'}, {name: 'y'}, {name: 'z'}, {name: 'w'}];
const links = [
    {source: 'x', target: 'y', value: 3}, {source: 'x', target: 'z', value: 2}, {source: 'y', target: 'w', value: 1},
    {source: 'z', target: 'w', value: 2}
];
const named = [{name: 'one', value: 5}, {name: 'two', value: 3}, {name: '', value: 2}, {name: 'four', value: 4}];
const pairs = [['a', 3], ['b', 5], ['c', 2], ['d', 4]];
/** An option for every type of series that has colors to tell its data apart */
const charts = {
    line: {...axes, series: [
        {type: 'line', name: 'L', data: pairs, areaStyle: {}},
        {type: 'line', name: 'M', data: pairs.map(([x, y]) => [x, 6 - y]), symbolSize: 12}
    ]},
    bar: {...axes, series: [{type: 'bar', name: 'L', data: pairs}, {type: 'bar', name: 'M', data: pairs}]},
    barByData: {...axes, series: [{type: 'bar', colorBy: 'data', data: pairs}, {type: 'bar', colorBy: 'data', data: pairs}]},
    pie: {legend: {}, series: [
        {type: 'pie', radius: 60, center: ['25%', '50%'], data: named}, {type: 'pie', radius: 60, center: ['75%', '50%'], data: named}
    ]},
    scatter: {...values, series: [{type: 'scatter', symbolSize: 30, data: [[1, 2], [3, 4], [5, 1]]}]},
    effectScatter: {...values, series: [{type: 'effectScatter', symbolSize: 30, data: [[1, 2], [3, 4], [5, 1]]}]},
    radar: {
        radar: {indicator: ['p', 'q', 'r', 's'].map(name => ({name, max: 10}))}, legend: {},
        series: [{type: 'radar', areaStyle: {}, data: [
            {name: 'one', value: [3, 5, 7, 9]}, {name: 'two', value: [8, 4, 6, 2]}, {name: 'three', value: [1, 9, 2, 5]}
        ]}]
    },
    tree: {series: [{type: 'tree', data: [{name: 'root', children: tree}]}]},
    treemap: {series: [{type: 'treemap', data: tree, leafDepth: 2}]},
    sunburst: {series: [{type: 'sunburst', data: tree, radius: [20, 150]}]},
    graph: {legend: {}, series: [{type: 'graph', layout: 'circular', symbolSize: 40, data: nodes, links,
        categories: [{name: 'k0'}, {name: 'k1'}]}]},
    chord: {series: [{type: 'chord', data: nodes, links}]},
    chordGradient: {series: [{type: 'chord', data: nodes, links, lineStyle: {color: 'target'}}]},
    sankey: {series: [{type: 'sankey', data: nodes, links, lineStyle: {color: 'source'}}]},
    sankeyTarget: {series: [{type: 'sankey', data: nodes, links, lineStyle: {color: 'target'}}]},
    gauge: {series: [{type: 'gauge', progress: {show: true}, data: [{name: 'speed', value: 40}, {name: 'other', value: 70}]}]},
    funnel: {legend: {}, series: [{type: 'funnel', data: named}]},
    parallel: {
        parallelAxis: [0, 1, 2].map(dim => ({dim})),
        series: [{type: 'parallel', data: [[1, 2, 3], [3, 1, 2], [2, 3, 1]]}]
    },
    boxplot: {...axes, series: [{type: 'boxplot', data: [[1, 2, 3, 4, 5], [2, 3, 4, 6, 7]]}]},
    candlestick: {...axes, series: [{type: 'candlestick', data: [[1, 3, 0, 4], [3, 2, 1, 5], [2, 4, 1, 6]]}]},
    lines: {...values, xAxis: {max: 10}, yAxis: {max: 10}, series: [
        {type: 'lines', coordinateSystem: 'cartesian2d', data: [{coords: [[1, 1], [5, 6]]}, {coords: [[2, 8], [9, 3]]}]}
    ]},
    heatmap: {...axes, yAxis: {type: 'category'}, visualMap: {min: 0, max: 5, inRange: {color: ['#fff', '#f00']}}, series: [
        {type: 'heatmap', data: [['a', 'p', 1], ['b', 'p', 4], ['a', 'q', 3]]}
    ]},
    pictorialBar: {...axes, series: [
        {type: 'pictorialBar', symbol: 'triangle', data: pairs}, {type: 'pictorialBar', symbolRepeat: true, symbol: 'rect', data: pairs}
    ]},
    themeRiver: {singleAxis: {type: 'value'}, series: [{type: 'themeRiver', data: [
        [1, 3, 'A'], [2, 5, 'A'], [3, 2, 'A'], [1, 4, 'B'], [2, 2, 'B'], [3, 6, 'B']
    ]}]}
};
const still = (option, ...more) => ({
    steps: [option, ...more].flatMap(option => [['setOption', {animation: false, ...option}], ['frame', 16]])
});
const byName = (prefix, change) => Object.fromEntries(
    Object.entries(charts).map(([name, option]) => [prefix + name[0].toUpperCase() + name.slice(1), change(option)]));
const dots = {symbol: 'circle', dashArrayX: [[8, 8], [0, 8, 8, 0]], dashArrayY: [6, 0], symbolSize: 0.8, color: 'rgba(255,255,255,0.9)'};
const bars = (option, series) => still({...charts.bar, ...option, ...(series && {series})});
const oneDecal = decal => bars({}, [{type: 'bar', data: pairs, itemStyle: {decal}}]);
const label = (aria, option = charts.bar) => still({...option, aria});

module.exports = {
    // The palette of the decals on every series
    ...byName('ariaDecal', option => still({aria: {enabled: true, decal: {show: true}}, ...option})),
    // Decals of the option, of the series and of some of its items
    ...byName('decal', option => still({...option, series: option.series.map(series => ({
        ...series,
        itemStyle: {decal: {dashArrayX: [2, 4], dashArrayY: 3, rotation: 0.5}},
        data: series.data.map((item, i) => (i !== 1 ? item
            : {...(Array.isArray(item) ? {value: item} : item), itemStyle: {decal: dots}}))
    }))})),
    decalCustom: still({...axes, aria: {decal: {show: true}}, series: [{type: 'custom', data: pairs, renderItem: params => ({
        type: 'circle', shape: {cx: 100 + params.dataIndex * 80, cy: 150, r: 30},
        style: {fill: '#aaf', decal: params.dataIndex % 2 ? {symbol: 'circle', dashArrayX: 6, dashArrayY: 6} : null}
    })}]}),
    // What a decal can have
    decalSymbols: bars({}, ['circle', 'triangle', 'roundRect', 'emptyDiamond', 'line', 'path://M0,0 L10,0 L10,20 z', 'arrow', 'none']
        .map(symbol => ({type: 'bar', data: [3, 4], itemStyle: {decal: {symbol, dashArrayX: 12, dashArrayY: [20, 3]}}}))),
    decalSymbolRows: oneDecal({symbol: [['circle', 'rect'], 'triangle', ['pin']], dashArrayX: [10, 4], dashArrayY: [10, 2]}),
    decalSymbolList: oneDecal({symbol: ['circle', 'rect', 'triangle'], symbolKeepAspect: false, dashArrayX: [10, 4, 6], dashArrayY: 7.5}),
    decalSymbolEmpty: oneDecal({symbol: [], dashArrayX: [[5, 3], 4, [1, 2, 3]], dashArrayY: [3.2, 1, 2]}),
    decalDashEmpty: oneDecal({dashArrayX: [], dashArrayY: 5}),
    decalDashZero: oneDecal({dashArrayX: 0, dashArrayY: 0, backgroundColor: '#ff0'}),
    decalDashEmptyLine: oneDecal({dashArrayX: [[0, 0], [4, 2]], dashArrayY: [5, 1]}),
    decalBackground: oneDecal({backgroundColor: 'rgba(0,0,255,0.3)', color: '#0f0', rotation: Math.PI / 4}),
    decalBackgroundNone: oneDecal({backgroundColor: 'none', symbolSize: 0.4}),
    decalMaxTile: oneDecal({dashArrayX: [[7, 2], [5, 6], [9, 4]], dashArrayY: [11, 8], maxTileWidth: 100, maxTileHeight: 20}),
    decalGradientColor: oneDecal({color: {type: 'linear', x: 0, y: 0, x2: 1, y2: 0, colorStops: [
        {offset: 0, color: '#f00'}, {offset: 1, color: '#00f'}
    ]}}),
    // With an own list, and with an own decal of a series or an item, which is merged with the one of the palette
    ariaDecals: bars({aria: {decal: {show: true, decals: [dots, {symbol: 'triangle'}]}}},
        [0, 1, 2].map(i => ({type: 'bar', name: 's' + i, data: pairs}))),
    ariaDecalsOne: bars({aria: {decal: {show: true, decals: dots}}}),
    ariaDecalMerged: bars({aria: {decal: {show: true}}}, [
        {type: 'bar', data: pairs, itemStyle: {decal: {color: '#f00'}}},
        {type: 'bar', colorBy: 'data', data: [3, {value: 4, itemStyle: {decal: {symbolSize: 0.5}}}, 5]}
    ]),
    ariaDecalSameName: bars({aria: {decal: {show: true}}}, ['a', 'b', 'a'].map(name => ({type: 'bar', name, data: pairs}))),
    ariaDecalScopes: still({aria: {decal: {show: true}}, series: [
        {type: 'pie', radius: 50, center: [100, 100], data: named}, {type: 'funnel', left: 200, width: 150, data: named},
        {type: 'pie', radius: 50, center: [450, 100], data: named.slice(1)}
    ]}),
    ariaDecalLegend: {steps: [
        ['setOption', {animation: false, aria: {decal: {show: true}}, legend: {itemWidth: 30}, ...charts.bar}], ['frame', 16],
        ['dispatchAction', {type: 'legendToggleSelect', name: 'L'}], ['frame', 16],
        ['dispatchAction', {type: 'legendToggleSelect', name: 'L'}], ['frame', 16]
    ]},
    ariaDecalLegendPie: {steps: [
        ['setOption', {animation: false, aria: {decal: {show: true}}, ...charts.pie}], ['frame', 16],
        ['dispatchAction', {type: 'legendToggleSelect', name: 'two'}], ['frame', 16]
    ]},
    legendDecal: bars({legend: {itemStyle: {decal: dots}, data: ['L', {name: 'M', itemStyle: {decal: {symbol: 'triangle'}}}]}}),
    legendDecalNone: bars({aria: {decal: {show: true}}, legend: {itemStyle: {decal: 'none'}}}),
    ariaDecalLevels: still({aria: {decal: {show: true}}, series: [{type: 'treemap', data: tree, levels: [
        {}, {decal: [dots, {symbol: 'triangle'}]}, {itemStyle: {decal: {color: '#0f0'}}}
    ]}]}),
    // Changes of the option, the same names keep their decals
    ariaDecalUpdate: still({...charts.bar, aria: {decal: {show: true}}},
        {series: [{type: 'bar', name: 'M', data: pairs}, {type: 'bar', name: 'N', data: pairs}, {type: 'bar', name: 'L', data: pairs}]},
        {aria: {decal: {show: false}}}, {aria: {decal: {show: true, decals: [dots]}}}, {aria: {enabled: false}}),
    ariaDecalAnimated: {steps: [
        ['setOption', {aria: {decal: {show: true}}, ...charts.pie}], ['frame', 16], ['frame', 400], ['frame', 1000],
        ['mouse', 'mousemove', 160, 180], ['frame', 100], ['frame', 1000]
    ]},
    // The bars change their places and sizes, and with them those of their decals.
    ariaDecalSort: {steps: [
        ['setOption', {
            aria: {decal: {show: true}}, xAxis: {max: 'dataMax'}, yAxis: {type: 'category', data: ['a', 'b', 'c'], inverse: true, max: 1},
            animationDuration: 0, animationDurationUpdate: 1000, animationEasing: 'linear', animationEasingUpdate: 'linear',
            series: [{type: 'bar', realtimeSort: true, data: [3, 5, 4], label: {show: true, valueAnimation: true}}]
        }], ['frame', 0], ['frame', 150], ['frame', 2000],
        ...[[9, 5, 8], [9, 20, 12]].flatMap(data => [['setOption', {series: [{data}]}], ['frame', 16], ['frame', 400], ['frame', 2000]])
    ]},

    // The description
    ariaOff: label(undefined),
    ariaEmpty: label({}),
    ariaShow: label({show: true}),
    ariaShowFalse: label({show: false}),
    ariaLabelOff: label({label: {enabled: false}, decal: {show: true}}),
    ariaDescription: label({enabled: true, label: {description: 'A chart about nothing'}}),
    ariaTitle: label({}, {...charts.bar, title: {text: 'Sales'}}),
    ariaTitleList: label({}, {...charts.bar, title: [{text: 'First {seriesCount}'}, {text: 'Second'}]}),
    ariaTitleEmpty: label({}, {...charts.bar, title: {subtext: 'only that'}}),
    ariaSingle: label({}, {...axes, series: [{type: 'line', data: [120, 200, null, '-', 70.55]}]}),
    ariaSingleName: label({}, {...axes, series: [{type: 'line', name: 'Mail', data: [120, 200]}]}),
    ariaNoSeries: label({}, {title: {text: 'Nothing'}, xAxis: {}, yAxis: {}}),
    ariaMaxCount: label({data: {maxCount: 2}, series: {maxCount: 1}}),
    ariaManyData: label({}, {...axes, series: [{type: 'bar', data: Array.from({length: 25}, (_, i) => i * i)}]}),
    ariaManySeries: label({}, {...axes, series: Array.from({length: 12}, (_, i) => ({type: 'bar', name: 'n' + i, data: [i]}))}),
    // The deprecated place of the texts
    ariaTexts: label({
        general: {withTitle: 'About { title }.', withoutTitle: 'No title.'},
        series: {
            multiple: {
                prefix: ' {seriesCount} of {seriesCount}:', withName: ' {seriesId} {seriesName} ({ seriesType}) {unknown} {',
                withoutName: ' {seriesId} {seriesName}', separator: {middle: ' | ', end: ' END'}
            }
        },
        data: {allData: ' all ', partialData: ' first {displayCnt} ', withName: '{name}={value}', withoutName: '<{value}>',
            separator: {middle: '; ', end: ' #'}, maxCount: 3}
    }, {...values, series: [
        {type: 'scatter', name: 'dots', data: [[1, 2], [3, 4]]}, {type: 'scatter', data: [[1, 2], {name: 'n', value: [3, 4]}, [5, 6], [7, 8]]}
    ]}),
    ariaExclude: label({label: {data: {excludeDimensionId: [0, 2]}}}, {...values, series: [
        {type: 'scatter', data: [[1, 2, 3, 4], [5, 6, 7, 8]]}
    ]}),
    // The volume is no dimension of the series.
    ariaCandlestickVolume: label({}, {...axes, xAxis: {type: 'category', data: ['x', 'y', 'z']}, series: [
        {type: 'candlestick', data: [[1, 3, 0, 4, 100], {value: [3, 2, 1, 5, 200]}, [2, 4, 1, 6, 300]]}
    ]}),
    ariaCandlestickDimensions: label({}, {...axes, xAxis: {type: 'category', data: ['x', 'y', 'z']}, series: [
        {type: 'candlestick', dimensions: ['o', 'c', 'l', 'h', 'v'], data: [[1, 3, 0, 4, 100], [3, 2, 1, 5, 200], [2, 4, 1, 6, 300]]}
    ]}),
    ariaBoxplotMore: label({}, {...axes, xAxis: {type: 'category', data: ['x', 'y']}, series: [
        {type: 'boxplot', data: [[1, 2, 3, 4, 5, 6, 7], [2, 3, 4, 6, 7, 8, 9]]}
    ]}),
    ariaChinese: {locale: 'ZH', ...label({}, {...charts.pie, title: {text: '标题'}})},
    ariaTypes: label({label: {series: {maxCount: 20}, data: {maxCount: 1}}}, {
        ...axes, radar: charts.radar.radar,
        series: ['line', 'bar', 'pie', 'scatter', 'radar', 'gauge', 'funnel', 'treemap', 'sunburst', 'sankey']
            .map(type => charts[type].series[0])
    }),
    ariaUpdate: still({...charts.bar, aria: {}}, {title: {text: 'New'}}, {series: [{type: 'line', name: 'L'}]},
        {aria: {label: {description: 'Own'}}}, {aria: {enabled: false}, title: {text: 'Newer'}}),
    ariaLegend: {steps: [
        ['setOption', {animation: false, aria: {}, legend: {}, ...charts.bar}], ['frame', 16],
        ['dispatchAction', {type: 'legendToggleSelect', name: 'L'}], ['frame', 16]
    ]}
};
