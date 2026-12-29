'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const series = (type, k, option) => ({type, name: type + k, data: days.map((_, i) => (i * k) % 7 + 1), ...option});
const two = [series('line', 3), series('bar', 5)];
const points = (n, k) => Array.from({length: n}, (_, i) => [i * 3.7 + 1, (i * k) % 11 * 1.3 + 2]);
const still = {animation: false};
const once = (option, more) => ({steps: [['setOption', {...still, ...option}], ['frame', 16]], ...more});
const mouse = (...events) => events.flatMap(([name, x, y, more]) => [
    more ? ['mouse', name, x, y, more] : ['mouse', name, x, y], ['frame', 16]
]);
const interact = (option, ...steps) => ({steps: [['setOption', {...still, ...option}], ['frame', 200], ...steps]});
const press = (x, y) => ['mousemove', 'mousedown', 'mouseup', 'click'].map(name => ['mouse', name, x, y]);
const click = (x, y) => [...press(x, y), ['frame', 16]];
const drag = (from, ...to) => [
    ...mouse(['mousemove', ...from], ['mousedown', ...from]),
    ...to.flatMap(point => [['mouse', 'mousemove', ...point], ['frame', 120]]),
    ...mouse(['mouseup', ...to[to.length - 1]], ['click', ...to[to.length - 1]])
];
const magicType = {type: ['line', 'bar', 'stack']};
const all = {saveAsImage: {}, restore: {}, dataView: {}, dataZoom: {}, magicType};
/** The features at the left, so that the first icon is at (39, 40) and the next ones follow about every 28.6. */
const at = (feature, option) => ({toolbox: {left: 15, top: 15, feature, ...option}});
const icon = i => [39 + 28.6 * i, 40];

