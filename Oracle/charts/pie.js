'use strict';

const pie = (data, option) => ({type: 'pie', data, ...option});
const values = [1048, 735, 580, 484, 300].map((value, i) => ({value, name: ['Search', 'Direct', 'Email', 'Union', 'Video'][i]}));
const small = Array.from({length: 24}, (_, i) => ({value: i < 3 ? 100 : 1 + i % 4, name: 'item ' + i}));
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});

module.exports = {
    pieBasic: animated({series: [pie(values)]}),
    pieDonut: animated({series: [pie(values, {
        radius: ['40%', '70%'], padAngle: 5, itemStyle: {borderRadius: 10, borderColor: '#fff', borderWidth: 2},
        label: {show: false, position: 'center'}, emphasis: {label: {show: true, fontSize: 40, fontWeight: 'bold'}}
    })]}),
    pieRose: still({series: [
        pie(values, {roseType: 'area', radius: [20, 100], center: ['25%', '50%'], itemStyle: {borderRadius: 8}}),
        pie(values, {roseType: 'radius', radius: [20, 100], center: ['75%', '50%'], startAngle: 45, clockwise: false})
    ]}),
    pieLabels: still({series: [
        pie(values, {center: ['20%', '30%'], radius: 60, label: {position: 'inside', formatter: '{b}\n{d}%'}}),
        pie(values, {center: ['55%', '30%'], radius: 60, label: {alignTo: 'edge', edgeDistance: 10}, left: 200}),
        pie(values, {center: ['50%', '75%'], radius: 60, label: {alignTo: 'labelLine', rotate: true},
            labelLine: {length: 30, length2: 5, smooth: 0.3, lineStyle: {color: 'red', type: 'dashed'}}}),
        pie(values, {center: ['85%', '75%'], radius: [10, 40], label: {rotate: 'tangential', position: 'inner'}})
    ]}),
    pieManyLabels: still({series: [pie(small, {radius: '50%'})]}),
    pieManyLabelsNoAvoid: still({series: [pie(small, {
        radius: '50%', avoidLabelOverlap: false, minShowLabelAngle: 5, label: {overflow: 'truncate', width: 30}
    })]}),
    pieRich: still({series: [pie(values, {
        label: {
            formatter: '{a|{a}}{abg|}\n{hr|}\n  {b|{b}:}{c}  {per|{d}%}  ', backgroundColor: '#F6F8FC',
            borderColor: '#8C8D8E', borderWidth: 1, borderRadius: 4,
            rich: {
                a: {color: '#6E7079', lineHeight: 22, align: 'center'},
                hr: {borderColor: '#8C8D8E', width: '100%', borderWidth: 1, height: 0},
                b: {color: '#4C5058', fontSize: 14, fontWeight: 'bold', lineHeight: 33},
                per: {color: '#fff', backgroundColor: '#4C5058', padding: [3, 4], borderRadius: 4}
            }
        }
    })]}),
    pieAngles: still({series: [
        pie(values, {startAngle: 180, endAngle: 360, center: ['30%', '70%'], minAngle: 30}),
        pie(values, {startAngle: 90, endAngle: 30, center: ['70%', '40%'], radius: 80, percentPrecision: 0})
    ]}),
    pieEmpty: animated({series: [pie([])]}, {series: [pie([{value: 1, name: 'a'}])]}, {series: [pie([0, 0, 0])]},
        {series: [pie([0, 0], {stillShowZeroSum: false, showEmptyCircle: false})]}, {series: [pie([])]}),
    pieUpdate: animated({series: [pie(values)]}, {series: [{data: values.slice(1).reverse()}]},
        {series: [{data: [...values, {value: 900, name: 'New', selected: true}], animationTypeUpdate: 'expansion'}]},
        {series: [{radius: [30, 60], center: ['30%', '40%']}]}, {series: [{data: [5, NaN, null, '-', 3]}]}),
    pieScale: animated({series: [pie(values, {animationType: 'scale', animationEasing: 'elasticOut', animationDelay: i => i * 50})]}),
    pieSelected: animated({series: [pie(values.map((item, i) => ({...item, selected: i === 1})), {selectedMode: 'single'})]}),
    // The style of a line has an opacity of its own, so that it does not get the one of the item.
    pieLabelLineOpacity: still({series: [
        pie(values, {center: ['30%', '40%'], itemStyle: {opacity: 0.5, color: {image: 'a.png', repeat: 'repeat'}}}),
        pie(values.map((item, i) => ({...item, labelLine: {lineStyle: {opacity: i ? null : 0.3, width: i === 1 ? null : 2, color: i === 2 ? 'red' : null}}})),
            {center: ['70%', '60%'], itemStyle: {opacity: 0.5}})
    ]}),
    pieActions: {
        steps: [
            ['setOption', {animation: false, series: [pie(values, {name: 'a', selectedMode: 'single', selectedOffset: 20,
                emphasis: {scaleSize: 15, focus: 'self', itemStyle: {shadowBlur: 10, shadowColor: 'red'}}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 2}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'Email'}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'pieToggleSelect', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 400],
            ['resize', 300, 200], ['frame', 16]
        ]
    }
};
