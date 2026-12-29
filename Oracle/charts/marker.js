'use strict';

const {toy, registerMap} = require('../maps');

const still = (...options) => ({
    steps: options.flatMap(option => [['setOption', {animation: false, ...option}], ['frame', 16]])
});

/** Every option in a chart that is empty before */
const apart = (...options) => ({
    steps: options.flatMap(option => [['setOption', {animation: false, ...option}, {notMerge: true}], ['frame', 16]])
});

const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ['frame', 16], ['frame', 300], ['frame', 700], ['frame', 1500]])
});

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const values = [120, 200, 150, 80, 70, 110, 130];
const others = [10, 11.5, 13.25, 11, 12, 12, 9];
const category = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const swapped = {xAxis: {type: 'value'}, yAxis: {type: 'category', data: days}};
const plane = {xAxis: {type: 'value'}, yAxis: {type: 'value'}};
const points = [[10, 8.04], [8, 6.95], [13, 7.58], [9, 8.81], [11, 8.33], [14, 9.96], [6, 7.24], [4, 4.26], [12, 10.84], [7, 4.82], [5, 5.68]];

const statistic = [{type: 'max', name: 'Max'}, {type: 'min', name: 'Min'}, {type: 'average', name: 'Avg'}, {type: 'median', name: 'Median'}];

