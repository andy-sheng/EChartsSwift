'use strict';
// `getOption` has the defaults of every component and what the user has changed. So it also shows what a component writes into
// its option.

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const still = (option, opts) => ['setOption', {animation: false, ...option}, opts];
const get = ['convert', 'getOption'];
const frame = ['frame', 16];
const dispatch = (type, more) => ['dispatchAction', {type, ...more}];
const steps = (...list) => ({steps: [...list, get, frame]});
const bars = [{type: 'bar', name: 'a', data: [1, 4, 2, 5, 3]}, {type: 'bar', name: 'b', data: [3, 1, 4, 1, 5]}];

module.exports = {
    // The colors of the chart are merged one by one.
    getOptionMergedColors: {
        steps: [
            ['setOption', {animation: false, color: ['#f00', '#0f0', {type: 'linear', x: 0, x2: 1, colorStops: [{offset: 0, color: '#00f'}, {offset: 1, color: '#0ff'}]}],
                xAxis: {}, yAxis: {}, series: [{type: 'line', data: [1, 2]}, {type: 'line', data: [2, 3]}, {type: 'line', data: [3, 4]}]}],
            ['frame', 16], ['setOption', {color: ['#880']}], get, ['frame', 16],
            ['setOption', {color: [null, '#088', {x: 1, x2: 0}, '#808']}], get, ['frame', 16], ['setOption', {color: '#123'}], get, ['frame', 16]
        ]
    },
    getOptionBefore: {steps: [get, still({}), get, frame]},
    getOptionAxes: steps(still({
        ...axes, title: {text: 'T', subtext: 't'}, legend: {}, tooltip: {renderMode: 'richText'}, toolbox: {feature: {saveAsImage: {}, dataZoom: {}}},
        dataZoom: [{}, {type: 'inside', yAxisIndex: 0}], visualMap: {max: 5, dimension: 1}, series: bars
    }), frame),
    /** Lists have a place for each component that is missing before another one, and none for the missing ones at the end. */
    getOptionRemoved: steps(
        still({...axes, title: [{text: '0', id: 'x'}, {text: '1', id: 'y'}, {text: '2', id: 'z'}], series: [...bars, {type: 'line', id: 'l', data: [1, 2]}]}), get,
        still({series: [{type: 'line', id: 'l', data: [3, 4]}], title: [{id: 'y', text: 'new'}]}, {replaceMerge: ['series', 'title']}), get, frame,
        still({series: []}, {replaceMerge: 'series'})
    ),
    getOptionNotMerge: steps(still({...axes, series: bars}), still({series: [{type: 'pie', data: [1, 2]}]}, true)),
    getOptionOfUser: steps(
        still({...axes, legend: {}, dataZoom: {}, series: bars}), frame,
        dispatch('legendUnSelect', {name: 'a'}), dispatch('dataZoom', {start: 20, end: 60}), dispatch('brush', {areas: []})
    ),
    getOptionOfSelection: steps(
        still({legend: {}, series: [{type: 'pie', selectedMode: 'multiple', data: [{name: 'x', value: 1}, {name: 'y', value: 2, selected: true}]}]}), frame,
        dispatch('select', {dataIndex: 0}), get, dispatch('unselect', {dataIndex: 1})
    ),
    getOptionTheme: {theme: 'dark', ...steps(still({...axes, series: bars}), get, ['setTheme', {color: ['red'], bar: {barWidth: 7}}], get, still({color: ['blue']}))},
    getOptionTimeline: steps(
        ['setOption', {
            baseOption: {animation: false, timeline: {axisType: 'category', data: ['a', 'b'], currentIndex: 1}, ...axes, series: [{type: 'bar'}]},
            options: [{series: [{data: [1, 2, 3, 4, 5]}]}, {title: {text: 'second'}, series: [{data: [5, 4, 3, 2, 1]}]}]
        }], frame, get, dispatch('timelineChange', {currentIndex: 0})
    ),
    getOptionMedia: steps(
        ['setOption', {baseOption: {animation: false, ...axes, series: bars}, media: [{query: {maxWidth: 400}, option: {title: {text: 'small'}}}]}], get,
        ['resize', 300, 300]
    ),
    /** With a feature for the zoom of the toolbox, there are components that the user has not asked for. */
    getOptionInternal: steps(
        still({...axes, toolbox: {left: 15, top: 15, feature: {dataZoom: {}, magicType: {type: ['line', 'stack']}}}, series: bars}), frame, get,
        ...['mousemove', 'mousedown', 'mouseup', 'click'].map(name => ['mouse', name, 39 + 2 * 28.6, 40])
    ),
    getOptionGraphic: steps(
        still({graphic: [{type: 'circle', id: 'c', shape: {r: 10}, left: 10, top: 10}, {type: 'group', id: 'g', children: [{type: 'text', style: {text: 'x'}}]}]}),
        get, still({graphic: [{id: 'c', shape: {r: 20}}, {id: 'g', $action: 'remove'}]})
    ),
    /** Styles in the format of ECharts 4. The style of a new element is there as the view has converted it, but not a merged one. */
    getOptionGraphicCompat: steps(
        still({graphic: [
            {type: 'text', id: 't', left: 'center', top: 'middle', style: {text: 'x', textAlign: 'center', textVerticalAlign: 'middle', fill: 'red'}},
            {type: 'text', id: 'u', left: 10, style: {text: 'y', textAlign: 'right', textVerticalAlign: 'bottom', textLineHeight: 20}},
            {type: 'rect', id: 'r', shape: {width: 50, height: 50}, style: {text: 'in', textFill: 'blue', textPosition: 'inside', fill: '#eee'}}
        ]}), frame, get,
        still({graphic: [{id: 't', style: {textAlign: 'left', text: 'new'}}, {id: 'u', type: 'text', $action: 'replace', style: {text: 'z', textAlign: 'left'}}]})
    ),
    getOptionDataset: steps(
        still({
            dataset: [{source: [['n', 'v'], ['a', 1], ['b', 2]]}, {transform: {type: 'filter', config: {dimension: 'v', '>': 1}}}],
            xAxis: {type: 'category'}, yAxis: {}, series: [{type: 'bar', datasetIndex: 1}]
        }), frame
    ),
    /** Old names in the option */
    getOptionCompat: steps(still({
        ...axes, grid: {containLabel: true}, tooltip: {renderMode: 'richText', trigger: 'item'},
        series: [
            {type: 'line', data: [1, 2, 3], areaStyle: {normal: {color: 'red'}}, itemStyle: {normal: {color: 'blue', label: {show: true}}, emphasis: {color: 'green'}},
                hoverAnimation: false},
            {type: 'pie', clockWise: false, hoverOffset: 5, data: [{value: 1, itemStyle: {normal: {color: 'red'}}}]},
            {type: 'gauge', pointer: {color: 'red'}, data: [{value: 5, name: 'g'}]}
        ]
    })),
    getOptionCharts: steps(still({
        parallelAxis: [{dim: 0}, {dim: 1, type: 'category', data: ['p', 'q']}], radar: {indicator: [{name: 'i', max: 5}, {name: 'j', max: 5}, {name: 'k', max: 5}]},
        polar: {}, angleAxis: {}, radiusAxis: {type: 'category', data: days}, singleAxis: {type: 'time'}, calendar: {range: '2017-02'},
        matrix: {x: {data: ['a', 'b']}, y: {data: ['c', 'd']}}, brush: {xAxisIndex: 0}, visualMap: {type: 'piecewise', seriesIndex: 7, max: 5}, ...axes, grid: {},
        series: [
            {type: 'line', smooth: true, data: [1, 2, 3], markPoint: {data: [{type: 'max'}]}, markLine: {data: [{type: 'average'}]}, markArea: {data: [[{xAxis: 1}, {xAxis: 2}]]}},
            {type: 'scatter', data: [[1, 2]]}, {type: 'effectScatter', data: [[2, 2]]}, {type: 'bar', coordinateSystem: 'polar', data: [1, 2]},
            {type: 'candlestick', data: [[1, 2, 0, 3]]}, {type: 'boxplot', data: [[1, 2, 3, 4, 5]]}, {type: 'pictorialBar', symbol: 'rect', data: [2]},
            {type: 'heatmap', coordinateSystem: 'calendar', data: [['2017-02-03', 1]]}, {type: 'radar', data: [{value: [1, 2, 3]}]},
            {type: 'parallel', data: [[1, 'p']]}, {type: 'themeRiver', data: [['2017-01-01', 1, 'r'], ['2017-01-02', 2, 'r']]},
            {type: 'funnel', data: [{name: 'f', value: 1}]}, {type: 'gauge', data: [1]}, {type: 'pie', data: [1]},
            {type: 'tree', data: [{name: 't', children: [{name: 'u'}]}]}, {type: 'treemap', data: [{name: 't', value: 1}]},
            {type: 'sunburst', data: [{name: 't', value: 1}]}, {type: 'graph', layout: 'force', data: [{name: 'n'}, {name: 'm'}], links: [{source: 'n', target: 'm'}]},
            {type: 'sankey', data: [{name: 'n'}, {name: 'm'}], links: [{source: 'n', target: 'm', value: 1}]},
            {type: 'chord', data: [{name: 'n'}, {name: 'm'}], links: [{source: 'n', target: 'm', value: 1}]},
            {type: 'lines', coordinateSystem: 'cartesian2d', data: [{coords: [[0, 1], [1, 2]]}]}
        ]
    }), frame)
};
