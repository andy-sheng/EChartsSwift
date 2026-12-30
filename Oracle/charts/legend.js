'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const axes = {xAxis: {type: 'category', data: days}, yAxis: {type: 'value'}};
const series = (type, name, k, option) => ({type, name, data: days.map((_, i) => (i * k) % 7 + 1), ...option});
const three = [series('line', 'first', 3), series('bar', 'second', 5), series('line', 'third', 2, {symbol: 'emptyDiamond', lineStyle: {type: 'dashed'}})];
const many = Array.from({length: 20}, (_, i) => series('line', 'series ' + i, i));
const pieData = Array.from({length: 12}, (_, i) => ({value: 3 + i, name: 'item ' + i}));
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
const act = (option, ...actions) => ({
    steps: [['setOption', option], ['frame', 16], ['frame', 2000],
        ...actions.flatMap(action => [['dispatchAction', action], ['frame', 16], ['frame', 300], ['frame', 2000]])]
});

module.exports = {
    legendBasic: still({...axes, legend: {}, series: three}),
    legendStyles: still({
        ...axes,
        legend: {
            orient: 'vertical', left: 'right', top: 20, icon: 'circle', itemGap: 20, itemWidth: 30, itemHeight: 10, padding: [5, 10],
            backgroundColor: '#eee', borderColor: 'red', borderWidth: 2, borderRadius: 4, formatter: 'Legend {name}',
            itemStyle: {borderWidth: 2, borderColor: 'blue', opacity: 0.5}, textStyle: {fontSize: 20, color: 'green'}, symbolRotate: 45,
            data: ['first', {name: 'second', icon: 'triangle', itemStyle: {color: 'pink'}, textStyle: {color: 'red'}}, 'third']
        },
        series: three
    }),
    legendLines: still({
        ...axes,
        legend: {data: ['third', '', 'first', '\n', 'second', 'third', 'nothing'], align: 'right', left: 10, top: 'middle', width: 300,
            lineStyle: {width: 5, color: 'auto'}, formatter: name => name.toUpperCase()},
        series: three
    }),
    legendInherit: still({
        ...axes, legend: {icon: 'inherit', top: 0},
        series: [
            series('line', 'a', 1, {symbol: 'rect', symbolRotate: 30, itemStyle: {borderWidth: 3, borderColor: 'red'}, lineStyle: {width: 6}}),
            series('line', 'b', 2, {symbol: 'none', areaStyle: {}}),
            series('bar', 'c', 3, {itemStyle: {borderWidth: 2, borderColor: 'black'}})
        ]
    }),
    legendUnselected: still({
        ...axes, legend: [{selected: {second: false, first: false}}, {top: 0, data: ['third'], inactiveColor: 'red', selected: {third: true}}],
        series: three
    }),
    legendSelector: still({
        ...axes,
        legend: [
            {selector: true}, {orient: 'vertical', left: 0, selector: ['all', {type: 'inverse', title: 'not'}], selectorPosition: 'end'},
            {top: 0, selector: ['inverse'], selectorPosition: 'start', selectorLabel: {fontSize: 20}, selected: {first: false}}
        ],
        series: three
    }),
    legendPie: act(
        {legend: {top: '5%', left: 'center'}, series: [{type: 'pie', name: 'a', data: pieData, radius: ['20%', '50%']}]},
        {type: 'legendToggleSelect', name: 'item 3'}, {type: 'legendUnSelect', name: 'item 5'}, {type: 'legendSelect', name: 'item 3'},
        {type: 'legendInverseSelect'}, {type: 'legendAllSelect'}
    ),
    legendActions: act(
        {...axes, legend: [{}, {top: 0, data: ['first', 'second']}], series: three, animationDurationUpdate: 200},
        {type: 'legendToggleSelect', name: 'first'}, {type: 'legendToggleSelect', name: 'second', legendIndex: 1},
        {type: 'legendInverseSelect'}, {type: 'legendAllSelect'}, {type: 'legendUnSelect', name: 'third'}
    ),
    legendSingle: act(
        {...axes, legend: {selectedMode: 'single'}, series: three},
        {type: 'legendToggleSelect', name: 'third'}, {type: 'legendUnSelect', name: 'third'}
    ),
    legendMerge: {
        steps: [
            ['setOption', {animation: false, ...axes, legend: {left: 10, selector: true}, series: three}], ['frame', 16],
            ['setOption', {legend: {right: 10, selected: {first: false}}}], ['frame', 16],
            ['setOption', {legend: {selector: ['all'], data: ['third', 'first']}}], ['frame', 16],
            ['setOption', {legend: {show: false}}], ['frame', 16],
            ['setOption', {legend: {show: true, top: 0}}], ['frame', 16],
            ['resize', 200, 300], ['frame', 16]
        ]
    },
    legendMouse: {
        steps: [
            ['setOption', {animation: false, ...axes, legend: {left: 0, top: 0, triggerEvent: true}, series: three}], ['frame', 16],
            ['mouse', 'mousemove', 20, 12], ['frame', 16], ['frame', 400],
            ['mouse', 'click', 20, 12], ['frame', 16], ['frame', 400],
            ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 400]
        ]
    },
    legendScroll: act(
        {...axes, legend: {type: 'scroll', top: 0}, series: many, animation: true},
        {type: 'legendScroll', scrollDataIndex: 7}, {type: 'legendScroll', scrollDataIndex: 19}, {type: 'legendScroll', scrollDataIndex: 0},
        {type: 'legendScroll', scrollDataIndex: 99}
    ),
    legendScrollVertical: act(
        {legend: {type: 'scroll', orient: 'vertical', right: 10, top: 20, bottom: 20, height: 100, pageButtonPosition: 'start',
            pageFormatter: p => p.current + ' of ' + p.total, pageIconSize: [10, 20], selector: true},
        series: [{type: 'pie', data: pieData, center: ['40%', '50%']}]},
        {type: 'legendScroll', scrollDataIndex: 5}, {type: 'legendInverseSelect'}
    ),
    legendScrollMouse: {
        steps: [
            ['setOption', {animation: false, ...axes, legend: {type: 'scroll', top: 0, left: 0, width: 200}, series: many}], ['frame', 16],
            ['mouse', 'mousemove', 190, 12], ['frame', 16], ['mouse', 'click', 190, 12], ['frame', 16], ['frame', 1000],
            ['mouse', 'click', 190, 12], ['frame', 16], ['frame', 1000], ['resize', 2000, 300], ['frame', 16]
        ]
    },
    // The pointer leaves an item after the legend has been built again, but before the next frame.
    legendLeaveAfterUpdate: {
        steps: [
            ['setOption', {animation: false, ...axes, legend: {top: 0, left: 0}, series: three}], ['frame', 16],
            ['mouse', 'mousemove', 20, 12], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'nobody'}], ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 400]
        ]
    },
    // Only the string is a name of the data.
    legendNumbers: still({
        legend: {data: [2012, 2013, '2014']}, series: [{type: 'pie', data: [2012, 2013, 2014].map(name => ({name, value: 5}))}]
    }),
    legendNumbersOfSeries: still({...axes, legend: {data: [2012, '2013']}, series: [series('line', 2012, 3), series('bar', 2013, 5)]}),
    legendScrollFits: still({...axes, legend: {type: 'scroll', selector: [{type: 'all', title: 'everything'}]}, series: three})
};
