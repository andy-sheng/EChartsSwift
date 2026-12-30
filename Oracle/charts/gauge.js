'use strict';

const gauge = (data, option) => ({type: 'gauge', data, ...option});
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});

module.exports = {
    gaugeBasic: animated({series: [gauge([{value: 50, name: 'SCORE'}])]}),
    gaugeColors: still({series: [gauge([{value: 70, name: 'km/h'}], {
        min: 0, max: 200, splitNumber: 10,
        axisLine: {lineStyle: {width: 6, color: [[0.3, '#67e0e3'], [0.7, '#37a2da'], [1, '#fd666d']]}},
        pointer: {itemStyle: {color: 'auto'}},
        axisTick: {distance: -30, length: 8, lineStyle: {color: '#fff', width: 2}},
        splitLine: {distance: -30, length: 30, lineStyle: {color: '#fff', width: 4}},
        axisLabel: {color: 'inherit', distance: 40, fontSize: 20},
        detail: {valueAnimation: true, formatter: '{value} km/h', color: 'inherit'}
    })]}),
    gaugeTicks: still({series: [
        gauge([25], {center: ['25%', '30%'], radius: '40%', startAngle: 180, endAngle: 0, splitNumber: 5,
            axisTick: {show: true, splitNumber: 2, distance: 4}, splitLine: {distance: 4},
            axisLabel: {formatter: value => 'v' + value, distance: 8}, detail: {show: false}, title: {show: false}}),
        gauge([25], {center: ['75%', '30%'], radius: '40%', clockwise: false, min: -50, max: 50,
            axisLabel: {rotate: 'tangential'}, axisLine: {roundCap: true, lineStyle: {width: 4}},
            detail: {show: false}}),
        gauge([3.6], {center: ['25%', '75%'], radius: '40%', min: 0, max: 7, splitNumber: 7,
            axisLabel: {rotate: 'radial', formatter: '{value}°'}, splitLine: {show: false}, axisTick: {show: false},
            detail: {formatter: value => value.toFixed(2)}}),
        gauge([88], {center: ['75%', '75%'], radius: '40%', startAngle: 90, endAngle: -270,
            axisLabel: {rotate: 45, distance: 20}, pointer: {show: false}, detail: {offsetCenter: [0, 0]}})
    ]}),
    gaugeProgress: still({series: [
        gauge([{value: 66, name: 'A'}], {center: ['25%', '50%'], radius: '45%',
            progress: {show: true, width: 12}, axisLine: {lineStyle: {width: 12}},
            anchor: {show: true, showAbove: true, size: 18, itemStyle: {borderWidth: 2, borderColor: '#5470c6'}},
            detail: {offsetCenter: [0, '60%']}}),
        gauge([{value: 40, name: 'B'}], {center: ['75%', '50%'], radius: '45%',
            progress: {show: true, roundCap: true, width: 10, clip: false}, axisLine: {roundCap: true, lineStyle: {width: 10}},
            pointer: {icon: 'triangle', length: '50%', width: 14, offsetCenter: [0, '-10%']},
            detail: {show: false}, title: {show: false}})
    ]}),
    gaugeMultiProgress: still({series: [gauge([
        {value: 20, name: 'Perfect', title: {offsetCenter: ['0%', '-30%']}, detail: {offsetCenter: ['0%', '-20%']}},
        {value: 40, name: 'Good', title: {offsetCenter: ['0%', '0%']}, detail: {offsetCenter: ['0%', '10%']}},
        {value: 60, name: 'Commonly', title: {offsetCenter: ['0%', '30%']}, detail: {offsetCenter: ['0%', '40%']}}
    ], {
        progress: {show: true, overlap: false, roundCap: true, clip: false, itemStyle: {borderWidth: 1, borderColor: '#464646'}},
        axisLine: {lineStyle: {width: 40}}, splitLine: {show: false}, axisTick: {show: false}, axisLabel: {show: false},
        pointer: {show: false}, detail: {width: 40, height: 14, fontSize: 14, color: 'auto',
            borderColor: 'auto', borderRadius: 20, borderWidth: 1, formatter: '{value}%'}
    })]}),
    gaugeOverlap: still({series: [gauge([
        {value: 80, name: 'one', detail: {offsetCenter: ['-40%', '80%']}},
        {value: 50, name: 'two', detail: {offsetCenter: ['0%', '80%']}},
        {value: 20, name: 'three', detail: {offsetCenter: ['40%', '80%']}}
    ], {
        progress: {show: true, overlap: true, width: 20}, axisLine: {lineStyle: {width: 20}},
        pointer: {icon: 'path://M2090.36389,615.30999 L2090.36389,615.30999 C2091.48372,615.30999 2092.40383,616.194028 2092.44859,617.312956 L2096.90698,728.755929 C2097.05155,732.369577 2094.2393,735.416212 2090.62566,735.56078 C2090.53845,735.564269 2090.45117,735.566014 2090.36389,735.566014 L2090.36389,735.566014 C2086.74736,735.566014 2083.81557,732.63423 2083.81557,729.017692 C2083.81557,728.930412 2083.81732,728.843132 2083.82081,728.755929 L2088.2792,617.312956 C2088.32396,616.194028 2089.24407,615.30999 2090.36389,615.30999 Z',
            length: '75%', width: 16, offsetCenter: [0, '5%']},
        title: {show: false}, detail: {width: 40, height: 14, fontSize: 14, color: '#fff', backgroundColor: 'auto',
            borderRadius: 3, formatter: '{value}%'}
    })]}),
    gaugeUpdate: animated(
        {series: [gauge([{value: 30, name: 'Rate'}], {progress: {show: true}, detail: {valueAnimation: true}})]},
        {series: [{data: [{value: 76.4, name: 'Rate'}]}]},
        {series: [{data: [{value: 12, name: 'Rate'}]}]}
    ),
    gaugeEmpty: animated({series: [gauge([])]}, {series: [gauge([NaN])]}, {series: [gauge([{value: 5}])]},
        {series: [gauge([])]}),
    gaugeActions: {
        steps: [
            ['setOption', {animation: false, series: [gauge([{value: 44, name: 'X'}], {
                progress: {show: true}, emphasis: {disabled: false},
                pointer: {itemStyle: {color: '#5470c6'}}})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 400],
            ['dispatchAction', {type: 'downplay', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 400],
            ['resize', 300, 200], ['frame', 16]
        ]
    },
    gaugeTooltip: {
        steps: [
            ['setOption', {animation: false, tooltip: {}, series: [gauge([{value: 44, name: 'X'}, {value: 70, name: 'Y'}], {name: 'Gauge'})]}],
            ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 1}], ['frame', 16], ['frame', 300],
            ['mouse', 'mousemove', 300, 200], ['frame', 16], ['frame', 300],
            ['setOption', {tooltip: {formatter: '{a} <br/>{b} : {c}%'}}], ['frame', 16],
            ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 0}], ['frame', 16], ['frame', 300]
        ]
    },
    // No ticks at all
    gaugeSplitNumberNaN: still({series: [gauge([30], {splitNumber: 'many'})]}),
    gaugeTickSplitNumberNaN: still({series: [gauge([30], {axisTick: {splitNumber: 'many'}})]}),
    /** Laid out in a cell of a matrix, and in one of a calendar */
    gaugeOnMatrix: {
        steps: [
            ['setOption', {
                animation: false, matrix: {x: {data: ['A', 'B']}, y: {data: ['u', 'v']}},
                series: [{...{type: 'gauge', data: [{value: 30, name: 'a'}]}, coordinateSystem: 'matrix', coordinateSystemUsage: 'box', coord: ['B', 'u']}]
            }],
            ['frame', 16], ['setOption', {series: [{coord: [['A', 'B'], 'v']}]}], ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    },
    gaugeOnCalendar: {
        steps: [
            ['setOption', {
                animation: false, calendar: {range: '2017-02', cellSize: 50, orient: 'vertical', left: 100, top: 60},
                series: [{...{type: 'gauge', data: [{value: 30, name: 'a'}]}, coordinateSystem: 'calendar', coordinateSystemUsage: 'box', coord: '2017-02-15'}]
            }],
            ['frame', 16], ['resize', 500, 300], ['frame', 16]
        ]
    }
};
