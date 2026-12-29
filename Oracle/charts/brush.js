'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const values = {xAxis: {}, yAxis: {}};
const series = (type, k, option) => ({type, name: type + k, data: days.map((_, i) => (i * k) % 7 + 1), ...option});
const points = (n, k) => Array.from({length: n}, (_, i) => [i * 3.7 + 1, (i * k) % 11 * 1.3 + 2]);
const scatter = option => ({type: 'scatter', name: 'points', data: points(12, 7), ...option});
const still = {animation: false};
const once = (option, more) => ({steps: [['setOption', {...still, ...option}], ['frame', 16]], ...more});
const interact = (option, ...steps) => ({steps: [['setOption', {...still, ...option}], ['frame', 200], ...steps]});
const act = payload => [['dispatchAction', payload], ['frame', 200]];
const mouse = (...events) => events.map(([name, x, y, more]) => (more ? ['mouse', name, x, y, more] : ['mouse', name, x, y]));
const start = (brushType, brushMode) => act({
    type: 'takeGlobalCursor', key: 'brush', brushOption: {brushType, ...(brushMode ? {brushMode} : {})}
});
/** The next call of a throttled function runs at once. */
const drag = (from, ...to) => [
    ...mouse(['mousemove', ...from], ['mousedown', ...from]),
    ...to.flatMap(point => [['mouse', 'mousemove', ...point], ['frame', 120]]),
    ...mouse(['mouseup', ...to[to.length - 1]], ['click', ...to[to.length - 1]]), ['frame', 200]
];
const click = (x, y) => [
    ...mouse(['mousemove', x, y], ['mousedown', x, y], ['mouseup', x, y], ['click', x, y]), ['frame', 200]
];
const brushTo = (...areas) => act({type: 'brush', areas});
/** A brush without axes is only global: its areas have a range in pixels. */
const onAxes = {xAxisIndex: 'all'};
const rect = {brushType: 'rect', xAxisIndex: 0, coordRange: [[1, 4], [2, 5]]};
const polygon = [[150, 100], [400, 120], [380, 280], [250, 200], [160, 260]];

