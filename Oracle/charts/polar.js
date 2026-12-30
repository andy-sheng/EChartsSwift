'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const category = {type: 'category', data: days};
const values = [12, 20, 15, 3, 8, 17, 6];
/** The bars are radial, the base axis is the angle axis. */
const radial = {polar: {}, angleAxis: category, radiusAxis: {}};
/** The bars are rings, the base axis is the radius axis. */
const tangential = {polar: {}, angleAxis: {}, radiusAxis: category};
const series = (type, data, option) => ({type, coordinateSystem: 'polar', data, ...option});
const bar = (data, option) => series('bar', data, option);
const line = (data, option) => series('line', data, option);
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const mouse = (option, ...points) => ({
    steps: [['setOption', {animation: false, ...option}], ...frames(16),
        ...points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ...frames(16, 300)])]
});
/** [radius, angle] */
const spiral = count => Array.from({length: count}, (_, i) => [i / count * 10, i * 1440 / count % 360]);
const show = {show: true};

module.exports = {
    polarDirectionsOfNumbers: still(...[[1, true], [0, false], [true, 1], [false, 0]].map(([clockwise, inverse]) => (
        {...radial, angleAxis: {...category, clockwise, inverse}, series: [bar(values)]}
    ))),
    // The integers come first, as in an object.
    polarBarNumericStacks: still({
        ...radial, series: ['x', 5, '01', 1, 5].map((stack, i) => bar(values.map(value => value + i), {stack}))
    }),
    polarAxes: still(
        {polar: {}, angleAxis: {max: 100}, radiusAxis: {max: 10}, series: [line([])]},
        {angleAxis: {startAngle: 30}, radiusAxis: {inverse: true}},
        {angleAxis: {clockwise: false}, radiusAxis: {inverse: false}},
        {angleAxis: {inverse: true}},
        {angleAxis: {startAngle: 180, endAngle: 0}, polar: {center: ['30%', 220], radius: [30, '70%']}},
        {angleAxis: {show: false}},
        {radiusAxis: {show: false}, angleAxis: {show: true}}
    ),
    polarCategories: still(
        {...radial, series: [bar(values)]},
        {angleAxis: {boundaryGap: false}},
        {angleAxis: {startAngle: 180, endAngle: 0}},
        {angleAxis: {startAngle: 180, endAngle: 0, boundaryGap: true}},
        {...tangential, angleAxis: {type: 'value', startAngle: 90, endAngle: null, data: null}, radiusAxis: {type: 'category', data: days}},
        {radiusAxis: {boundaryGap: false}},
        {radiusAxis: {inverse: true}}
    ),
    polarAxisStyles: still(
        {
            polar: {radius: ['20%', '75%']},
            angleAxis: {
                max: 60, splitNumber: 6, name: 'angle',
                axisLine: {lineStyle: {color: 'red', width: 3}}, axisTick: {inside: true, length: 8, lineStyle: {width: 2}},
                minorTick: {show: true, splitNumber: 3, length: 4}, axisLabel: {margin: 14, color: 'blue', formatter: '{value} km'},
                splitLine: {show: true, lineStyle: {color: ['#aaa', '#ccc', 'green'], type: 'dashed'}},
                minorSplitLine: {show: true, lineStyle: {color: '#eee'}},
                splitArea: {show: true, areaStyle: {color: ['#fee', '#eef']}}
            },
            radiusAxis: {
                max: 10, name: 'radius', nameLocation: 'middle', nameGap: 30,
                axisLine: {lineStyle: {color: 'purple', width: 2}}, axisTick: {length: 10},
                minorTick: {show: true}, axisLabel: {rotate: 45, fontSize: 9},
                splitLine: {lineStyle: {color: ['red', 'green'], width: 2}},
                minorSplitLine: {show: true},
                splitArea: {show: true, areaStyle: {color: 'rgba(0,0,255,0.1)', shadowBlur: 5}}
            },
            series: [line([])]
        },
        {angleAxis: {startAngle: 0, endAngle: 250}, polar: {radius: '60%'}},
        {angleAxis: {clockwise: false}, radiusAxis: {inverse: true, nameLocation: 'end'}}
    ),
    polarManyCategories: still(
        {
            polar: {radius: '40%'}, radiusAxis: {},
            angleAxis: {type: 'category', data: Array.from({length: 90}, (_, i) => 'c' + i)},
            series: [line(Array.from({length: 90}, (_, i) => i % 13), {showSymbol: false})]
        },
        {angleAxis: {axisLabel: {interval: 9}, axisTick: {interval: 4}, splitLine: {show: true}}},
        {polar: {radius: '90%'}, angleAxis: {axisLabel: {interval: 'auto'}, axisTick: {interval: 'auto'}}}
    ),
    polarLabelStyles: still({
        polar: {},
        angleAxis: {
            type: 'category', triggerEvent: true, axisTick: {alignWithLabel: true},
            data: ['a', {value: 'b', textStyle: {color: 'red', fontSize: 20}}, 'a long name of a category', 'd'],
            axisLabel: {width: 60, overflow: 'truncate'}
        },
        radiusAxis: {type: 'log', triggerEvent: true},
        series: [line([1, 10, 100, 1000])]
    }),
    polarTwo: still({
        polar: [{center: ['25%', '50%'], radius: '50%'}, {center: ['75%', '50%'], radius: [20, '50%']}],
        angleAxis: [{...category, polarIndex: 0}, {polarIndex: 1}],
        radiusAxis: [{polarIndex: 0}, {...category, polarIndex: 1}],
        series: [bar(values, {polarIndex: 0}), bar(values, {polarIndex: 1}), line(values, {polarIndex: 0})]
    }),
    polarBarRadial: animated(
        {...radial, series: [bar(values)]},
        {series: [{data: [5, 9, 20, 12, 3, 7, 16]}]},
        {series: [{data: [5, 9, 20]}]},
        {angleAxis: {data: days.slice(1, 5)}, series: [{data: ['-', 9, 14, 6]}]}
    ),
    polarBarTangential: animated(
        {...tangential, series: [bar(values)]},
        {series: [{data: [5, 9, 20, 12, 3, 7, 16]}]},
        {series: [{data: [5, 9, 20]}]}
    ),
    polarBarStack: animated(
        {...radial, series: [
            bar(values, {stack: 'x'}), bar(values.map(v => v / 2), {stack: 'x'}), bar(values.map(v => -v / 3), {stack: 'x'}),
            bar(values, {barWidth: 10}), bar(values, {barMaxWidth: 5, stack: 'y'})
        ]},
        {series: [{data: [3, 3, 3]}]}
    ),
    polarBarStackTangential: still(
        {...tangential, angleAxis: {max: 80}, series: [
            bar(values, {stack: 'x'}), bar(values.map(v => v / 2), {stack: 'x', barMinAngle: 30}), bar(values, {barGap: '10%'})
        ]},
        {series: [{barCategoryGap: '50%'}, {}, {barCategoryGap: 10, barWidth: '20%'}]}
    ),
    polarBarMin: still(
        {...radial, series: [bar([0, 1, -1, 100, 3, null, NaN], {barMinHeight: 20})]},
        {...tangential, angleAxis: {type: 'value'}, series: [{barMinHeight: 0, barMinAngle: 15}]}
    ),
    polarBarRoundCap: animated(
        {...tangential, angleAxis: {max: 30}, series: [bar(values, {roundCap: true, showBackground: true})]},
        {series: [{data: [5, 9, 20, 12, 3, 7, 16]}]},
        {series: [{roundCap: false}]},
        {series: [{roundCap: true, data: [8, 9, 25]}]}
    ),
    // The sectors are always replaced.
    polarBarRoundCapRadial: animated(
        {...radial, series: [bar(values, {roundCap: true})]},
        {series: [{data: [5, 9, 20, 12, 3, 7, 16]}]}
    ),
    polarBarBackground: animated(
        {...radial, series: [bar(values, {showBackground: true, backgroundStyle: {color: 'rgba(220,220,220,0.8)', borderRadius: 5}})]},
        {series: [{data: [5, 9, 20], backgroundStyle: {color: 'pink'}}]},
        {series: [{data: [5, 9, 20, 4, 5]}]}
    ),
    polarBarItems: still(
        {...tangential, series: [bar([
            {value: 12, itemStyle: {color: 'red', borderRadius: 5}}, {value: 20, itemStyle: {borderRadius: ['20%', '50%']}, cursor: 'move'},
            0, {value: 3, itemStyle: {borderColor: 'blue', borderWidth: 3}}, 8, null, 6
        ], {itemStyle: {borderRadius: 2}, emphasis: {itemStyle: {color: 'green'}}})]},
        {series: [{data: [{value: 0, label: show}, 0, 5]}]}
    ),
    polarBarLabels: still(
        ...['outside', 'inside', 'middle', 'start', 'insideStart', 'end', 'insideEnd', 'top', ['50%', 10], null].map((position, i) => ({
            ...(i ? {} : {...radial, animation: false}),
            series: [bar(values, {label: {show: true, position, rotate: null}})]
        })),
        {series: [{label: {position: 'middle', rotate: 30, distance: 12}}]},
        {series: [{label: {position: 'insideEnd', distance: 12}, data: [12, -20, 15]}]}
    ),
    polarBarLabelsTangential: still(
        ...['outside', 'inside', 'middle', 'start', 'insideStart', 'end', 'insideEnd'].map((position, i) => ({
            ...(i ? {} : {...tangential, animation: false}),
            series: [bar(values, {label: {show: true, position, formatter: '{b}: {c}'}})]
        })),
        {series: [{roundCap: true, label: {position: 'insideStart'}}]},
        {series: [{label: {position: 'end'}}], angleAxis: {clockwise: false}},
        {series: [{label: {position: 'outside'}}], radiusAxis: {inverse: true}}
    ),
    polarBarClip: still(
        {...radial, radiusAxis: {min: 5, max: 15}, series: [bar(values, {stack: 'x'}), bar(values, {stack: 'x'})]},
        {series: [{clip: false}, {}]},
        {...tangential, radiusAxis: {type: 'category', data: days, min: 1, max: 4}, angleAxis: {type: 'value', max: 10},
            series: [{clip: true}, {}]},
        {series: [{roundCap: true}, {roundCap: true}]}
    ),
    polarLineCategories: animated(
        {...radial, series: [line(values), line(values.map(v => v / 2), {areaStyle: {}, smooth: true})]},
        {series: [{data: [5, 9, 20, 12, 3, 7, 16]}, {}]},
        {series: [{data: [5, 9, 20, '-', 3]}, {areaStyle: {origin: 'start'}}]}
    ),
    polarLineOnRadius: animated(
        {...tangential, series: [line(values, {areaStyle: {}}), line(values, {stack: 'x'}), line(values, {stack: 'x', areaStyle: {}})]},
        {radiusAxis: {data: days.slice(2)}, series: [{data: values.slice(2)}, {}, {}]}
    ),
    polarLineValues: animated(
        {polar: {}, angleAxis: {type: 'value', startAngle: 0}, radiusAxis: {min: 0}, series: [
            line(spiral(60), {showSymbol: false}), line(spiral(20), {symbolSize: 8, step: 'end', label: show})
        ]},
        {radiusAxis: {max: 6}, series: [{}, {clip: false}]},
        {polar: {radius: ['20%', '80%']}, series: [{}, {clip: true}]}
    ),
    // The end label is not supported.
    polarLineEndLabel: still({...radial, series: [line(values, {endLabel: show, showAllSymbol: false})]}),
    // The line gets a new clip path and new symbols if the coordinate system changes.
    polarLineToGrid: animated(
        {...radial, xAxis: category, yAxis: {}, series: [line(values)]},
        {series: [{coordinateSystem: 'cartesian2d'}]},
        {series: [{coordinateSystem: 'polar'}]}
    ),
    polarLineDelay: animated({...radial, series: [
        line(values, {animationDuration: () => 600, animationDelay: idx => idx * 50}),
        line(values.map(v => v / 2), {animationDuration: 400, animationDelay: 200})
    ]}),
    polarScatter: animated(
        {polar: {}, angleAxis: {type: 'value', max: 360}, radiusAxis: {}, series: [
            series('scatter', spiral(30), {symbolSize: value => value[0] * 2 + 2}),
            series('effectScatter', spiral(5), {rippleEffect: {number: 2}})
        ]},
        {radiusAxis: {max: 7}, series: [{data: spiral(20)}, {}]},
        {series: [{clip: false}, {}]}
    ),
    polarScatterCategories: still({
        polar: {}, angleAxis: {...category, boundaryGap: false}, radiusAxis: {type: 'category', data: ['a', 'b', 'c']},
        series: [series('scatter', [[0, 1, 5], [1, 2, 10], [2, 6, 12], ['b', 'Thu', 20]], {symbolSize: value => value[2]})]
    }),
    polarScatterLarge: still({polar: {}, angleAxis: {type: 'value'}, radiusAxis: {max: 8},
        series: [series('scatter', spiral(200), {large: true, largeThreshold: 100, progressive: 0, symbolSize: 4})]}),
    polarLines: still({polar: {radius: '60%'}, angleAxis: {type: 'value', max: 360}, radiusAxis: {max: 10}, series: [
        series('lines', [{coords: [[2, 0], [8, 90]]}, {coords: [[5, 180], [12, 270]]}, {coords: [[1, 45], [9, 200]]}], {
            symbol: ['none', 'arrow'], lineStyle: {curveness: 0.2}
        })
    ]}),
    polarVisualMap: still({...radial, visualMap: {min: 0, max: 20, inRange: {color: ['blue', 'red']}}, series: [bar(values), line(values)]}),
    polarTime: still(
        {polar: {}, angleAxis: {type: 'time'}, radiusAxis: {}, series: [
            line(values.map((v, i) => [v, Date.UTC(2023, 0, 1 + i)])), bar(values.map((v, i) => [v / 2, Date.UTC(2023, 0, 1 + i)]))
        ]},
        {angleAxis: {boundaryGap: ['10%', '10%']}}
    ),
    polarBarOnValues: still({polar: {}, angleAxis: {type: 'value', max: 360}, radiusAxis: {type: 'value'},
        series: [bar([[5, 30], [8, 90], [3, 180], [9, 300]], {barWidth: 20}), bar([[5, 60], [8, 120]])]}),
    polarContainShape: still({polar: {}, angleAxis: {type: 'time', containShape: true}, radiusAxis: {}, series: [
        bar(values.map((v, i) => [v / 2, Date.UTC(2023, 0, 1 + i)]))
    ]}),
    polarTooltipItem: mouse(
        {...radial, tooltip: {}, series: [bar(values, {name: 'a'}), line(values, {name: 'b'})]},
        [330, 160], [340, 200], [300, 300], [5, 5]
    ),
    polarTooltipAxis: mouse(
        {...radial, tooltip: {trigger: 'axis'}, series: [bar(values, {name: 'a'}), line(values, {name: 'b'})]},
        [330, 160], [340, 220], [250, 120], [5, 5]
    ),
    polarPointerCross: mouse(
        {...radial, tooltip: {trigger: 'axis', axisPointer: {type: 'cross', label: {margin: 8}}}, series: [bar(values), line(values)]},
        [330, 160], [340, 220], [250, 120], [5, 5]
    ),
    polarPointerShadow: mouse(
        {...tangential, tooltip: {trigger: 'axis', axisPointer: {type: 'shadow', label: show}}, series: [bar(values)]},
        [330, 160], [340, 220], [200, 120]
    ),
    polarPointerShadowAngle: mouse(
        {...radial, tooltip: {trigger: 'axis', axisPointer: {type: 'shadow', label: show}}, series: [bar(values)]},
        [330, 160], [340, 220], [200, 120]
    ),
    polarPointerValues: mouse(
        {
            polar: {radius: [20, '70%']}, tooltip: {trigger: 'axis'},
            angleAxis: {type: 'value', startAngle: 30, max: 360, axisPointer: {snap: true, label: {show: true, precision: 1}}},
            radiusAxis: {axisLabel: {rotate: 30}, axisPointer: {show: true, type: 'line', label: {show: true, formatter: p => p.axisDimension + p.axisIndex + ':' + p.value}}},
            series: [line(spiral(30)), series('scatter', spiral(10))]
        },
        [330, 160], [340, 220], [250, 120]
    ),
    polarPointerAnimation: {
        steps: [
            ['setOption', {...radial, tooltip: {trigger: 'axis', axisPointer: {type: 'shadow'}}, series: [bar(values)]}], ...frames(16, 1500),
            ['mouse', 'mousemove', 330, 160], ...frames(16, 100, 400),
            ['mouse', 'mousemove', 340, 220], ...frames(16, 100, 400),
            ['mouse', 'mousemove', 5, 5], ...frames(16, 400)
        ]
    },
    polarActions: {
        steps: [
            ['setOption', {...radial, animation: false, axisPointer: {link: [{angleAxisIndex: 'all'}]}, tooltip: {trigger: 'axis'}, series: [
                bar(values, {emphasis: {focus: 'series', itemStyle: {color: 'red'}, label: show}, selectedMode: true}),
                line(values, {emphasis: {focus: 'self', lineStyle: {width: 5}}, showSymbol: false})
            ]}], ...frames(16),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}], ...frames(16, 400),
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 1}], ...frames(16, 400),
            ['dispatchAction', {type: 'highlight', seriesIndex: 1, dataIndex: 2}], ...frames(16, 400),
            ['dispatchAction', {type: 'downplay'}], ...frames(16, 400),
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 3}], ...frames(16, 400),
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 4}], ...frames(16, 400),
            ['dispatchAction', {type: 'hideTip'}], ...frames(16, 400)
        ]
    },
    polarDataZoom: animated(
        {...radial, dataZoom: [{type: 'slider', angleAxisIndex: 0, start: 20, end: 70}, {type: 'inside', radiusAxisIndex: 0, end: 60}],
            series: [bar(values), line(values)]},
        {dataZoom: [{start: 0, end: 50}, {}]}
    ),
    polarDataZoomInside: {
        steps: [
            ['setOption', {...radial, animation: false, dataZoom: [{type: 'inside', angleAxisIndex: 0}, {type: 'inside', radiusAxisIndex: 0}],
                angleAxis: {type: 'value', max: 360}, series: [line(spiral(30))]}], ...frames(16),
            ['mouse', 'mousewheel', 340, 160, {zrDelta: 1}], ...frames(16, 300),
            ['mouse', 'mousewheel', 280, 230, {zrDelta: 1}], ...frames(16, 300),
            ['mouse', 'mousedown', 340, 160], ['mouse', 'mousemove', 350, 190], ['mouse', 'mouseup', 350, 190], ...frames(16, 300)
        ]
    },
    polarLegend: {
        steps: [
            ['setOption', {...radial, legend: {}, series: [bar(values, {name: 'a'}), bar(values, {name: 'b'}), line(values, {name: 'c'})]}],
            ...frames(16, 1500),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'a'}], ...frames(16, 400, 1500),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'c'}], ...frames(16, 400, 1500),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'a'}], ...frames(16, 400, 1500)
        ]
    },
    polarConvert: {
        steps: [
            ['setOption', {...radial, animation: false, series: [bar(values)]}], ...frames(16),
            ...[{polarIndex: 0}, {seriesIndex: 0}, 'polar'].flatMap(finder => [
                ['convert', 'convertToPixel', finder, [10, 'Wed']], ['convert', 'convertToPixel', finder, [5, 3]],
                ['convert', 'convertFromPixel', finder, [350, 150]], ['convert', 'convertFromPixel', finder, [10, 10]],
                ['convert', 'containPixel', finder, [350, 150]], ['convert', 'containPixel', finder, [10, 10]]
            ]),
            ['convert', 'convertToPixel', {angleAxisIndex: 0}, 'Wed'], ['convert', 'convertFromPixel', {radiusAxisIndex: 0}, 100]
        ]
    },
    polarRemoved: {
        steps: [
            ['setOption', {...tangential, series: [bar(values), line(values)]}], ...frames(16, 1500),
            ['setOption', {series: [line(values)]}, {replaceMerge: 'series'}], ...frames(16, 400, 1500),
            ['setOption', {polar: [], angleAxis: [], radiusAxis: [], series: []},
                {replaceMerge: ['polar', 'angleAxis', 'radiusAxis', 'series']}], ...frames(16, 400, 1500)
        ]
    }
};
