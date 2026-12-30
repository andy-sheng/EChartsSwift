'use strict';
// The methods of a chart that are not about what it shows, and charts that are connected

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const bars = {...axes, legend: {}, series: [{type: 'bar', name: 'a', data: [1, 4, 2, 5, 3]}, {type: 'bar', name: 'b', data: [3, 1, 4, 1, 5]}]};
const pie = {legend: {}, series: [{type: 'pie', name: 'p', data: [{name: 'x', value: 1}, {name: 'y', value: 2}, {name: 'z', value: 3}]}]};
const other = {...axes, series: [{type: 'line', name: 'a', data: [5, 4, 3, 2, 1]}, {type: 'line', name: 'b', data: [2, 2, 3, 3, 2]}]};
const still = option => ['setOption', {animation: false, ...option}];
const steps = (...list) => ({steps: list});
const events = ['rendered'];
const frame = ['frame', 16];
const frames = [16, 300, 1500].map(ms => ['frame', ms]);
const visuals = (...types) => finder => types.map(type => ['convert', 'getVisual', finder, type]);
const look = visuals('color', 'opacity', 'symbol', 'symbolSize', 'liftZ');
const dispatch = (type, more, opt) => ['dispatchAction', {type, ...more}, opt];

/** Several charts next to each other, of which the first one is the one of the case */
const group = (options, ...list) => ({
    charts: options.slice(1).map((_, i) => ({width: 300 + i * 100, height: 200, left: 620 + i * 320, top: 30})),
    left: 10, top: 20,
    steps: [
        ...options.flatMap((option, i) => [['chart', i], ['group', 'group'], ...(option ? [still(option)] : [])]),
        ['chart', 0], ['connect', 'group'], frame, ...list, ['disconnect', 'group']
    ]
});

