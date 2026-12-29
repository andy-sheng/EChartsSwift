'use strict';

const funnel = (data, option) => ({type: 'funnel', data, ...option});
const values = [60, 40, 20, 80, 100].map((value, i) => ({value, name: ['Visit', 'Inquiry', 'Order', 'Click', 'Show'][i]}));
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});

module.exports = {
    funnelBasic: animated({series: [funnel(values)]}),
    funnelSort: still({series: [
        funnel(values, {sort: 'ascending', left: '5%', width: '20%', label: {position: 'inside'}}),
        funnel(values, {sort: 'none', left: '40%', width: '20%', label: {position: 'inside'}}),
        funnel(values, {sort: (a, b) => a - b, left: '75%', width: '20%', label: {position: 'inside'}})
    ]}),
    funnelAlign: still({series: [
        funnel(values, {funnelAlign: 'left', left: '5%', width: '20%', top: '10%', height: '35%'}),
        funnel(values, {funnelAlign: 'right', left: '40%', width: '20%', top: '10%', height: '35%'}),
        funnel(values, {orient: 'horizontal', funnelAlign: 'top', left: '5%', width: '40%', top: '55%', height: '35%'}),
        funnel(values, {orient: 'horizontal', funnelAlign: 'bottom', sort: 'ascending',
            left: '55%', width: '40%', top: '55%', height: '35%'})
    ]}),
    funnelSize: still({series: [
        funnel(values, {minSize: '20%', maxSize: '80%', gap: 4, left: '5%', width: '40%'}),
        funnel(values, {min: 0, max: 200, minSize: 10, maxSize: 150, left: '55%', width: '40%',
            label: {show: false}, labelLine: {show: false}})
    ]}),
    funnelLabels: still({series: [
        funnel(values, {label: {position: 'left'}, left: '15%', width: '20%', top: '5%', height: '25%'}),
        funnel(values, {label: {position: 'right', formatter: '{b}: {d}%'}, left: '45%', width: '20%', top: '5%', height: '25%'}),
        funnel(values, {label: {position: 'insideLeft'}, left: '5%', width: '20%', top: '40%', height: '25%'}),
        funnel(values, {label: {position: 'insideRight'}, left: '40%', width: '20%', top: '40%', height: '25%'}),
        funnel(values, {label: {position: 'leftTop'}, labelLine: {length: 12}, left: '75%', width: '20%', top: '40%', height: '25%'}),
        funnel(values, {label: {position: 'rightBottom'}, left: '5%', width: '20%', top: '75%', height: '20%'}),
        funnel(values, {orient: 'horizontal', label: {position: 'top'}, left: '40%', width: '25%', top: '75%', height: '20%'}),
        funnel(values, {orient: 'horizontal', label: {position: 'bottom'}, labelLine: {length: 15, lineStyle: {type: 'dashed'}},
            left: '72%', width: '25%', top: '75%', height: '20%'})
    ]}),
    funnelItemSize: still({series: [funnel([
        {value: 100, name: 'a', itemStyle: {width: '70%'}},
        {value: 80, name: 'b', itemStyle: {height: 50, opacity: 0.5}},
        {value: 60, name: 'c', itemStyle: {color: '#c23531', borderWidth: 3, borderColor: '#333'}},
        {value: 40, name: 'd', label: {position: 'inside', color: 'inherit', fontSize: 16}}
    ], {gap: 2})]}),
    funnelNested: still({series: [
        funnel(values, {name: 'Expected', left: '10%', width: '80%', label: {formatter: '{b} expected'},
            labelLine: {show: false}, itemStyle: {opacity: 0.7}}),
        funnel([30, 10, 5, 50, 80].map((value, i) => ({value, name: values[i].name})), {
            name: 'Actual', left: '10%', width: '80%', maxSize: '80%', z: 100,
            label: {position: 'inside', formatter: '{c}%', color: '#fff'},
            itemStyle: {opacity: 0.5, borderColor: '#fff', borderWidth: 2}
        })
    ]}),
    funnelLegend: {
        steps: [
            ['setOption', {animation: false, legend: {data: values.map(v => v.name)}, series: [funnel(values)]}],
            ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'Show'}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'Order'}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'Show'}], ['frame', 16]
        ]
    },
    funnelEmpty: animated({series: [funnel([])]}, {series: [funnel([{value: 1, name: 'a'}])]},
        {series: [funnel([0, 0, 0])]}, {series: [funnel([5, NaN, null, '-', 3])]}, {series: [funnel([])]}),
    funnelUpdate: animated({series: [funnel(values)]}, {series: [{data: values.slice(1).reverse()}]},
        {series: [{data: [...values, {value: 90, name: 'New'}], sort: 'ascending'}]},
        {series: [{orient: 'horizontal', width: '60%', height: '50%'}]}),
    funnelActions: {
        steps: [
            ['setOption', {animation: false, series: [funnel(values, {name: 'a', selectedMode: 'single',
                emphasis: {focus: 'self', label: {fontSize: 20}, itemStyle: {shadowBlur: 10, shadowColor: 'red'}}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'Order'}], ['frame', 16], ['frame', 400],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    funnelTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [funnel(values, {name: 'Funnel'})]}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 300, 100], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: '{a} <br/>{b} : {c}% {d}%'}}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 300]
        ]
    },
    /** Laid out in a cell of a matrix, and in one of a calendar */
    funnelOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'funnel', data: [{name: 'a', value: 20}, {name: 'b', value: 60}, {name: 'c', value: 100}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    funnelOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'funnel', data: [{name: 'a', value: 20}, {name: 'b', value: 60}, {name: 'c', value: 100}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    funnelLabelLineOpacity: {
        steps: [
            ['setOption', {animation: false, series: [{type: 'funnel', itemStyle: {opacity: 0.5}, label: {position: 'right'},
                data: [{name: 'a', value: 20}, {name: 'b', value: 60, labelLine: {lineStyle: {opacity: 0.3, color: 'red'}}}, {name: 'c', value: 100}]}]}],
            ['frame', 16]
        ]
    }
};
