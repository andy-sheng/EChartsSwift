'use strict';

const indicator = [
    {name: 'Sales', max: 6500}, {name: 'Administration', max: 16000}, {name: 'IT', max: 30000},
    {name: 'Support', max: 38000}, {name: 'Development', max: 52000}, {name: 'Marketing', max: 25000}
];
const budget = {value: [4200, 3000, 20000, 35000, 50000, 18000], name: 'Allocated Budget'};
const spending = {value: [5000, 14000, 28000, 26000, 42000, 21000], name: 'Actual Spending'};
const radar = (data, option) => ({type: 'radar', data, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const letters = values => ({value: values, name: 'abc'});

module.exports = {
    radarBasic: animated({legend: {}, radar: {indicator}, series: [radar([budget, spending], {name: 'Budget vs spending'})]}),
    radarCircle: still({
        radar: {indicator, shape: 'circle', startAngle: 45, clockwise: true, splitNumber: 4, radius: ['10%', '70%'],
            axisName: {formatter: '【{value}】', color: '#428BD4', fontSize: 14},
            splitArea: {areaStyle: {color: ['#77EADF', '#26C3BE', '#64AFE9', '#428BD4'], shadowColor: 'rgba(0, 0, 0, 0.2)', shadowBlur: 10}},
            axisLine: {lineStyle: {color: 'rgba(211, 253, 250, 0.8)'}},
            splitLine: {lineStyle: {color: ['#f00', '#0f0'], width: 2, type: 'dashed'}}},
        series: [radar([{...budget, areaStyle: {color: '#fff', opacity: 0.4}}, spending], {emphasis: {lineStyle: {width: 4}}})]
    }),
    radarSplitColors: still({
        radar: [
            {indicator: indicator.slice(0, 4), center: ['25%', '50%'], radius: 90, splitArea: {areaStyle: {color: '#eee'}}},
            {indicator: indicator.slice(0, 5), center: ['75%', '50%'], radius: 90, splitLine: {show: false},
                splitArea: {areaStyle: {color: ['#eee', '#ddd', '#ccc']}}}
        ],
        series: [radar([budget]), radar([spending], {radarIndex: 1, symbol: 'none'})]
    }),
    radarTicks: still({
        radar: {indicator: [{name: 'a'}, {name: 'b', min: 10}, {text: 'c', color: 'red'}, {max: 5}, {name: 'e', min: -8}],
            axisTick: {show: true}, axisLabel: {show: true, showMaxLabel: false}, axisNameGap: 6, scale: true, radius: '75%'},
        series: [radar([letters([12, 30, 5, 3, -2]), letters([33, 80, 9, 4.5, -7])], {areaStyle: {}, label: {show: true}})]
    }),
    radarCallbacks: still({
        radar: {indicator, axisName: {formatter: (name, option) => name.toUpperCase() + ':' + option.name.length}},
        series: [radar([budget], {symbolSize: value => value[0] / 300, symbolRotate: 30,
            symbol: 'rect', label: {show: true, formatter: params => params.value + '!'}})]
    }),
    radarStyles: still({
        radar: {indicator, axisName: {show: false}},
        series: [radar([
            {...budget, symbol: 'emptyCircle', symbolSize: [12, 6], itemStyle: {color: '#c23531', borderColor: '#000', opacity: 0.6},
                lineStyle: {type: 'dotted', width: 4}, label: {show: true, position: 'right', color: 'inherit'}},
            {...spending, symbol: 'path://M0,0L10,0L5,10Z', areaStyle: {color: 'rgba(0,0,255,0.3)'}, emphasis: {areaStyle: {opacity: 1}}},
            {value: [1000, 1000, 1000, 1000, 1000, 1000], symbol: 'image://x.png'}
        ])]
    }),
    radarUpdate: animated(
        {radar: {indicator}, series: [radar([budget, spending])]},
        {series: [{data: [{...budget, value: [6000, 10000, 5000, 3000, 20000, 25000]}, spending, {value: [1, 2, 3, 4, 5, 6], name: 'New'}]}]},
        {series: [{data: [{...spending, areaStyle: {}}], symbolSize: 20}]},
        {radar: {indicator: indicator.slice(1), radius: '30%', center: [100, 100]}},
        {series: [{data: []}]}
    ),
    radarEmpty: animated({radar: {}, series: [radar([])]}, {radar: {indicator}, series: [radar([])]},
        {series: [radar([letters([1000, '-', null, NaN, undefined]), letters(['-', '-', '-', '-', '-', '-']), letters([500, 6000])])]}),
    radarManyValues: still({radar: {indicator: indicator.slice(0, 3)}, series: [radar([budget, [1, 2, 3], [3000, 9000, 9000, 1, 1]])]}),
    radarNoIndex: still({radar: {indicator}, series: [radar([budget], {radarIndex: 0}), {type: 'pie', radius: 20, data: [1, 2]}]}),
    radarLegacy: still({polar: {type: 'circle', indicator: [{text: 'a', max: 3}, {text: 'b', max: 4}, {text: 'c'}]},
        series: [radar([letters([1, 2, 3])], {polarIndex: 0, itemStyle: {normal: {areaStyle: {type: 'default'}}}})]}),
    radarNiceTicks: still({
        radar: {indicator: [{name: 'a'}, {name: 'b'}, {name: 'c'}, {name: 'd', max: 0.37}], axisLabel: {show: true}, splitNumber: 3,
            boundaryGap: ['10%', '20%']},
        series: [radar([[0.123, 987654, -30, 0.2], [0.456, 1234, -70, 0.1]])]
    }),
    radarLegend: {
        steps: [
            ['setOption', {animation: false, legend: {}, radar: {indicator}, series: [radar([budget, spending])]}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'Allocated Budget'}], ['frame', 16],
            ['dispatchAction', {type: 'legendToggleSelect', name: 'Allocated Budget'}], ['frame', 16]
        ]
    },
    radarTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {renderMode: 'richText'}, radar: {indicator}, series: [radar([budget, spending])]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 500],
            ['mouse', 'mousemove', 300, 130], ['frame', 16], ['frame', 500],
            ['dispatchAction', {type: 'hideTip'}], ['frame', 16], ['frame', 500]
        ]
    },
    radarTrigger: {
        steps: [
            ['setOption', {animation: false, radar: {indicator, triggerEvent: true, axisLabel: {show: true}},
                series: [radar([budget, spending], {areaStyle: {}})]}], ['frame', 16],
            ['mouse', 'mousemove', 300, 78], ['mouse', 'click', 300, 78], ['frame', 16],
            ['mouse', 'mousemove', 310, 190], ['mouse', 'click', 310, 190], ['frame', 16]
        ]
    },
    radarActions: {
        steps: [
            ['setOption', {animation: false, radar: {indicator}, series: [radar([budget, {...spending, areaStyle: {}}], {
                name: 'a', selectedMode: 'multiple', emphasis: {focus: 'self', lineStyle: {width: 5}, areaStyle: {color: 'red'}},
                select: {itemStyle: {color: 'green'}}, blur: {lineStyle: {opacity: 0.1}}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'select', seriesIndex: 0, name: 'Actual Spending'}], ['frame', 16], ['frame', 400],
            ['mouse', 'mousemove', 300, 190], ['frame', 16], ['frame', 400],
            ['resize', 300, 200], ['frame', 16]
        ]
    }
};