module.exports = {
    // ------------------------------------------------------------------ the buttons in the toolbox
    buttons: once({...axes, brush: {}, series: [series('bar', 3)]}),
    buttonsOwn: once({...axes, brush: {toolbox: ['lineX', 'lineY', 'rect', 'lineX']}, series: [series('bar', 3)]}),
    buttonsMerged: once({
        ...axes, brush: [{toolbox: ['lineX', 'clear']}, {toolbox: ['rect']}, {toolbox: 'none'}],
        toolbox: {feature: {restore: {}, brush: {type: ['polygon', 'rect'], title: {rect: 'Mine'}}}}, series: [series('bar', 3)]
    }),
    buttonsNone: once({...axes, brush: {toolbox: []}, toolbox: [{show: true}], series: [series('bar', 3)]}),
    buttonsClicked: interact({...axes, brush: {toolbox: ['lineX', 'keep', 'clear']}, toolbox: {left: 15, top: 15}, series: [series('bar', 3)]},
        ...click(39, 40), ...drag([200, 150], [300, 200]), ...click(67, 40), ...drag([350, 150], [450, 200]),
        ...click(67, 40), ...click(95, 40), ...click(39, 40), ...drag([200, 150], [300, 200])),
    // ------------------------------------------------------------------ drawing with the mouse
    drawRect: interact({...axes, brush: onAxes, series: [series('bar', 3), series('line', 5)]},
        ...start('rect'), ...drag([200, 100], [300, 200], [400, 260]), ...drag([150, 100], [180, 300])),
    drawRectBackwards: interact({...values, brush: {}, series: [scatter()]},
        ...start('rect'), ...drag([400, 260], [300, 200], [200, 100])),
    drawLineX: interact({...axes, brush: onAxes, series: [series('bar', 3)]},
        ...start('lineX'), ...drag([200, 150], [300, 200], [400, 260])),
    drawLineY: interact({...values, brush: {}, series: [scatter()]},
        ...start('lineY'), ...drag([200, 150], [300, 200], [400, 260])),
    drawPolygon: interact({...values, brush: {}, series: [scatter()]},
        ...start('polygon'), ...drag(...polygon)),
    drawPolygonBars: interact({...axes, brush: onAxes, series: [series('bar', 3)]},
        ...start('polygon'), ...drag(...polygon)),
    drawMultiple: interact({...values, brush: {brushMode: 'multiple'}, series: [scatter()]},
        ...start('rect'), ...drag([150, 100], [250, 200]), ...drag([350, 150], [450, 300]), ...start(false)),
    drawSwitch: interact({...values, brush: {}, series: [scatter()]},
        ...start('rect', 'multiple'), ...drag([150, 100], [250, 200]), ...start('polygon', 'multiple'), ...drag(...polygon),
        ...start('lineX', 'single'), ...drag([200, 150], [300, 200])),
    drawOutside: interact({...values, brush: onAxes, series: [scatter()]},
        ...start('rect'), ...drag([400, 200], [500, 300], [700, 500]), ...drag([20, 200], [200, 250])),
    drawGlobal: interact({...values, brush: {xAxisIndex: 'none'}, series: [scatter()]},
        ...start('rect'), ...drag([20, 20], [300, 200])),
    drawMove: interact({...values, brush: onAxes, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200]), ...start(false),
        ...drag([250, 150], [300, 180], [350, 200]), ...drag([350, 250], [380, 300])),
    drawResize: interact({...values, brush: onAxes, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200]),
        ...drag([300, 150], [350, 150]), ...drag([200, 100], [150, 80]), ...drag([350, 200], [100, 60])),
    drawNotTransformable: interact({...values, brush: {transformable: false}, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200]), ...drag([250, 150], [300, 180])),
    drawClick: interact({...values, brush: {}, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200]), ...click(400, 250)),
    drawClickKeep: interact({...values, brush: {removeOnClick: false}, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200]), ...click(400, 250)),
    drawStyle: interact({
        ...values, brush: {brushStyle: {borderWidth: 3, color: 'rgba(0,200,0,0.3)', borderColor: 'green'}, z: 5}, series: [scatter()]
    }, ...start('rect'), ...drag([200, 100], [300, 200])),
    drawDebounce: interact({...values, brush: {throttleType: 'debounce', throttleDelay: 300}, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200], [350, 250])),
    drawFixRate: interact({...values, brush: {throttleType: 'fixRate', throttleDelay: 300}, series: [scatter()]},
        ...start('rect'), ...drag([200, 100], [300, 200], [350, 250], [380, 260], [400, 280])),
    hover: interact({...values, brush: {}, series: [scatter()]}, ...start('rect'),
        ...mouse(['mousemove', 300, 200]), ['frame', 16], ...mouse(['mousemove', 20, 20]), ['frame', 16]),
    // ------------------------------------------------------------------ the action
    actionCoordRange: interact({...axes, brush: onAxes, series: [series('bar', 3), series('scatter', 5)]},
        ...brushTo(rect), ...brushTo({brushType: 'lineX', xAxisIndex: 0, coordRange: ['Tue', 'Thu']}),
        ...brushTo({brushType: 'lineY', yAxisIndex: 0, coordRange: [2, 4]}, {brushType: 'polygon', xAxisIndex: 0, coordRange: [[0, 1], [3, 7], [6, 1]]}),
        ...brushTo()),
    actionRange: interact({...values, brush: {}, series: [scatter()]},
        ...brushTo({brushType: 'rect', range: [[150, 300], [100, 250]]}),
        ...brushTo({brushType: 'polygon', range: polygon}, {brushType: 'lineX', range: [400, 450]})),
    actionAreaOptions: interact({...values, brush: onAxes, series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]], id: 'mine', brushStyle: {color: 'red', opacity: 0.4}, transformable: false, z: 3})),
    actionId: interact({
        ...axes, brush: [{...onAxes, id: 'a', brushLink: 'all'}, {...onAxes, id: 'b', name: 'second', seriesIndex: 1}], series: [series('bar', 3), series('scatter', 5)]
    }, ...act({type: 'brush', brushId: 'b', areas: [rect]}), ...act({type: 'brush', brushIndex: 0, areas: [rect]}),
        ...act({type: 'brush', brushName: 'second', areas: []})),
    // ------------------------------------------------------------------ what is selected
    link: interact({
        ...axes, brush: {brushLink: 'all', xAxisIndex: 0},
        grid: [{bottom: '55%'}, {top: '55%'}],
        xAxis: [axes.xAxis, {...axes.xAxis, gridIndex: 1}], yAxis: [{}, {gridIndex: 1}],
        series: [series('bar', 3), series('scatter', 5, {xAxisIndex: 1, yAxisIndex: 1}), series('line', 2, {xAxisIndex: 1, yAxisIndex: 1})]
    }, ...brushTo(rect)),
    linkSome: interact({
        ...axes, brush: {brushLink: [0, 2], xAxisIndex: 'all'},
        grid: [{bottom: '55%'}, {top: '55%'}],
        xAxis: [axes.xAxis, {...axes.xAxis, gridIndex: 1}], yAxis: [{}, {gridIndex: 1}],
        series: [
            series('bar', 3), series('scatter', 5, {xAxisIndex: 1, yAxisIndex: 1}), series('bar', 2, {xAxisIndex: 1, yAxisIndex: 1})
        ]
    }, ...brushTo(rect), ...brushTo({...rect, xAxisIndex: 1})),
    linkParallel: interact({
        brush: {brushLink: 'all'}, grid: {left: '55%'}, parallel: {right: '55%'},
        parallelAxis: [{dim: 0}, {dim: 1}], ...values,
        series: [{type: 'parallel', data: points(10, 7)}, scatter({data: points(10, 7)})]
    }, ...act({type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: [[5, 20]]}), ...act({type: 'axisAreaSelect', parallelAxisIndex: 0, intervals: []})),
    seriesIndex: interact({...axes, brush: {...onAxes, seriesIndex: [1]}, series: [series('bar', 3), series('bar', 5), series('scatter', 2)]},
        ...brushTo({...rect, coordRange: [[1, 5], [0, 8]]})),
    seriesIndexOne: interact({...axes, brush: {...onAxes, seriesIndex: 0}, series: [series('bar', 3), series('bar', 5)]},
        ...brushTo({...rect, coordRange: [[1, 5], [0, 8]]})),
    legend: interact({...axes, legend: {}, brush: onAxes, series: [series('bar', 3), series('bar', 5)]},
        ...brushTo(rect), ...act({type: 'legendUnSelect', name: 'bar3'})),
    candlestick: interact({
        ...axes, brush: {...onAxes, brushLink: 'all'},
        series: [{type: 'candlestick', data: days.map((_, i) => [i + 2, (i * 3) % 7 + 2, i % 3, i + 5])}, series('line', 3)]
    }, ...brushTo({brushType: 'lineX', xAxisIndex: 0, coordRange: [1, 3]}), ...brushTo({brushType: 'rect', xAxisIndex: 0, coordRange: [[3, 5], [4, 6]]}),
        ...brushTo({brushType: 'polygon', xAxisIndex: 0, coordRange: [[0, 1], [3, 7], [6, 1]]})),
    effectScatter: interact({...values, brush: onAxes, series: [{type: 'effectScatter', data: points(8, 7)}]},
        ...brushTo({...rect, coordRange: [[5, 15], [3, 12]]})),
    large: interact({...values, brush: onAxes, series: [scatter({large: true, largeThreshold: 5}), {
        type: 'bar', large: true, largeThreshold: 5, data: points(10, 5)
    }]}, ...brushTo({...rect, coordRange: [[5, 15], [3, 12]]})),
    pie: interact({brush: {}, series: [{type: 'pie', data: [1, 2, 3]}]}, ...brushTo({brushType: 'rect', range: [[150, 300], [100, 250]]})),
    negativeBars: interact({...axes, brush: onAxes, series: [series('bar', 3, {data: [3, -2, 4, -5, 1, -1, 2]})]},
        ...brushTo({...rect, coordRange: [[1, 3], [-3, -1]]}), ...brushTo({brushType: 'lineY', yAxisIndex: 0, coordRange: [-4, -3]})),
    horizontalBars: interact({xAxis: {}, yAxis: {type: 'category', data: days}, brush: onAxes, series: [series('bar', 3)]},
        ...brushTo({brushType: 'lineY', yAxisIndex: 0, coordRange: [1, 3]}), ...start('lineY'), ...drag([200, 150], [300, 250])),
    // ------------------------------------------------------------------ what it looks like
    visuals: interact({
        ...values, series: [scatter()],
        brush: {...onAxes, inBrush: {color: 'red', symbolSize: 20, symbol: 'diamond', liftZ: 2}, outOfBrush: {colorAlpha: 0.1, opacity: 0.5}}
    }, ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]})),
    visualsUpdate: interact({...values, brush: {...onAxes, outOfBrush: {color: 'yellow'}}, series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]}),
        ['setOption', {brush: {inBrush: {color: 'red'}}}], ['frame', 16],
        ['setOption', {brush: {outOfBrush: {opacity: 0.2}}}], ['frame', 16]),
    visualsAnimation: {
        steps: [
            ['setOption', {...axes, brush: onAxes, series: [series('bar', 3), series('scatter', 5)]}], ['frame', 0], ['frame', 2000],
            ['dispatchAction', {type: 'brush', areas: [rect]}], ['frame', 0], ['frame', 100], ['frame', 2000]
        ]
    },
    dark: {...interact({...axes, brush: onAxes, series: [series('bar', 3)]}, ...brushTo(rect)), theme: 'dark'},
    // ------------------------------------------------------------------ with others
    dataUpdate: interact({...axes, brush: onAxes, series: [series('bar', 3)]},
        ...brushTo(rect), ['setOption', {series: [{data: [7, 6, 5, 4, 3, 2, 1]}]}], ['frame', 16],
        ['setOption', {yAxis: {max: 20}}], ['frame', 16], ['resize', 400, 300], ['frame', 16]),
    dataZoom: interact({...values, brush: onAxes, dataZoom: [{type: 'inside'}, {start: 0, end: 100}], series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]}), ...act({type: 'dataZoom', start: 20, end: 60}),
        ...start('rect'), ...drag([200, 100], [300, 200]), ...act({type: 'dataZoom', start: 0, end: 80})),
    twoCartesians: interact({
        xAxis: [{}, {}], yAxis: [{}, {}], brush: {xAxisIndex: 'all'},
        series: [scatter(), scatter({xAxisIndex: 1, yAxisIndex: 1, name: 'more', data: points(10, 5)})]
    }, ...start('rect'), ...drag([200, 100], [300, 200])),
    visualMap: interact({...values, brush: onAxes, visualMap: {dimension: 1, max: 16}, series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]})),
    tooltip: interact({...values, brush: onAxes, tooltip: {}, series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]}), ...mouse(['mousemove', 300, 200]), ['frame', 16]),
    restore: interact({...values, brush: onAxes, toolbox: {feature: {restore: {}}}, series: [scatter()]},
        ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]}), ...act({type: 'restore'})),
    later: {
        steps: [
            ['setOption', {...still, ...values, series: [scatter()]}], ['frame', 16],
            ['setOption', {brush: onAxes}], ['frame', 16], ...brushTo({...rect, coordRange: [[10, 40], [3, 9]]})
        ]
    }
};
