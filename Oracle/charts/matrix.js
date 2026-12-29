'use strict';

const still = (option, ...more) => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const convert = (method, finder, opt, ...values) => values.map(value => ['convert', method, finder, value, opt]);
const names = (prefix, count) => Array.from({length: count}, (_, i) => prefix + i);
/** A value for every cell */
const cells = (xs, ys, seed = 1) => xs.flatMap((x, i) => ys.map((y, j) => [x, y, (i * 37 + j * 91 + seed * 53) % 100]));
const on = (type, data, option) => ({type, coordinateSystem: 'matrix', data, ...option});
const move = (x, y) => [['mouse', 'mousemove', x, y], ['frame', 16], ['frame', 400]];

const treeX = [
    {value: 'A', children: ['A1', {value: 'A2', children: ['A21', 'A22', 'A23']}]},
    'B',
    {value: 'C', children: [{value: 'C1', size: 60}, 'C2']}
];
const treeY = [{value: 'U', children: ['U1', 'U2']}, {value: 'V', children: ['V1']}, 'W'];

module.exports = {
    matrixSimple: still({
        matrix: {x: {data: names('x', 5)}, y: {data: names('y', 4)}},
        series: [on('scatter', cells(names('x', 5), names('y', 4)), {symbolSize: val => val[2] / 5 + 4})]
    }),
    matrixTree: still({
        matrix: {x: {data: treeX, levelSize: 24, label: {color: '#a00'}}, y: {data: treeY, levelSize: '12%', levels: [null, {levelSize: 50}]},
            top: 20, bottom: 20},
        series: [on('scatter', [['A21', 'U2'], ['A', 'U'], [0, 0], [1, 2], ['C2', 'W'], ['none', 'W'], [2.4, 1], [-1, 'V1'], ['C', -1]],
            {symbolSize: 12})]
    }),
    matrixLengths: still({matrix: {x: {length: 6, dividerLineStyle: {color: '#00f', width: 3}}, y: {length: 3}, left: 20, right: 20, height: 200}}),
    /** The cells are those of the data. */
    matrixCollected: animated(
        {matrix: {x: {levelSize: 30}, y: {}}, series: [on('scatter', [['a', 'k', 1], ['b', 'l', 2], [2017, 'k', 3], ['a', 5, 4]], {symbolSize: 20})]},
        {series: [{data: [['b', 'm', 1], ['c', 'k', 2]]}]},
        {matrix: {y: {show: false}}}
    ),
    matrixDuplicates: still({
        matrix: {
            x: {data: ['same', 'same', null, 'X3', {value: 'X7', children: [null, 'same', {value: 'last', label: {color: '#0a0'}}]}, {value: 12}, 7]},
            y: {data: [{value: 'P', children: ['same', 'other']}, {value: 'Q', children: ['same', 'other']}, 'Y1', {}]}
        },
        series: [on('scatter', [['same', 'same'], ['X3', 'other'], ['X8', 'Q'], [1, 3], ['X9', 'Y2']], {symbolSize: 12})]
    }),
    matrixNothing: still({matrix: [{x: {data: 'wrong'}, y: {data: []}, right: '55%'}, {x: {data: []}, y: {data: ['a', 'b']}, left: '55%'}]}),
    matrixHidden: still({
        matrix: [
            {x: {data: ['a', 'b', 'c'], show: false}, y: {data: ['k', 'l']}, right: '55%', bottom: '55%'},
            {x: {data: ['a', 'b', 'c'], levelSize: 40}, y: {data: ['k', 'l'], show: false, levelSize: 40}, left: '55%', bottom: '55%'},
            {x: {data: ['a', 'b', 'c'], show: false}, y: {data: ['k', 'l'], show: false}, right: '55%', top: '55%'},
            {x: {data: [{value: 'a', size: 30}, {value: 'b', size: '20%'}], show: false}, y: {data: [{value: 'k', size: 20}, 'l']}, left: '55%', top: '55%'}
        ],
        series: [0, 1, 2, 3].map(matrixIndex => on('scatter', [['b', 'l']], {matrixIndex}))
    }),
    matrixSizes: still({matrix: {
        x: {data: [{value: 'a', size: 100}, {value: 'b', size: '50%'}, {value: 'c', size: 400}, 'd'], levelSize: '30'},
        y: {data: [{value: 'k', size: 10}, {value: 'l', size: 'wrong'}, {value: 'm', size: -5}], levelSize: 60}
    }}),
    matrixCells: still({matrix: {
        x: {data: names('x', 6), itemStyle: {color: '#eef'}, label: {fontWeight: 'bold', padding: 8}},
        y: {data: [...names('y', 4), {value: 'own', itemStyle: {color: '#fdd', borderColor: '#f00', borderWidth: 2}, label: {rotate: 45}}]},
        body: {
            itemStyle: {color: '#fafafa', borderColor: '#aaa', borderType: 'dashed'}, label: {fontSize: 10},
            data: [
                {coord: [0, 0], value: 'one'},
                {coord: ['x1', ['y0', 'y2']], value: 'column', itemStyle: {color: '#cfc'}},
                {coord: [['x2', 'x4'], 'y1'], value: 'merged', mergeCells: true, itemStyle: {color: '#fc8', borderWidth: 3}, label: {fontSize: 20}},
                {coord: [[3, 4], [2, 3]], value: 'two\nlines', mergeCells: true, z2: 40},
                {coord: ['x0', null], coordClamp: true, itemStyle: {color: '#9cf'}},
                {coord: [null, 'own'], coordClamp: true, mergeCells: true, value: 'the entire row is one cell'},
                {coord: ['x5', ['y1', 'y99']], coordClamp: true, value: 'clamped'},
                {coord: ['missing', 0], value: 'no'}, {coord: 'wrong'}, {value: 'without coord'}, {coord: [[], 1]}
            ]
        },
        corner: {itemStyle: {color: '#ddd'}, data: [{coord: [-1, -1], value: 'corner', label: {position: 'insideTopLeft'}}]}
    }}),
    matrixMergeUnion: still({
        matrix: {
            x: {data: names('x', 8)}, y: {data: names('y', 7)},
            body: {data: [
                {coord: [[1, 2], [1, 2]], mergeCells: true, value: 'first', itemStyle: {color: '#fcc'}},
                {coord: [[2, 4], [2, 3]], mergeCells: true, value: 'second', itemStyle: {color: '#cfc'}},
                {coord: [[5, 6], [0, 1]], mergeCells: true, value: 'third', itemStyle: {color: '#ccf'}},
                {coord: [[5, 6], [1, 3]], mergeCells: true, value: 'fourth', itemStyle: {color: '#ffc'}},
                {coord: [[6, 7], [4, 5]], mergeCells: true, value: 'fifth'},
                {coord: [[4, 6], [4, 4]], mergeCells: true, value: 'sixth', itemStyle: {color: '#cff'}},
                {coord: [[0, 0], [5, 6]], mergeCells: true, value: 'seventh'},
                {coord: [0, 6], value: 'above', itemStyle: {color: '#eee'}},
                {coord: [[0, 2], [5, 5]], mergeCells: true, value: 'eighth', itemStyle: {color: '#fcf'}}
            ]}
        },
        series: [on('scatter', [[1, 1], [2, 2], [4, 3], [6, 3], [5, 0], [7, 5], [4, 4], [2, 6], [0, 6]], {symbolSize: 8})]
    }),
    matrixCorner: still({
        matrix: {
            x: {data: treeX, levelSize: 40}, y: {data: treeY, levelSize: 50},
            corner: {itemStyle: {borderColor: '#999'}, data: [
                {coord: [-2, [-3, -2]], mergeCells: true, value: 'merged'}, {coord: [-1, -1], value: 'one', itemStyle: {color: '#fea'}},
                {coord: [null, -1], coordClamp: true, label: {color: '#f00'}, value: 'row'}
            ]}
        },
        series: [on('scatter', [[-2, -2], [-1, -1], [-1, 'U1'], ['A1', -1], ['A1', -3]], {symbolSize: 8})]
    }),
    matrixLabels: still({matrix: {
        left: 10, right: 10, top: 10, bottom: 10,
        x: {data: names('a long name with words ', 4), label: {overflow: 'truncate', formatter: '{name}/{value}/{coord}'}},
        y: {data: names('another long name ', 5), label: {formatter: params => params.name.slice(8) + params.coord, position: 'insideLeft'}},
        body: {
            label: {overflow: 'breakAll', align: 'left', verticalAlign: 'top', silent: false},
            data: [
                {coord: [0, 0], value: 'lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore'},
                {coord: [1, 0], value: 'lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt', label: {overflow: 'none'}},
                {coord: [2, 0], value: 'lorem ipsum dolor sit amet', label: {position: 'insideBottomRight', lineOverflow: null}},
                {coord: [3, 0], value: 'hidden', label: {show: false}},
                {coord: [0, 1], value: 'rich', label: {formatter: '{big|{value}}', rich: {big: {fontSize: 22, color: '#a0a'}}}},
                {coord: [1, 1], value: 12, label: {formatter: () => null}},
                {coord: [[1, 2], [2, 3]], mergeCells: true, value: 'rotated in merged cells', label: {rotate: 30, fontSize: 18}}
            ]
        }
    }}),
    matrixBorders: still({matrix: {
        x: {data: ['a', 'b', 'c']}, y: {data: ['k', 'l', 'm']}, z: 3, zlevel: 1, borderZ2: 10,
        backgroundStyle: {color: '#ffe', borderColor: '#080', borderWidth: 5, shadowBlur: 8, shadowColor: '#000', borderRadius: 10},
        body: {itemStyle: {borderWidth: 2}, data: [{coord: [1, 1], itemStyle: {borderColor: '#f0f', borderWidth: 4}, z2: 5}, {coord: [2, 2], z2: 200}]}
    }}),
    matrixEvents: still(
        {
            tooltip: {}, matrix: {
                x: {data: ['a', 'b', 'c'], itemStyle: {color: '#eee'}, cursor: 'pointer'}, y: {data: ['k', 'l', 'm'], silent: true},
                triggerEvent: true, tooltip: {show: true},
                body: {itemStyle: {color: '#fafafa'}, data: [{coord: [1, 1], value: 'text', cursor: 'help'}, {coord: [2, 1], value: 'silent', silent: true, label: {silent: true}}]}
            }
        },
        ...move(240, 80), ['mouse', 'click', 240, 80], ['frame', 16], ...move(355, 200), ['mouse', 'click', 355, 200], ['frame', 16],
        ...move(330, 170), ['mouse', 'click', 330, 170], ['frame', 16], ...move(490, 200), ['mouse', 'click', 490, 200], ['frame', 16],
        ...move(120, 200), ['mouse', 'click', 120, 200], ['frame', 16], ...move(590, 390)
    ),
    matrixHeatmap: animated(
        {
            visualMap: {type: 'continuous', min: 0, max: 100, right: 0, top: 'center', calculable: true},
            matrix: {x: {data: names('x', 6), levelSize: 40}, y: {data: names('y', 5), levelSize: 40}, right: 100},
            series: [on('heatmap', cells(names('x', 6), names('y', 5)), {label: {show: true}, emphasis: {itemStyle: {borderColor: '#000', borderWidth: 2}}})]
        },
        {series: [{data: cells(names('x', 4), names('y', 5), 3)}], matrix: {body: {itemStyle: {borderWidth: 0}}}},
        {matrix: {x: {data: names('x', 4)}}}
    ),
    matrixHeatmapStates: still(
        {
            tooltip: {}, visualMap: {type: 'piecewise', min: 0, max: 100, right: 0, top: 'center'},
            matrix: {x: {data: names('x', 4)}, y: {data: names('y', 3)}, right: 120,
                body: {data: [{coord: [[1, 2], [1, 1]], mergeCells: true}]}},
            series: [on('heatmap', [...cells(names('x', 4), names('y', 3)), ['x0', 'none', 3], ['x0', 'y0', '-']], {name: 'heat', itemStyle: {borderRadius: 4}})]
        },
        ...move(180, 130), ...move(300, 200), ...move(10, 10),
        ['setOption', {matrix: {show: true, y: {data: ['y2', 'y1', 'y0']}}}], ['frame', 16]
    ),
    matrixEffectScatter: animated({
        matrix: {x: {data: names('x', 4)}, y: {data: names('y', 3)}},
        series: [on('effectScatter', cells(names('x', 4), names('y', 3)).slice(0, 5), {symbolSize: 14, rippleEffect: {scale: 3}})]
    }),
    matrixLines: animated({
        matrix: {x: {data: names('x', 4)}, y: {data: names('y', 3)}},
        series: [on('lines', [{coords: [['x0', 'y0'], ['x3', 'y2']]}, {coords: [['x3', 'y0'], ['x1', 'y1']]}, {coords: [['x3', 'y0'], ['x9', 'y1']]}],
            {symbol: ['none', 'arrow'], lineStyle: {width: 2, curveness: 0.3}, effect: {show: true, period: 4}})]
    }),
    matrixPie: animated({
        matrix: {x: {data: names('x', 4)}, y: {data: names('y', 3)}, body: {data: [{coord: [[2, 3], [1, 2]], mergeCells: true}]}},
        legend: {coordinateSystem: 'matrix', coord: [[0, 1], 2]},
        series: [[0, 0], ['x1', 'y1'], [3, 2], [9, 9]].map((coord, i) => ({
            type: 'pie', coordinateSystem: 'matrix', [i % 2 ? 'coord' : 'center']: coord, radius: i === 2 ? '60%' : 25, label: {show: i === 2},
            data: [{name: 'a', value: 5 + i}, {name: 'b', value: 3}, {name: 'c', value: 8 - i}]
        }))
    }),
    /** Whatever can be laid out in a cell */
    matrixBoxes: still({
        matrix: {left: 5, right: 5, top: 5, bottom: 5, x: {data: names('x', 4), levelSize: 20}, y: {data: names('y', 3), levelSize: 20}},
        title: {text: 'title', coordinateSystem: 'matrix', coord: ['x0', 'y0'], left: 'center', textStyle: {fontSize: 12}},
        legend: {coordinateSystem: 'matrix', coord: ['x0', 'y0'], bottom: 0, data: ['f1', 'f2'], itemWidth: 10},
        visualMap: {coordinateSystem: 'matrix', coord: ['x3', 'y2'], left: 'center', top: 5, seriesIndex: 0, max: 5, itemHeight: 50},
        grid: [{coordinateSystem: 'matrix', coord: ['x1', 'y0'], left: 25, right: 5, top: 5, bottom: 20}, {left: '88%', top: '88%'}],
        xAxis: {data: ['p', 'q', 'r']}, yAxis: {},
        dataZoom: {type: 'slider', coordinateSystem: 'matrix', coord: ['x2', 'y0'], left: 10, right: 10, top: 'center', height: 20},
        radar: {coordinateSystem: 'matrix', coord: ['x0', 'y1'], radius: '60%', indicator: ['a', 'b', 'c'].map(name => ({name, max: 5}))},
        parallel: {coordinateSystem: 'matrix', coord: [['x1', 'x2'], 'y1'], left: 20, right: 20, top: 20, bottom: 20},
        parallelAxis: [{dim: 0, name: 'p'}, {dim: 1, name: 'q'}],
        series: [
            {type: 'bar', data: [3, 5, 2]},
            {type: 'radar', data: [{value: [3, 4, 5]}]},
            {type: 'parallel', data: [[1, 2], [3, 1]]},
            {type: 'funnel', coordinateSystem: 'matrix', coord: ['x3', 'y0'], left: 10, right: 10, top: 10, bottom: 10, label: {position: 'inside'},
                data: [{name: 'f1', value: 5}, {name: 'f2', value: 3}]},
            {type: 'treemap', coordinateSystem: 'matrix', coord: ['x3', 'y1'], left: 4, right: 4, top: 4, bottom: 20,
                data: [{name: 'a', value: 5, children: [{name: 'aa', value: 5}]}, {name: 'b', value: 3}]},
            {type: 'tree', coordinateSystem: 'matrix', coord: ['x0', 'y2'], left: 30, right: 30, top: 10, bottom: 10,
                data: [{name: 'a', children: [{name: 'b'}, {name: 'c'}]}]},
            {type: 'sankey', coordinateSystem: 'matrix', coord: [['x1', 'x2'], 'y2'], left: 10, right: 40, top: 10, bottom: 10,
                data: [{name: 'a'}, {name: 'b'}, {name: 'c'}], links: [{source: 'a', target: 'b', value: 2}, {source: 'a', target: 'c', value: 3}]}
        ]
    }),
    matrixGrids: animated({
        matrix: {x: {data: names('x', 3), levelSize: 25}, y: {data: names('y', 2), levelSize: 25}},
        grid: cells([0, 1, 2], [0, 1]).map(([x, y], i) => ({id: i, coordinateSystem: 'matrix', coord: [x, y], left: 8, right: 8, top: 8, bottom: 8})),
        xAxis: names('', 6).map((_, i) => ({gridIndex: i, type: 'category', show: false})),
        yAxis: names('', 6).map((_, i) => ({gridIndex: i, show: false})),
        series: names('', 6).map((_, i) => ({type: i % 2 ? 'line' : 'bar', xAxisIndex: i, yAxisIndex: i, symbol: 'none', data: [i + 1, 5, 2 + i, 4]}))
    }),
    matrixUpdates: {steps: [
        ['setOption', {matrix: {x: {data: names('x', 3)}, y: {data: names('y', 3)}}, series: [on('scatter', cells(names('x', 3), names('y', 3)), {symbolSize: 15})]}],
        ['frame', 2000], ['resize', 700, 300], ['frame', 16], ['frame', 1000],
        ['setOption', {matrix: {left: 50, width: 300, x: {data: ['x2', 'x1', 'new', 'x0']}}}], ['frame', 16], ['frame', 1000],
        ['setOption', {matrix: {width: null, right: 20, y: {levels: [{levelSize: 80}]}, body: {data: [{coord: [0, 0], value: 'v'}]}}}], ['frame', 1000],
        ['setOption', {matrix: {x: {data: null, length: 3}}}], ['frame', 1000],
        ['setOption', {series: [on('scatter', [[1, 1]])], matrix: [{x: {data: ['q', 'r']}, y: {data: ['s', 't']}}]}, {replaceMerge: ['matrix', 'series']}],
        ['frame', 1000]
    ]},
    matrixTheme: {theme: 'dark', ...still({matrix: {x: {data: names('x', 3)}, y: {data: names('y', 3)}, corner: {data: [{coord: [-1, -1], value: 'c'}]}}})},
    matrixDataset: still({
        dataset: {source: [['what', 'where', 'score'], ['p', 'k', 30], ['q', 'l', 80], ['p', 'l', 50]]},
        visualMap: {max: 100, dimension: 2}, matrix: {x: {}, y: {data: ['l', 'k']}},
        series: [
            {type: 'heatmap', coordinateSystem: 'matrix', encode: {x: 'what', y: 'where', value: 'score'}, label: {show: true, formatter: '{@score}'}},
            {type: 'scatter', coordinateSystem: 'matrix', symbolSize: 8, encode: {x: 'what', y: 'where', tooltip: 2}}
        ]
    }),
    matrixConvert: still(
        {
            matrix: [
                {x: {data: treeX}, y: {data: treeY}, right: '40%', body: {data: [{coord: [[1, 2], [0, 1]], mergeCells: true}]},
                    corner: {data: [{coord: [[-2, -1], -1], mergeCells: true}]}},
                {x: {data: ['a', 'b'], show: false}, y: {data: ['k', 'l']}, left: '65%', bottom: '50%'},
                {x: {data: []}, y: {data: ['k', 'l'], show: false}, left: '65%', top: '60%'}
            ],
            series: [on('scatter', [], {id: 'first'}), on('scatter', [], {matrixIndex: 1})]
        },
        ...[{matrixIndex: 0}, {seriesId: 'first'}].flatMap(finder => [null, {clamp: 1}, {clamp: 2}, {clamp: 3}, {ignoreMergeCells: true}].flatMap(opt => [
            ...convert('convertToPixel', finder, opt, ['A1', 'U1'], [1, 1], ['A', 'U'], [-1, -2], [null, 'W'], [2, null], [99, -99], [['A1', 'B'], 1]),
            ...convert('convertToLayout', finder, opt, ['A21', 'U1'], [[0, 1], [1, 2]], [['A', 'C'], null], [-2, -1], [[], 'W'], [['A1', 0, 'C2'], 'W'],
                ['none', 'V'], [[null, 2], [1, null]], 'text'),
            ...convert('convertFromPixel', finder, opt, [65, 45], [100, 60], [130, 200], [200, 60], [250, 130], [355, 300], [10, 10], [300, 5], [500, 390])
        ])),
        ...[{matrixIndex: 1}, {seriesIndex: 1}, {matrixIndex: 2}].flatMap(finder => [null, {clamp: 1}, {clamp: 2}, {clamp: 3}].flatMap(opt => [
            ...convert('convertToLayout', finder, opt, ['b', 'l'], [null, null], [-1, -1]),
            ...convert('convertFromPixel', finder, opt, [395, 60], [500, 100], [460, 300], [0, 0], [550, 350])
        ])),
        ['frame', 16]
    ),
    matrixContainPixel: still(
        {matrix: {x: {data: ['a']}, y: {data: ['k']}}, series: [on('scatter', [])]},
        ...convert('containPixel', 'matrix', null, [90, 90], [10, 10]), ...convert('containPixel', 'series', null, [90, 90], [10, 10]), ['frame', 16]
    )
};