module.exports = {
    // ------------------------------------------------------------------ what it looks like
    all: once({...axes, toolbox: {feature: all}, series: two}),
    vertical: once({...axes, toolbox: {orient: 'vertical', left: 'right', top: 'center', feature: all}, series: two}),
    empty: once({toolbox: [{}, {feature: {}}]}),
    hidden: once({...axes, toolbox: {show: false, feature: all}, series: two}),
    someHidden: once({...axes, toolbox: {feature: {...all, restore: {show: false}, dataView: {show: false}}}, series: two}),
    styles: once({
        ...axes, series: two,
        toolbox: {
            itemSize: 24, itemGap: 14, padding: [5, 20], left: 30, top: 20, backgroundColor: '#eef', borderColor: 'red',
            borderWidth: 2, borderRadius: 6, iconStyle: {color: 'yellow', borderColor: 'blue', borderWidth: 2, shadowBlur: 3},
            feature: {
                saveAsImage: {iconStyle: {borderColor: 'green'}, title: 'Save'},
                magicType: {type: ['stack', 'line'], icon: {line: 'rect'}, title: {line: 'To line'}},
                myTool: {icon: 'circle', title: 'Mine', onclick: () => null},
                myHidden: {show: false, icon: 'circle'},
                unknown: {icon: 'circle', onclick: () => null}
            }
        }
    }),
    locale: once({...axes, toolbox: {feature: {restore: {title: '还原'}, dataZoom: {title: {zoom: 'Z', back: 'B'}}}}, series: two}),
    dark: once({...axes, toolbox: {feature: all}, series: two}, {theme: 'dark'}),
    theme: once({...axes, toolbox: {feature: {saveAsImage: {}, dataView: {title: 'own'}}}, series: two}, {
        theme: {
            toolbox: {
                iconStyle: {borderColor: 'purple'},
                feature: {saveAsImage: {iconStyle: {borderColor: 'orange'}}, dataView: {title: 'theme'}, restore: {show: true}}
            }
        }
    }),
    update: {
        steps: [
            ['setOption', {...axes, toolbox: {feature: {saveAsImage: {}, restore: {}}}, series: two}],
            ['frame', 0], ['frame', 2000],
            ['setOption', {toolbox: {feature: {dataView: {}, saveAsImage: {show: false}}}}],
            ['frame', 16],
            ['setOption', {toolbox: {itemSize: 20, feature: {saveAsImage: {show: true}, restore: {icon: 'diamond'}}}}],
            ['frame', 16],
            ['resize', 400, 300], ['frame', 16],
            ['setOption', {toolbox: {show: false}}], ['frame', 16]
        ]
    },
    // ------------------------------------------------------------------ the mouse over an icon
    hover: interact({...axes, ...at(all), series: two},
        ...mouse(['mousemove', ...icon(0)], ['mousemove', ...icon(1)], ['mousemove', ...icon(4)], ['mousemove', 300, 200])),
    hoverRightBottom: interact({...axes, toolbox: {right: 5, bottom: 5, feature: all}, series: two},
        ...mouse(['mousemove', 570, 370], ['mousemove', 510, 370], ['mousemove', 300, 200])),
    hoverVertical: interact({...axes, toolbox: {orient: 'vertical', right: 5, top: 5, feature: all}, series: two},
        ...mouse(['mousemove', 570, 30], ['mousemove', 570, 58])),
    hoverVerticalLeft: interact({...axes, ...at(all, {orient: 'vertical'}), series: two},
        ...mouse(['mousemove', 40, 40], ['mousemove', 40, 68])),
    hoverStyles: interact({
        ...axes, series: two,
        ...at({
            saveAsImage: {emphasis: {iconStyle: {
                color: 'pink', borderColor: 'black', textFill: 'red', textBackgroundColor: '#ccc', textPosition: 'left',
                textAlign: 'right', textPadding: 5, textBorderRadius: 3, textFontSize: 20, textFontFamily: 'serif'
            }}},
            restore: {}
        }, {emphasis: {iconStyle: {color: 'cyan'}}})
    }, ...mouse(['mousemove', ...icon(0)], ['mousemove', ...icon(1)])),
    hoverNoTitle: interact({...axes, ...at(all, {showTitle: false}), series: two}, ...mouse(['mousemove', ...icon(0)])),
    hoverTooltip: interact({
        ...axes, series: two, tooltip: {},
        ...at(all, {showTitle: false, tooltip: {show: true, formatter: params => params.name + ': ' + params.title}})
    }, ...mouse(['mousemove', ...icon(0)], ['mousemove', ...icon(2)])),
    // ------------------------------------------------------------------ the features
    myTool: interact({...axes, ...at({myTool: {icon: 'circle', title: 'Mine', onclick: () => 1}}), series: two},
        ...click(...icon(0))),
    saveAsImage: interact({...axes, title: {text: 'The title'}, legend: {}, ...at({saveAsImage: {}}), series: two},
        ...click(...icon(0))),
    saveAsImageOptions: interact({
        ...axes, legend: {}, backgroundColor: '#ffe', series: two,
        ...at({saveAsImage: {
            type: 'jpeg', name: 'my.chart', backgroundColor: 'red', excludeComponents: ['toolbox', 'legend'], pixelRatio: 2
        }})
    }, ...click(...icon(0))),
    saveAsImageBackground: interact({...axes, backgroundColor: '#ffe', ...at({saveAsImage: {excludeComponents: []}}), series: two},
        ...click(...icon(0))),
    restore: {
        steps: [
            ['setOption', {...still, ...axes, legend: {}, dataZoom: [{start: 20, end: 60}, {type: 'inside'}], ...at({restore: {}}), series: two}],
            ['frame', 200],
            ['dispatchAction', {type: 'dataZoom', start: 40, end: 100}],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'line3'}],
            ['frame', 200],
            ...click(...icon(0)),
            ['setOption', {series: [{}, series('bar', 2)]}], ['frame', 16],
            ['dispatchAction', {type: 'restore'}], ['frame', 16]
        ]
    },
    magicType: interact({...axes, ...at({magicType}), series: two},
        ...click(...icon(0)), ...click(...icon(1)), ...click(...icon(2)), ...click(...icon(2)), ...click(...icon(0))),
    magicTypeAnimation: {
        steps: [
            ['setOption', {...axes, ...at({magicType}), series: two}], ['frame', 0], ['frame', 2000],
            ...press(...icon(0)), ['frame', 0], ['frame', 300], ['frame', 2000],
            ...press(...icon(2)), ['frame', 0], ['frame', 300], ['frame', 2000]
        ]
    },
    magicTypeOptions: interact({
        ...axes, xAxis: [axes.xAxis, {type: 'category', data: days}],
        series: [series('line', 3), series('bar', 5, {xAxisIndex: 1, stack: 'a'}), series('scatter', 2)],
        ...at({magicType: {
            type: ['bar', 'line', 'stack', 'tiled'], seriesIndex: {line: 1, bar: [0]},
            option: {line: {smooth: true, areaStyle: {}}, bar: {itemStyle: {color: 'green'}}}
        }})
    }, ...click(...icon(0)), ...click(...icon(1)), ...click(...icon(2))),
    magicTypeHorizontal: interact({
        xAxis: {}, yAxis: {type: 'category', data: days}, ...at({magicType}), series: two
    }, ...click(...icon(1)), ...click(...icon(0))),
    magicTypeNoAxis: interact({...at({magicType}), series: [{type: 'pie', data: [1, 2, 3]}]}, ...click(...icon(0)), ...click(...icon(2))),
    magicTypeAction: interact({...axes, ...at({magicType}), series: two},
        ['dispatchAction', {type: 'changeMagicType', newOption: {series: [{id: 'x', type: 'line', data: [3, 2, 1]}]}}], ['frame', 16]),
    // ------------------------------------------------------------------ the data view
    dataView: interact({...axes, ...at({dataView: {}}), series: two},
        ...click(...icon(0)), ['dataView', 'close'], ['frame', 16], ...click(...icon(0)),
        ['dataView', 'refresh', ' \tline3\tbar5\nMon\t5\t6\nOther\t1\t2\n\nLast\t9'], ['frame', 16]),
    dataViewTwice: interact({...axes, ...at({dataView: {}}), series: two}, ...click(...icon(0)), ...click(...icon(0)),
        ['dataView', 'refresh'], ['frame', 16]),
    dataViewAnimation: {
        steps: [
            ['setOption', {...axes, ...at({dataView: {}}), series: two}], ['frame', 0], ['frame', 2000],
            ...press(...icon(0)), ['dataView', 'refresh', ' \tline3\tbar5\nMon\t5\t6\nTue\t1\t2'],
            ['frame', 0], ['frame', 300], ['frame', 2000]
        ]
    },
    dataViewStyles: interact({
        ...axes, series: two,
        ...at({dataView: {
            readOnly: true, lang: ['Title', 'Close it', 'Refresh it'], backgroundColor: '#111', textColor: '#eee', textareaColor: '#222',
            textareaBorderColor: '#333', buttonColor: 'red', buttonTextColor: 'blue'
        }})
    }, ...click(...icon(0)), ['dataView', 'close'], ['frame', 16]),
    dataViewNoLang: interact({...axes, series: two, ...at({dataView: {title: 'My view', lang: ['', 'a', 'b']}})}, ...click(...icon(0))),
    dataViewList: interact({
        xAxis: {}, yAxis: {}, ...at({dataView: {}}),
        series: [
            {type: 'scatter', name: 'points', data: points(5, 3)},
            {type: 'pie', name: 'parts', radius: 50, data: [{name: 'a', value: 1, itemStyle: {color: 'red'}}, {name: 'b', value: 2}, 3]}
        ]
    }, ...click(...icon(0)), ['dataView', 'refresh',
        'points\n1\t2\n3\t4\n\n20\t10\nnamed\t5\t6\n\n' + '-'.repeat(59) + '\n\nparts\na\t5\n2\nc\t7\nd\n']
    , ['frame', 16]),
    dataViewMixed: interact({
        xAxis: [{type: 'category', data: days}, {type: 'value'}], yAxis: [{}, {type: 'category', data: ['p', {value: 'q'}, 'r']}],
        ...at({dataView: {}}),
        series: [
            series('line', 3), {type: 'scatter', name: 'points', data: points(3, 3)},
            {type: 'bar', name: 'horizontal', xAxisIndex: 1, yAxisIndex: 1, data: [1, '-', 3]},
            {type: 'bar', name: 'short', data: [{value: 1, itemStyle: {color: 'red'}}, 2]}
        ]
    }, ...click(...icon(0)), ['dataView', 'refresh'], ['frame', 16]),
    dataViewNewSeries: interact({...axes, ...at({dataView: {}}), series: two}, ...click(...icon(0)),
        ['dataView', 'refresh', ' \tline3\tnew\nMon\t5\t6\nTue\t1\t2\n' + '-'.repeat(59) + '\nmore\n1\t2'], ['frame', 16]),
    dataViewContent: interact({
        ...axes, series: two,
        ...at({dataView: {
            optionToContent: option => '<b>' + option.series.length + '</b>',
            contentToOption: () => ({series: [{name: 'line3', data: [7, 6, 5]}]})
        }})
    }, ...click(...icon(0)), ['dataView', 'refresh', '<i>edited</i>'], ['frame', 16]),
    dataViewContentOnly: interact({...axes, series: two, ...at({dataView: {optionToContent: () => '<b>x</b>'}})},
        ...click(...icon(0)), ['dataView', 'refresh', '<i>edited</i>'], ['frame', 16]),
    dataViewRemoved: interact({...axes, ...at({dataView: {}}), series: two}, ...click(...icon(0)),
        ['setOption', {toolbox: {feature: {dataView: {show: false}}}}], ['frame', 16]),
    dataViewAction: interact({...axes, ...at({dataView: {}}), series: [series('line', 3, {
        data: [{name: 'first', value: 1, symbolSize: 20}, {value: 2, symbolSize: 30}, 3]
    })]}, ['dispatchAction', {type: 'changeDataView', newOption: {
        series: [{name: 'line3', data: [5, {name: 'n', value: 6}, 7, 8]}, {data: [[1, 2]]}], title: {text: 'new'}
    }}], ['frame', 16]),
    // ------------------------------------------------------------------ the data zoom
    dataZoom: interact({...axes, ...at({dataZoom: {}}), series: two},
        ...click(...icon(0)), ...drag([200, 150], [300, 200], [400, 260]), ...drag([150, 100], [250, 300]),
        ...click(...icon(1)), ...click(...icon(1)), ...click(...icon(1)), ...click(...icon(0)), ...drag([200, 150], [300, 200])),
    dataZoomValueAxes: interact({
        xAxis: {}, yAxis: {scale: true}, ...at({dataZoom: {}}), series: [{type: 'scatter', data: points(30, 7)}]
    }, ...click(...icon(0)), ...drag([400, 300], [300, 200], [200, 120]), ...click(...icon(1))),
    dataZoomXOnly: interact({...axes, ...at({dataZoom: {yAxisIndex: false}}), series: two},
        ...click(...icon(0)), ...drag([200, 150], [300, 200], [400, 260])),
    dataZoomYOnly: interact({...axes, ...at({dataZoom: {xAxisIndex: 'none', brushStyle: {color: 'red', borderWidth: 2}}}), series: two},
        ...click(...icon(0)), ...drag([200, 150], [300, 200], [400, 260])),
    dataZoomFilterMode: interact({...axes, ...at({dataZoom: {filterMode: 'none'}}), series: two},
        ...click(...icon(0)), ...drag([200, 150], [400, 260])),
    dataZoomGrids: interact({
        grid: [{bottom: '55%'}, {top: '55%'}], ...at({dataZoom: {xAxisIndex: [0, 1]}}),
        xAxis: [axes.xAxis, {...axes.xAxis, gridIndex: 1}], yAxis: [{}, {gridIndex: 1}],
        series: [series('line', 3), series('bar', 5, {xAxisIndex: 1, yAxisIndex: 1})]
    }, ...click(...icon(0)), ...drag([200, 100], [400, 150]), ...drag([200, 250], [300, 300])),
    dataZoomWithSlider: interact({
        ...axes, dataZoom: [{start: 10, end: 90, minValueSpan: 2}, {type: 'inside'}], ...at({dataZoom: {}, restore: {}}), series: two
    }, ...click(...icon(0)), ...drag([200, 150], [400, 260]), ...click(...icon(2))),
    dataZoomAnimation: {
        steps: [
            ['setOption', {...axes, ...at({dataZoom: {}}), series: two}], ['frame', 0], ['frame', 2000],
            ...press(...icon(0)), ['frame', 16],
            ['mouse', 'mousemove', 200, 150], ['mouse', 'mousedown', 200, 150], ['mouse', 'mousemove', 400, 260], ['frame', 120], ['mouse', 'mouseup', 400, 260],
            ['frame', 0], ['frame', 100], ['frame', 2000]
        ]
    },
    dataZoomTooSmall: interact({...axes, ...at({dataZoom: {}}), series: two},
        ...click(...icon(0)), ...drag([200, 150], [203, 152])),
    dataZoomOutside: interact({...axes, ...at({dataZoom: {}}), series: two},
        ...click(...icon(0)), ...drag([30, 150], [300, 200]), ...drag([400, 200], [700, 500])),
    dataZoomAction: interact({...axes, ...at({dataZoom: {}}), series: two},
        ['dispatchAction', {type: 'takeGlobalCursor', key: 'dataZoomSelect', dataZoomSelectActive: true}], ['frame', 16],
        ['dispatchAction', {type: 'takeGlobalCursor', key: 'other'}], ['frame', 16]),
    dataZoomHidden: interact({...axes, ...at({dataZoom: {}, restore: {}}), series: two}, ...click(...icon(0)),
        ['setOption', {toolbox: {feature: {dataZoom: {show: false}}}}], ['frame', 16], ...drag([200, 150], [400, 260]))
};