module.exports = {
    // ------------------------------------------------------------------ resize, setTheme, dispatchAction
    resizeAnimation: steps(
        ['setOption', bars], ...frames, ['resize', 400, 300, {animation: {duration: 500}}], ...frames,
        ['resize', 500, 300, {animation: {duration: 1000, easing: 'linear', delay: 100}}], ['frame', 16], ['frame', 500], ['frame', 1000]
    ),
    resizePie: steps(['setOption', pie], ...frames, ['resize', 300, 300, {animation: {duration: 400, easing: 'cubicOut'}}], ...frames),
    resizeSilent: {events, ...steps(
        still(bars), frame, ['resize', 400, 300, {silent: true}], frame, ['resize', 500, 300], frame, ['resize', 500, 300, {silent: false}], frame
    )},
    /** What `setOption` with `lazyUpdate` has not done yet is done by the next one, which is as silent. */
    resizeLazy: {events, ...steps(
        still(bars), frame, ['setOption', {series: [{data: [9, 9, 9, 9, 9]}]}, {lazyUpdate: true}], ['resize', 400, 300], frame,
        ['setOption', {series: [{data: [1, 2, 3, 4, 5]}]}, {lazyUpdate: true, silent: true}], ['resize', 500, 300], frame,
        ['setOption', {series: [{data: [5, 4, 3, 2, 1]}]}, {lazyUpdate: true, silent: true}], ['resize', 600, 300, {silent: false}], frame
    )},
    resizeBeforeOption: steps(['resize', 300, 200], still(bars), frame, ['convert', 'getWidth'], ['convert', 'getHeight'], frame),
    themeSilent: {events, ...steps(
        still(bars), frame, ['setTheme', 'dark', {silent: true}], frame, ['setTheme', 'default'], frame,
        ['setOption', {title: {text: 'a'}}, {lazyUpdate: true, silent: true}], ['setTheme', 'dark'], frame,
        ['setOption', {title: {text: 'b'}}, {lazyUpdate: true}], ['setTheme', 'default', {silent: true}], frame
    )},
    themeLazy: steps(
        ['setOption', bars], ...frames, ['setOption', {series: [{data: [9, 9, 9, 9, 9]}]}, {lazyUpdate: true}], ['setTheme', 'dark'], ...frames
    ),
    actionSilent: {events, ...steps(
        still(bars), frame, dispatch('legendUnSelect', {name: 'a'}, true), frame, dispatch('legendSelect', {name: 'a'}, {silent: true}), frame,
        dispatch('highlight', {seriesIndex: 0}, {silent: true}), frame, dispatch('downplay', {seriesIndex: 0}), frame,
        still({series: [{selectedMode: 'multiple'}]}), frame, dispatch('select', {seriesIndex: 0, dataIndex: 1}, {silent: true}), frame,
        dispatch('unselect', {seriesIndex: 0, dataIndex: 1}), frame
    )},
    /** The events of what is painted come before the end of the action. */
    actionFlush: {events, ...steps(
        still(bars), frame, dispatch('legendUnSelect', {name: 'a'}, {flush: true}), frame, dispatch('legendSelect', {name: 'a'}, {flush: false}), frame,
        dispatch('highlight', {seriesIndex: 0}, {flush: true, silent: true}), frame, dispatch('legendAllSelect', {}, false), frame
    )},
    actionLazy: {events, ...steps(
        still(bars), frame, ['setOption', {series: [{data: [9, 9, 9, 9, 9]}]}, {lazyUpdate: true, silent: true}],
        dispatch('legendUnSelect', {name: 'b'}), frame, dispatch('nobody', {name: 'b'}), frame
    )},
    actionBeforeOption: {events, ...steps(dispatch('legendUnSelect', {name: 'a'}), ['setTheme', 'dark'], still(bars), frame)},
    actionBatch: steps(
        still({...pie, series: [{...pie.series[0], selectedMode: 'multiple'}]}), frame,
        dispatch('select', {batch: [{seriesIndex: 0, dataIndex: 0}, {seriesIndex: 0, dataIndex: 2}]}), frame,
        dispatch('highlight', {batch: [{seriesIndex: 0, dataIndex: 1}, {seriesIndex: 0, name: 'z'}]}), frame,
        dispatch('legendUnSelect', {batch: [{name: 'x'}, {name: 'y'}]}), frame
    ),

    // ------------------------------------------------------------------ clear, loading, dispose
    clear: {events, ...steps(['setOption', bars], ...frames, ['clear'], ...frames, ['convert', 'getOption'], ['setOption', pie], ...frames)},
    clearWithTheme: {theme: 'dark', ...steps(still(bars), frame, ['clear'], frame, still({series: bars.series, ...axes}), frame)},
    loading: steps(
        ['showLoading'], ...frames, still(bars), frame, ['frame', 300], ['resize', 300, 200], ['frame', 16], ['frame', 1000], ['hideLoading'], frame,
        ['hideLoading'], frame
    ),
    loadingStyle: steps(
        still(bars), ['showLoading', {
            text: 'Moment', color: 'red', textColor: 'blue', maskColor: 'rgba(0,0,0,0.3)', zlevel: 2, spinnerRadius: 20, lineWidth: 2, fontSize: 20,
            fontWeight: 'bold', fontStyle: 'italic', fontFamily: 'serif'
        }], ['frame', 16], ['frame', 700],
        ['showLoading', 'default', {showSpinner: false, text: 'only a text'}], frame, ['showLoading', '', {text: ''}], frame,
        ['showLoading', null, {showSpinner: false, text: ''}], frame, ['showLoading', 'nobody'], frame
    ),
    dispose: steps(['setOption', bars], ['frame', 16], ['frame', 300], ['dispose'], ['frame', 16], ['convert', 'isDisposed']),

    // ------------------------------------------------------------------ getVisual
    getVisual: steps(
        still({
            legend: {}, dataset: {source: [['x', 1, 2], ['y', 3, 4], ['z', 5, 6]]}, xAxis: {type: 'category'}, yAxis: {},
            series: [
                {type: 'line', id: 'l', name: 'line', symbol: 'rect', symbolSize: 7, itemStyle: {color: 'red', opacity: 0.4}},
                {type: 'bar', id: 'b', name: 'bar', encode: {y: 2}, colorBy: 'data', z: 5},
                {type: 'scatter', id: 's', name: 'scatter', data: [[0, 1], {value: [1, 2], symbol: 'pin', symbolSize: [3, 4], itemStyle: {color: '#abc', opacity: 0.5}},
                    [2, 3]]}
            ]
        }), frame,
        ...look(null), ...look('series'), ...look({seriesIndex: 1}), ...look({seriesIndex: 1, dataIndex: 2}), ...look({seriesId: 's'}),
        ...look({seriesId: 's', dataIndex: 1}), ...look({seriesName: 'scatter', dataIndexInside: 1}), ...look({seriesName: 'line', dataIndex: 0}), frame,
        // More than there is, and nothing that there is
        ...look({seriesIndex: 2, dataIndex: 99}), ...look({seriesIndex: 0, dataIndex: 1, dataIndexInside: 2}), ...look({dataIndex: 1}), frame
    ),
    getVisualOfColors: steps(
        still({
            ...axes, visualMap: {min: 0, max: 5, inRange: {color: ['red', 'blue'], symbolSize: [5, 30], opacity: [0.2, 1], symbol: ['rect', 'circle']}},
            series: [{type: 'scatter', data: [1, 4, 2, 5, 3]}, {type: 'line', data: [1, 4, 2, 5, 3]}]
        }), frame,
        ...look({seriesIndex: 0}), ...look({seriesIndex: 0, dataIndex: 1}), ...look({seriesIndex: 0, dataIndex: 3}), ...look({seriesIndex: 1, dataIndex: 1}), frame
    ),
    getVisualZoomed: steps(
        still({...axes, dataZoom: [{type: 'inside', startValue: 1, endValue: 3}], series: [{type: 'bar', colorBy: 'data', data: [1, 4, 2, 5, 3]}]}), frame,
        ...look({dataIndex: 1}), ...look({dataIndexInside: 1}), ...look({dataIndex: 0}), frame
    ),
    getVisualOfPie: steps(
        still(pie), frame, ...look({dataIndex: 1}), dispatch('legendUnSelect', {name: 'x'}), ...look({dataIndex: 1}), ...look({dataIndex: 0}),
        dispatch('select', {dataIndex: 1}), ...look({dataIndex: 1}), frame
    ),

    // ------------------------------------------------------------------ connected charts
    connect: group([bars, other, pie],
        dispatch('legendUnSelect', {name: 'a'}), frame, dispatch('highlight', {seriesIndex: 1, dataIndex: 2}), frame,
        dispatch('downplay', {seriesIndex: 1}), frame, ['chart', 1], dispatch('legendSelect', {name: 'a'}), frame
    ),
    connectTooltip: group([{...bars, tooltip: {trigger: 'axis', renderMode: 'richText'}}, {...other, tooltip: {trigger: 'axis', renderMode: 'richText'}}],
        dispatch('showTip', {x: 200, y: 200}), frame, ['mouse', 'mousemove', 400, 200], ['timers', 100], ['frame', 300], ['mouse', 'mouseout', 0, 0], ['timers', 200], ['frame', 1000]
    ),
    connectDataZoom: group([{...bars, dataZoom: {}}, {...other, dataZoom: {type: 'inside'}}],
        dispatch('dataZoom', {start: 20, end: 60}), frame, ['chart', 1], dispatch('dataZoom', {startValue: 0, endValue: 1}), frame
    ),
    /** `escapeConnect` keeps an action in its chart. A chart without an option does nothing. */
    connectNot: group([bars, other, null],
        dispatch('legendUnSelect', {name: 'a', escapeConnect: true}), frame, ['chart', 1], ['group', 'elsewhere'],
        ['chart', 0], dispatch('legendSelect', {name: 'a'}), frame, ['chart', 1], ['group', 'group'], ['chart', 0], dispatch('legendUnSelect', {name: 'b'}), frame,
        ['disconnect', 'group'], dispatch('legendSelect', {name: 'b'}), frame, dispatch('legendUnSelect', {name: 'a'}, true), frame
    ),
    connectSilent: group([bars, other], dispatch('legendUnSelect', {name: 'a'}, true), frame, dispatch('highlight', {seriesIndex: 0}, {silent: true}), frame),
    /** The event for the other charts has the first item for each item of a batch, when the event for the user is another one. */
    connectBatch: group([
        {...pie, series: [{...pie.series[0], selectedMode: 'multiple'}]}, {...pie, series: [{...pie.series[0], selectedMode: 'multiple'}]}
    ],
        dispatch('select', {batch: [{seriesIndex: 0, dataIndex: 0}, {seriesIndex: 0, dataIndex: 2}]}), frame,
        dispatch('highlight', {batch: [{seriesIndex: 0, dataIndex: 1}, {seriesIndex: 0, dataIndex: 2}]}), frame,
        dispatch('legendUnSelect', {batch: [{name: 'x'}, {name: 'y'}]}), frame
    ),
    connectCharts: {
        charts: [{width: 300, height: 200}, {width: 300, height: 200}],
        ...steps(
            still(bars), ['chart', 1], still(other), ['chart', 2], ['group', 'own'], still(bars), ['connectCharts', [0, 1, 2]], ['chart', 0],
            dispatch('legendUnSelect', {name: 'a'}), frame, ['disconnect', 'own'], dispatch('legendSelect', {name: 'a'}), frame
        )
    },
    connectDisposed: group([bars, other, bars], ['chart', 1], ['dispose'], ['chart', 0], dispatch('legendUnSelect', {name: 'a'}), frame),

    // ------------------------------------------------------------------ saveAsImage of connected charts
    saveConnected: group(
        [{...bars, backgroundColor: '#abc', toolbox: {left: 15, top: 15, feature: {saveAsImage: {pixelRatio: 2}}}}, {...other, backgroundColor: 'red'}, pie],
        ...press(39, 40), frame, ['setOption', {toolbox: {feature: {saveAsImage: {connectedBackgroundColor: 'transparent', name: 'all', type: 'jpeg'}}}}],
        ['resize', 500, 300], ...press(39, 40), frame, ['disconnect', 'group'], ...press(39, 40), frame
    ),
    saveAlone: group([{...bars, toolbox: {left: 15, top: 15, feature: {saveAsImage: {connectedBackgroundColor: null}}}}], ...press(39, 40), frame)
};

function press(x, y) {
    return ['mousemove', 'mousedown', 'mouseup', 'click'].map(name => ['mouse', name, x, y]);
}