module.exports = {
    // Mark points
    pointStatistic: still(
        {...category, series: [{type: 'line', data: values, markPoint: {data: statistic}}]},
        {series: [{markPoint: {data: [{type: 'max', name: 'Max', symbol: 'rect', symbolSize: [40, 20], itemStyle: {color: 'red'}}]}}]},
        {series: [{markPoint: {data: []}}]}
    ),
    pointStatisticOfDims: still({...plane, series: [{type: 'scatter', data: points, markPoint: {data: [
        {type: 'max', valueDim: 'x', name: 'max x'}, {type: 'min', valueIndex: 0}, {type: 'max', valueDim: 'y'}, {type: 'average', valueIndex: 1}
    ]}}]}),
    pointStatisticSwapped: still({...swapped, series: [{type: 'bar', data: values, markPoint: {data: statistic}}, {type: 'line', data: others}]}),
    pointCoords: still({...category, series: [{type: 'line', data: values, markPoint: {
        symbol: 'circle', symbolSize: 20, label: {formatter: '{b}: {c}', position: 'top'}, data: [
            {name: 'coord', coord: ['Tue', 150]}, {name: 'index', coord: [3, 100], value: 'here'},
            {name: 'max', coord: ['Wed', 'max']}, {name: 'min', coord: ['Sun', 'min']}, {name: 'average', coord: [0, 'average']},
            {name: 'axes', xAxis: 'Fri', yAxis: 170}, {name: 'one axis', yAxis: 60, x: 100},
            {name: 'outside', coord: ['Mon', 5000]}, {name: 'unknown', coord: ['Nobody', 100]}
        ]
    }}]}),
    pointPixels: still({...category, series: [{type: 'line', data: values, markPoint: {data: [
        {name: 'px', x: 100, y: 50, value: 1}, {name: 'percent', x: '50%', y: '50%', value: 2},
        {name: 'relative', x: '50%', y: '50%', relativeTo: 'coordinate', value: 3}, {name: 'corner', x: 0, y: 0, relativeTo: 'coordinate', value: 4},
        {name: 'x only', x: '90%', coord: ['Tue', 100], value: 5}, {name: 'y only', y: 20, coord: ['Tue', 100], value: 6},
        {name: 'screen', x: 30, y: 30, relativeTo: 'screen', value: 7}
    ]}}]}),
    pointStacked: still({...category, series: [
        {type: 'bar', stack: 'a', data: values, markPoint: {data: statistic}},
        {type: 'bar', stack: 'a', data: others.map(v => v * 5), markPoint: {data: statistic, symbolSize: 30}},
        {type: 'line', stack: 'b', data: values, markPoint: {data: statistic}},
        {type: 'line', stack: 'b', data: others.map(v => v * 5), markPoint: {data: [{coord: ['Wed', 'max']}, ...statistic]}}
    ]}),
    pointCallbacks: still({...category, series: [{type: 'line', name: 'S', data: values, markPoint: {
        symbol: (value, params) => (params.name === 'Max' ? 'pin' : 'triangle'),
        symbolSize: value => (value == null ? 10 : value / 4),
        symbolRotate: (value, params) => params.dataIndex * 30,
        symbolOffset: (value, params) => [params.dataIndex * 4, '10%'],
        label: {formatter: params => params.name + '\n' + params.value},
        data: statistic
    }}]}),
    pointStyles: still({...category, series: [{type: 'line', data: values, itemStyle: {color: 'purple'}, markPoint: {
        symbol: 'diamond', symbolSize: 40, symbolRotate: 10, symbolOffset: [0, -20], symbolKeepAspect: true, silent: true,
        itemStyle: {borderColor: 'black', borderWidth: 2, opacity: 0.6, shadowBlur: 4, shadowColor: 'gray'},
        label: {color: 'yellow', fontSize: 9, show: true, position: 'inside', distance: 3},
        data: [
            {type: 'max', itemStyle: {color: {type: 'linear', x: 0, y: 0, x2: 0, y2: 1, colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}}},
            {type: 'min', label: {show: false}, symbolOffset: ['50%', 0]}, {type: 'average', symbol: 'none'},
            {type: 'median', symbol: 'path://M0,0L10,0L5,10Z', symbolSize: [30, 10], z2: 7},
            {coord: ['Tue', 100], symbol: 'emptyCircle', itemStyle: {decal: {symbol: 'rect'}}}
        ]
    }}]}),
    pointThemes: {theme: 'dark', ...still({...category, series: [{type: 'line', data: values, markPoint: {data: statistic}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Thu', name: 'dark'}]]}}]})},
    pointWithoutCoordSys: still({series: [{type: 'pie', data: [{name: 'a', value: 1}, {name: 'b', value: 2}], markPoint: {data: [
        {name: 'p', x: 100, y: 100, value: 3}, {name: 'q', x: '80%', y: '20%', symbol: 'rect'}
    ]}, markLine: {data: [[{x: 50, y: 50}, {x: 200, y: '80%', name: 'line'}]]}}]}),
    pointTimeAxis: still({xAxis: {type: 'time'}, yAxis: {}, series: [{type: 'line', data: [
        ['2024-01-01', 5], ['2024-01-05', 9], ['2024-01-09', 2], ['2024-01-20', 7]
    ], markPoint: {data: [{type: 'max'}, {coord: ['2024-01-05', 4], name: 'at'}, {xAxis: '2024-01-15', yAxis: 3}]},
    markLine: {data: [{xAxis: '2024-01-10'}, {type: 'average'}]}, markArea: {data: [[{xAxis: '2024-01-03'}, {xAxis: '2024-01-07'}]]}}]}),
    pointLogAxis: still({xAxis: {type: 'category', data: days}, yAxis: {type: 'log'}, series: [{type: 'line', data: [1, 10, 100, 1000, 500, 50, 5],
        markPoint: {data: statistic}, markLine: {data: [...statistic, {yAxis: 300}]}, markArea: {data: [[{yAxis: 10}, {yAxis: 100}]]}}]}),
    pointDataset: still({dataset: {source: [['product', 'a', 'b'], ['x', 4, 6], ['y', 9, 3], ['z', 5, 5]]}, xAxis: {type: 'category'}, yAxis: {}, series: [
        {type: 'bar', markPoint: {data: [{type: 'max', name: 'Max'}, {type: 'min', valueDim: 'a'}]}, markLine: {data: [{type: 'average', valueDim: 'a'}]}},
        {type: 'bar', markPoint: {data: [{type: 'max', name: 'Max'}]}}
    ]}),
    pointEmptyValues: still({...category, series: [
        {type: 'line', data: [null, '-', NaN, 5, 3, undefined, 8], markPoint: {data: statistic}, markLine: {data: statistic}},
        {type: 'line', data: [], markPoint: {data: statistic}, markLine: {data: statistic}},
        {type: 'line', data: ['-', '-'], markPoint: {data: statistic}, markLine: {data: [{type: 'max'}]}}
    ]}),
    pointInCandlestick: still({xAxis: {type: 'category', data: days.slice(0, 4)}, yAxis: {scale: true}, series: [{type: 'candlestick',
        data: [[20, 34, 10, 38], [40, 35, 30, 50], [31, 38, 33, 44], [38, 15, 5, 42]],
        markPoint: {label: {formatter: param => (param == null ? '' : String(Math.round(param.value)))}, data: [
            {name: 'Mark', coord: ['Tue', 45], value: 45, itemStyle: {color: 'rgb(41,60,85)'}},
            {name: 'highest value', type: 'max', valueDim: 'highest'}, {name: 'lowest value', type: 'min', valueDim: 'lowest'},
            {name: 'average value on close', type: 'average', valueDim: 'close'}
        ]},
        markLine: {symbol: ['none', 'none'], data: [
            [{name: 'from lowest to highest', type: 'min', valueDim: 'lowest', symbol: 'circle', symbolSize: 10, label: {show: false}},
                {type: 'max', valueDim: 'highest', symbol: 'circle', symbolSize: 10, label: {show: false}}],
            {name: 'min line on close', type: 'min', valueDim: 'close'}, {name: 'max line on close', type: 'max', valueDim: 'close'}
        ]}
    }]}),
    pointInCalendar: still({calendar: {range: '2024-02', cellSize: 30}, visualMap: {show: false, min: 0, max: 10}, series: [{
        type: 'heatmap', coordinateSystem: 'calendar', data: [['2024-02-03', 4], ['2024-02-10', 8]],
        markPoint: {data: [{coord: ['2024-02-14'], name: 'day', value: 'x'}]}
    }]}),
    pointInPolar: still({polar: {}, angleAxis: {type: 'category', data: days}, radiusAxis: {}, series: [
        {type: 'line', coordinateSystem: 'polar', data: values, markPoint: {data: [
            {type: 'max'}, {coord: [100, 'Wed'], name: 'at'}, {coord: [5000, 'Wed']}, {x: '50%', y: '50%', relativeTo: 'coordinate', coord: [50, 'Mon'], value: 1}
        ]}, markLine: {data: [[{coord: [0, 'Mon']}, {coord: [150, 'Thu']}]]}}
    ]}),
    pointInMatrix: still({matrix: {x: {data: ['a', 'b', 'c']}, y: {data: ['u', 'v']}}, series: [{type: 'scatter', coordinateSystem: 'matrix', data: [['a', 'u', 1], ['b', 'v', 3]],
        markPoint: {data: [{coord: ['c', 'u'], name: 'cell', value: 9}, {coord: ['a', 'v'], x: 20}, {x: 50, y: 50}]},
        markLine: {data: [[{coord: ['a', 'u']}, {coord: ['c', 'v'], name: 'line'}]]}}]}),
    pointInOthers: apart(...[
        {radar: {indicator: [{name: 'a', max: 5}, {name: 'b', max: 5}, {name: 'c', max: 5}]}, series: [{type: 'radar', data: [[1, 2, 3]]}]},
        {parallelAxis: [{dim: 0}, {dim: 1}], series: [{type: 'parallel', data: [[1, 2], [3, 4]]}]},
        {series: [{type: 'funnel', data: [{value: 3, name: 'a'}, {value: 2, name: 'b'}]}]},
        {series: [{type: 'gauge', data: [{value: 30, name: 'a'}]}]},
        {series: [{type: 'tree', data: [{name: 'a', children: [{name: 'b'}, {name: 'c'}]}]}]},
        {series: [{type: 'treemap', data: [{name: 'a', value: 3}, {name: 'b', value: 4}]}]},
        {series: [{type: 'sunburst', data: [{name: 'a', value: 3}, {name: 'b', value: 4}]}]},
        {series: [{type: 'sankey', data: [{name: 'a'}, {name: 'b'}], links: [{source: 'a', target: 'b', value: 1}]}]}
    ].map(option => ({...option, series: [{...option.series[0], markPoint: {data: [{x: 100, y: '20%', name: 'px', value: 5}, {name: 'q', x: '70%', y: 50, symbol: 'rect', symbolSize: 10}]},
        markLine: {data: [[{x: 50, y: 50}, {x: 200, y: '80%', name: 'line'}]]}}]}))),
    pointInBars: still({...category, series: [
        {type: 'bar', data: values, markPoint: {data: [{coord: ['Mon', 50]}, {coord: ['Sun', 5000]}, {type: 'max'}]},
            markLine: {data: [{type: 'average'}, {xAxis: 'Wed'}, [{coord: ['Mon', 20]}, {coord: ['Fri', 180]}]]},
            markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}], [{xAxis: 'Sat', yAxis: 50}, {xAxis: 'Fri', yAxis: 'max'}], [{yAxis: 20}, {yAxis: 40}]]}},
        {type: 'pictorialBar', symbol: 'rect', data: others.map(v => v * 10), markPoint: {data: statistic}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Thu'}, {xAxis: 'Thu'}]]}}
    ]}),

    // Mark lines
    lineStatistic: still(
        {...category, series: [{type: 'line', data: values, markLine: {data: statistic}}]},
        {series: [{markLine: {data: [{type: 'average', name: 'A', lineStyle: {color: 'green', type: 'solid', width: 3}, label: {position: 'middle', formatter: '{b}={c}'}}]}}]},
        {series: [{markLine: {data: []}}]}
    ),
    lineOneAxis: still({...plane, series: [{type: 'scatter', data: points, markLine: {data: [
        {xAxis: 10, name: 'x'}, {yAxis: 6, name: 'y'}, {xAxis: 5, yAxis: 3, name: 'both'}, {yAxis: 400, name: 'outside'}, {xAxis: 0},
        {type: 'max', valueIndex: 0}, {type: 'min', valueDim: 'x'}, {yAxis: 'max'}, {xAxis: 'average'}, {yAxis: '8'}
    ]}}]}),
    lineTwoEnds: still({...plane, series: [{type: 'scatter', data: points, markLine: {data: [
        [{coord: [4, 4]}, {coord: [12, 10]}],
        [{type: 'min', name: 'from min'}, {type: 'max', name: 'to max'}],
        [{xAxis: 5, yAxis: 2}, {xAxis: 9, yAxis: 11}, {name: 'extra', lineStyle: {color: 'orange'}}],
        [{x: 100, y: 100}, {x: '80%', y: '20%', value: 7}],
        [{x: 100, coord: [6, 5]}, {y: 30, coord: [7, 7]}],
        [{coord: [6, 'max']}, {coord: ['average', 3]}],
        [{coord: [1, 1]}, {coord: [99, 99]}],
        [{coord: [3, 5]}, {coord: [3, 50]}], [{yAxis: 7}, {yAxis: 7}]
    ]}}]}),
    linePrecision: still({...category, series: [
        {type: 'line', data: others, markLine: {precision: 1, data: statistic}},
        {type: 'line', data: others.map(v => v + 5), markLine: {precision: 0, data: statistic}},
        {type: 'line', data: others.map(v => v + 10), markLine: {precision: -1, data: [{type: 'average'}]}},
        {type: 'line', data: others.map(v => v / 3), markLine: {precision: 30, data: [{type: 'average'}, {yAxis: 1.23456}]}}
    ]}),
    lineSymbols: still({...category, series: [{type: 'line', data: values, markLine: {
        symbol: ['rect', 'arrow'], symbolSize: [10, 20], symbolRotate: [45, null], symbolOffset: [[0, 5], [5, 0]],
        itemStyle: {color: 'red'}, label: {position: 'insideEndTop'},
        data: [
            {type: 'max'}, {type: 'min', symbol: 'circle', symbolSize: 5}, {type: 'average', symbol: ['pin', 'none']},
            [{coord: ['Mon', 10], symbol: 'triangle', symbolRotate: 90, symbolOffset: [0, 10], itemStyle: {color: 'blue'}},
                {coord: ['Sat', 180], symbol: 'diamond', symbolSize: 30, symbolKeepAspect: true}],
            [{coord: ['Mon', 180]}, {coord: ['Sat', 10]}]
        ]
    }}]}),
    lineOneSymbol: still({...category, series: [{type: 'line', data: values, markLine: {symbol: 'none', symbolSize: 12, silent: true, data: [{type: 'max'}, [{type: 'min', symbol: 'circle'}, {type: 'max'}]]}}]}),
    lineStyles: still({...category, series: [{type: 'line', data: values, lineStyle: {color: 'green'}, itemStyle: {color: 'purple'}, markLine: {
        lineStyle: {type: [5, 10], dashOffset: 5, width: 2, opacity: 0.7, curveness: 0.3, cap: 'round'}, animation: false, z: 6, zlevel: 0,
        label: {formatter: params => params.name + ' ' + params.value, color: 'inherit', backgroundColor: '#eee', padding: 3},
        data: [
            [{coord: ['Mon', 50], name: 'curve'}, {coord: ['Sun', 150]}], [{coord: ['Mon', 150], lineStyle: {curveness: -0.5, color: 'red'}, label: {position: 'middle'}}, {coord: ['Sun', 50]}],
            {type: 'average', z2: 3, label: {position: 'start', distance: 10}}, {type: 'median', label: {position: 'insideMiddleBottom', rotate: 20}}
        ]
    }}]}),
    lineLabels: still({grid: {right: 100}, ...category, series: [{type: 'line', data: values, markLine: {data: [
        ...['start', 'middle', 'end', 'insideStart', 'insideStartTop', 'insideStartBottom', 'insideMiddle', 'insideMiddleTop', 'insideMiddleBottom', 'insideEnd', 'insideEndTop', 'insideEndBottom']
            .map((position, i) => ({yAxis: 10 + i * 15, name: position, label: {position, formatter: '{b}'}})),
        ...['start', 'middle', 'end', 'insideEndTop'].map((position, i) => ({xAxis: i + 1, name: position, label: {position, formatter: '{b}'}}))
    ]}}]}),
    lineStacked: still({...category, series: [
        {type: 'bar', stack: 'a', data: values, markLine: {data: statistic}},
        {type: 'bar', stack: 'a', data: others.map(v => v * 5), markLine: {data: [...statistic, [{type: 'min'}, {type: 'max'}]]}}
    ]}),
    lineInverse: still({xAxis: {type: 'value', inverse: true}, yAxis: {type: 'value', inverse: true}, series: [{type: 'scatter', data: points,
        markLine: {data: [{xAxis: 10}, {yAxis: 5}]}, markArea: {data: [[{xAxis: 5}, {xAxis: 8}], [{yAxis: 9}, {yAxis: 4}]]}}]}),

    // Mark areas
    areaBasic: still(
        {...category, series: [{type: 'line', data: values, markArea: {data: [
            [{name: 'morning', xAxis: 'Tue'}, {xAxis: 'Wed'}], [{name: 'evening', xAxis: 'Fri', itemStyle: {color: 'rgba(255,0,0,0.3)'}}, {xAxis: 'Sat'}]
        ]}}]},
        {series: [{markArea: {data: [[{name: 'one', yAxis: 50}, {yAxis: 100}]]}}]},
        {series: [{markArea: {data: []}}]}
    ),
    areaForms: still({...plane, series: [{type: 'scatter', data: points, markArea: {
        label: {position: ['50%', 5], color: 'black'}, itemStyle: {borderWidth: 1, borderType: 'dashed'}, data: [
            [{name: 'all', type: 'min'}, {type: 'max'}], [{name: 'x min max', xAxis: 'min'}, {xAxis: 'max'}],
            [{name: 'coords', coord: [2, 2]}, {coord: [6, 6]}], [{name: 'reversed', coord: [12, 11]}, {coord: [10, 9]}],
            [{name: 'px', x: 100, y: 50}, {x: '40%', y: '40%'}], [{name: 'mixed', x: 100, yAxis: 3}, {x: '30%', yAxis: 1}],
            [{name: 'partly', coord: [12, 2]}, {coord: [50, 3]}], [{name: 'outside', coord: [20, 20]}, {coord: [30, 30]}],
            [{name: 'average', coord: ['average', 'average']}, {coord: ['max', 'max']}], [{name: 'half', xAxis: 13}, {}]
        ]
    }}]}),
    areaStyles: still({...category, series: [{type: 'line', color: 'green', data: values, markArea: {silent: true, z: 5, label: {position: 'inside', fontSize: 20}, data: [
        [{name: 'gradient', xAxis: 'Mon', z2: 4, itemStyle: {color: {type: 'linear', x: 0, y: 0, x2: 1, y2: 0, colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}, opacity: 0.4}}, {xAxis: 'Tue'}],
        [{name: 'border', xAxis: 'Thu', itemStyle: {borderColor: 'red', borderWidth: 4, shadowBlur: 5, shadowColor: 'black'}, label: {show: false}}, {xAxis: 'Fri', itemStyle: {opacity: 0.2}}]
    ]}}]}),
    areaWithTicks: still({xAxis: {type: 'category', data: days, axisTick: {alignWithLabel: true}}, yAxis: {}, series: [
        {type: 'bar', data: values, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Thu'}], [{xAxis: 0}, {xAxis: 0}]]}}
    ]}, {xAxis: {axisTick: {alignWithLabel: false, interval: 2}}}, {xAxis: {data: ['Mon']}, series: [{data: [5], markArea: {data: [[{xAxis: 'Mon'}, {xAxis: 'Mon'}]]}}]}),

    // Updates
    updatePoints: animated(
        {...category, series: [{type: 'line', data: values, markPoint: {data: statistic}}]},
        {series: [{data: others, markPoint: {data: [{type: 'min', name: 'Min'}, {type: 'max', name: 'Max'}, {coord: ['Tue', 11], name: 'New'}]}}]},
        {series: [{data: values}]}
    ),
    updateLines: animated(
        {...category, series: [{type: 'line', data: values, markLine: {data: [...statistic, [{coord: ['Mon', 20], name: 'two'}, {coord: ['Sat', 130]}]]}}]},
        {series: [{data: values.map(v => v / 2 + 40), markLine: {data: [{type: 'average', name: 'Avg'}, {type: 'max', name: 'Max'}, {xAxis: 'Tue', name: 'New'}]}}]}
    ),
    updateAreas: animated(
        {...category, series: [{type: 'line', data: values, markArea: {data: [[{xAxis: 'Tue', name: 'a'}, {xAxis: 'Wed'}], [{yAxis: 20, name: 'b'}, {yAxis: 60}]]}}]},
        {series: [{markArea: {data: [[{xAxis: 'Wed', name: 'a'}, {xAxis: 'Fri'}], [{yAxis: 120, name: 'c'}, {yAxis: 160}]]}}]},
        {xAxis: {min: 5}},
        {xAxis: {min: 0}}
    ),
    updateMarkerOptions: still(
        {...category, series: [{type: 'line', name: 'A', data: values, markPoint: {data: [{type: 'max'}]}}, {type: 'bar', name: 'B', data: others}]},
        {series: [{name: 'B', markPoint: {data: [{type: 'max'}]}, markLine: {data: [{type: 'average'}]}}]},
        {series: [{name: 'A', markPoint: {symbol: 'rect', label: {color: 'red'}}}]},
        {series: [{name: 'A', markPoint: {symbolSize: 10, data: [{type: 'min'}, {type: 'max'}]}, markLine: {data: [{yAxis: 60}]}}]}
    ),
    notMerge: {
        steps: [
            ['setOption', {animation: false, ...category, series: [{type: 'line', data: values, markPoint: {data: statistic}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}]]}}]}], ['frame', 16],
            ['setOption', {animation: false, ...category, series: [{type: 'line', data: others}]}, {notMerge: true}], ['frame', 16],
            ['setOption', {animation: false, ...category, series: [{type: 'line', data: others, markPoint: {data: statistic}}]}, {notMerge: true}], ['frame', 16],
            ['setOption', {animation: false, series: [{type: 'line', data: values}, {type: 'line', data: others, markLine: {data: statistic}}]}, {replaceMerge: ['series']}], ['frame', 16]
        ]
    },
    globalMarkers: still({...category, markPoint: {symbolSize: 20, label: {color: 'red'}}, markLine: {lineStyle: {width: 4}, symbol: 'none'}, markArea: {itemStyle: {color: 'yellow'}},
        series: [{type: 'line', data: values, markPoint: {data: statistic}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}]]}}]}),

    // Interaction
    markerStates: {
        steps: [
            ['setOption', {...category, tooltip: {}, legend: {}, series: [
                {type: 'line', name: 'A', data: values, emphasis: {focus: 'series'}, markPoint: {data: statistic}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}]], emphasis: {itemStyle: {color: 'red'}, label: {fontSize: 20}}}},
                {type: 'bar', name: 'B', data: others.map(v => v * 10), emphasis: {focus: 'series'}, markPoint: {data: [{type: 'min'}], emphasis: {itemStyle: {color: 'black'}}}, markLine: {data: [{type: 'median'}], emphasis: {lineStyle: {width: 8}}}}
            ]}], ['frame', 16], ['frame', 2000],
            ['dispatchAction', {type: 'highlight', seriesIndex: 1}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesIndex: 1}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'highlight', seriesName: 'A', dataIndex: 2}], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesName: 'A'}], ['frame', 400]
        ]
    },
    markerMouse: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value', max: 10}, yAxis: {type: 'value', max: 10}, grid: {left: 50, right: 50, top: 50, bottom: 50}, tooltip: {transitionDuration: 0}, series: [
                {type: 'scatter', name: 'S', data: [[1, 1], [9, 9]],
                    markPoint: {symbol: 'circle', symbolSize: 40, data: [{name: 'point', coord: [5, 5], value: 12}, {type: 'max', name: 'max'}]},
                    markLine: {data: [{name: 'line', yAxis: 8}, {type: 'average', name: 'avg'}], emphasis: {lineStyle: {width: 6}}},
                    markArea: {data: [[{name: 'area', coord: [1, 2]}, {coord: [3, 4]}]], emphasis: {itemStyle: {color: 'red'}}}}
            ]}], ['frame', 16],
            ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 400], ['mouse', 'mousedown', 300, 200], ['mouse', 'mouseup', 300, 200], ['mouse', 'click', 300, 200], ['frame', 16],
            ['mouse', 'mousemove', 200, 110], ['frame', 16], ['frame', 400], ['mouse', 'mousedown', 200, 110], ['mouse', 'mouseup', 200, 110], ['mouse', 'click', 200, 110], ['frame', 16],
            ['mouse', 'mousemove', 150, 260], ['frame', 16], ['frame', 400], ['mouse', 'mousedown', 150, 260], ['mouse', 'mouseup', 150, 260], ['mouse', 'click', 150, 260], ['frame', 16],
            ['mouse', 'mousemove', 5, 5], ['frame', 16], ['frame', 400]
        ]
    },
    markerTooltip: {
        steps: [
            ['setOption', {animation: false, xAxis: {type: 'value', max: 10}, yAxis: {type: 'value', max: 10}, grid: {left: 50, right: 50, top: 50, bottom: 50},
                tooltip: {transitionDuration: 0, formatter: params => params.componentType + params.seriesType + params.name + params.value}, series: [
                {type: 'scatter', name: 'S', data: [[1, 1], [9, 9]],
                    markPoint: {symbol: 'circle', symbolSize: 40, data: [{name: 'point', coord: [5, 5], value: 12}], tooltip: {formatter: '{a}|{b}|{c}'}},
                    markArea: {data: [[{name: 'area', coord: [1, 2], tooltip: {formatter: 'its own'}}, {coord: [3, 4]}], [{name: 'other', coord: [6, 2]}, {coord: [8, 4]}]]}}
            ]}], ['frame', 16],
            ['mouse', 'mousemove', 300, 200], ['timers', 200], ['frame', 16],
            ['mouse', 'mousemove', 150, 260], ['timers', 200], ['frame', 16],
            ['mouse', 'mousemove', 400, 260], ['timers', 200], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['dispatchAction', {type: 'hideTip'}], ['frame', 16]
        ]
    },
    markerLegend: {
        steps: [
            ['setOption', {animation: false, ...category, legend: {}, series: [
                {type: 'line', name: 'A', data: values, markPoint: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}]]}},
                {type: 'line', name: 'B', data: others, markLine: {data: statistic}}
            ]}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'A'}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'B'}], ['frame', 16],
            ['dispatchAction', {type: 'legendAllSelect'}], ['frame', 16]
        ]
    },
    markerZoom: {
        steps: [
            ['setOption', {animation: false, ...category, dataZoom: [{type: 'inside'}], series: [{type: 'line', data: values,
                markPoint: {data: [{type: 'max'}, {coord: ['Mon', 50]}, {coord: ['Fri', 60]}]},
                markLine: {data: [{type: 'average'}, {xAxis: 'Tue'}, {xAxis: 'Fri'}, [{coord: ['Mon', 10]}, {coord: ['Fri', 100]}]]},
                markArea: {data: [[{xAxis: 'Mon', name: 'a'}, {xAxis: 'Tue'}], [{xAxis: 'Tue', name: 'b'}, {xAxis: 'Fri'}]]}}]}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', startValue: 3, endValue: 6}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', start: 0, end: 50}], ['frame', 16],
            ['dispatchAction', {type: 'dataZoom', start: 0, end: 100}], ['frame', 16]
        ]
    },
    markerRoam: {
        steps: [
            ['setOption', {animation: false, series: [{type: 'graph', roam: true, layout: 'none', data: [{name: 'a', x: 10, y: 10}, {name: 'b', x: 50, y: 80}], links: [{source: 'a', target: 'b'}],
                markPoint: {data: [{x: 100, y: 100, value: 1}, {coord: [30, 40], name: 'c'}]}, markLine: {data: [[{coord: [10, 10]}, {coord: [50, 10]}]]}}]}], ['frame', 16],
            ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, dx: 30, dy: 10}], ['frame', 16],
            ['dispatchAction', {type: 'graphRoam', seriesIndex: 0, zoom: 2, originX: 300, originY: 200}], ['frame', 16]
        ]
    },
    markerResize: {
        steps: [
            ['setOption', {...category, series: [{type: 'line', data: values, markPoint: {data: [...statistic, {x: '50%', y: '20%', name: 'px'}]}, markLine: {data: statistic}, markArea: {data: [[{xAxis: 'Tue'}, {xAxis: 'Wed'}], [{x: '10%', y: '10%'}, {x: '20%', y: '30%'}]]}}]}],
            ['frame', 16], ['frame', 2000], ['resize', 400, 300], ['frame', 16], ['resize', 700, 500], ['frame', 16], ['frame', 1000]
        ]
    },
    markerToggleType: {
        steps: [
            ['setOption', {animation: false, ...category, toolbox: {feature: {magicType: {type: ['line', 'bar', 'stack']}, restore: {}}}, series: [
                {type: 'line', id: 'a', data: values, markPoint: {data: [{type: 'max'}, {type: 'min'}]}, markLine: {data: [{type: 'average'}]}},
                {type: 'bar', data: others.map(v => v * 5), markPoint: {data: [{type: 'max'}, {type: 'min'}]}, markLine: {data: [{type: 'average'}]}}
            ]}], ['frame', 16],
            ['setOption', {series: [{id: 'a', type: 'bar'}]}], ['frame', 16], ['dispatchAction', {type: 'restore'}], ['frame', 16]
        ]
    },

    // ------------------------------------------------------------ On coordinate systems that have a view
    // (A mark area on a geo makes ECharts throw: it always asks for the axis x.)
    markersOnGeo: {steps: [
        registerMap('toy', toy),
        ['setOption', {animation: false, tooltip: {}, geo: {map: 'toy', roam: true}, series: [
            {type: 'scatter', coordinateSystem: 'geo', name: 'places', data: [[105, 25, 3], [115, 27, 9], [104, 33, 5]], encode: {value: 2}, itemStyle: {opacity: 0.5},
                markPoint: {data: [{coord: [112, 30], value: 7}, {x: 60, y: '50%', value: 1}, {name: 'nowhere', coord: [null, 3]}]},
                markLine: {symbolSize: 14, data: [[{coord: [102, 22]}, {coord: [116, 27]}], [{coord: [104, 33]}, {x: 500, y: 50}]]}},
            {type: 'lines', coordinateSystem: 'geo', data: [[[100, 20], [118, 36]]], markPoint: {data: [{coord: [118, 36]}]}, markLine: {data: [[{coord: [100, 36]}, {coord: [118, 20]}]]}}
        ]}], ['frame', 16],
        ['mouse', 'mousemove', 300, 200], ['frame', 300],
        ['dispatchAction', {type: 'geoRoam', geoIndex: 0, dx: 30, dy: 10}], ['frame', 16],
        ['dispatchAction', {type: 'geoRoam', geoIndex: 0, zoom: 2, originX: 300, originY: 200}], ['frame', 16],
        ['resize', 400, 300], ['frame', 16]
    ]},
    markersOnMap: {steps: [
        registerMap('toy', toy),
        ['setOption', {series: [{type: 'map', map: 'toy', roam: true, name: 'people', data: [{name: 'A', value: 10}, {name: 'B', value: 30}],
            markPoint: {data: [{coord: [105, 25], value: 4}, {name: 'A', x: 100, y: 100}]},
            markLine: {data: [[{coord: [102, 22]}, {coord: [116, 27]}], [{x: 10, y: 10}, {coord: [104, 33]}]]}}]}], ['frame', 16], ['frame', 1500],
        ['dispatchAction', {type: 'geoRoam', seriesIndex: 0, zoom: 1.5, originX: 300, originY: 200}], ['frame', 16], ['frame', 500],
        ['setOption', {series: [{data: [{name: 'A', value: 50}, {name: 'C', value: 1}]}]}], ['frame', 16], ['frame', 1500]
    ]},
    markersOnSingleAxis: {steps: [
        ['setOption', {animation: false, singleAxis: {min: 0, max: 10, bottom: 100, top: 100}, series: [{type: 'scatter', coordinateSystem: 'singleAxis', data: [[1, 4], [5, 9], [8, 2]],
            markPoint: {data: [{coord: [5]}, {x: 50, y: 50}]}, markLine: {data: [[{coord: [2]}, {coord: [7]}], [{coord: [3]}, {x: 80, y: 60}]]}}]}], ['frame', 16], ['resize', 400, 300], ['frame', 16]
    ]},
    markersWithBreaks: {steps: [
        ['setOption', {animation: false, xAxis: {type: 'category', data: ['a', 'b', 'c', 'd']}, yAxis: {breaks: [{start: 100, end: 900, gap: '2%'}]}, series: [{type: 'bar', data: [50, 1000, 80, 950],
            markPoint: {data: [{type: 'max'}, {type: 'min'}, {coord: ['c', 500]}]}, markLine: {data: [{type: 'average'}, {yAxis: 60}, {yAxis: 500}]}, markArea: {data: [[{yAxis: 40}, {yAxis: 920}]]}}]}], ['frame', 16],
        ['dispatchAction', {type: 'expandAxisBreak', yAxisIndex: 0, breaks: [{start: 100, end: 900}]}], ['frame', 16], ['frame', 500]
    ]}
};
