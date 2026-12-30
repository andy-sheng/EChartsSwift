'use strict';

const DAY = 86400000;
const pad = n => String(n).padStart(2, '0');
/** The days from `start` on, with a value for each of them */
const days = (start, count, step = 1) => Array.from({length: count}, (_, i) => {
    const date = new Date(Date.parse(start + 'T00:00:00Z') + i * step * DAY);
    const day = `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())}`;
    return [day, (i * 7919) % 1000];
});
const scatter = (data, option) => ({type: 'scatter', coordinateSystem: 'calendar', data, symbolSize: val => val[1] / 60, ...option});
const still = (option, ...more) => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...[16, 300, 700, 1500].map(ms => ['frame', ms])])
});
const convert = (method, finder, ...values) => values.map(value => ['convert', method, finder, value]);

module.exports = {
    calendarYear: animated({calendar: {range: 2017}, series: [scatter(days('2017-01-01', 60, 6))]}),
    calendarYearOfText: still({calendar: {range: '2016', cellSize: ['auto', 13], left: 30, right: 30}}),
    calendarSingleInArray: still({calendar: {range: ['2017'], cellSize: [10, 15]}}),
    calendarMonth: still({
        calendar: {range: '2017-02', orient: 'vertical', cellSize: [40, 40], dayLabel: {firstDay: 1, nameMap: 'ZH'},
            monthLabel: {nameMap: 'ZH', show: true}, yearLabel: {show: true}, left: 'center', top: 'middle'},
        series: [scatter(days('2017-01-29', 40), {symbolSize: 10, label: {show: true, formatter: '{c}'}})]
    }),
    calendarNamesInAnObject: still({calendar: {
        range: ['2020-02', '2020-03'], cellSize: 20, monthLabel: {nameMap: {1: 'two'}}, dayLabel: {nameMap: {0: 'su', 3: 'we'}}
    }}),
    calendarFirstDayBeyondTheWeek: still({calendar: {range: '2020-02', cellSize: 20, dayLabel: {firstDay: 9}}}),
    calendarMonthWithSlash: still({calendar: {range: '2017/3', cellSize: 30, dayLabel: {firstDay: 6}}}),
    calendarDay: still({calendar: {range: '2017-03-12', cellSize: 60, left: 200, top: 100},
        series: [scatter([['2017-03-12', 900], ['2017-03-13', 900], ['2017-03-11', 900]])]}),
    calendarRange: still({calendar: {range: ['2016-11-20', '2017-02-10'], left: 100, right: 20, top: 90, bottom: 40, cellSize: 'auto'}}),
    calendarRangeReversed: still(
        {calendar: {range: ['2017-02-10', '2016-11-20'], cellSize: 25}, series: [scatter(days('2016-11-25', 9, 7))]},
        ['setOption', {calendar: {cellSize: 20}}], ['frame', 16]
    ),
    /** The clock is set forward and back in the time zone of the test. */
    calendarDaylightSaving: still({
        calendar: [
            {range: ['2017-03-05', '2017-03-18'], cellSize: 40, top: 60},
            {range: ['2017-10-29', '2017-11-12'], cellSize: 40, left: 380, top: 60, orient: 'vertical'},
            {range: ['2017-03-01', '2017-11-30'], cellSize: 'auto', left: 60, right: 260, bottom: 10, height: 50, top: null}
        ],
        series: [0, 1, 2].map(calendarIndex => scatter([
            ['2017-03-12', 600], ['2017-03-12 02:30', 300], ['2017-03-13', 700], ['2017-11-05', 600], ['2017-11-05 01:30:00', 300],
            [1509865200000, 200], ['2017-11-06', 700]
        ], {calendarIndex}))
    }),
    calendarLabels: still({
        calendar: [{
            range: ['2017-01-15', '2017-04-20'], cellSize: 16, left: 90, top: 70,
            yearLabel: {position: 'top', formatter: '{start}|{end}|{nameMap}', margin: 40, color: '#c00', fontSize: 14},
            monthLabel: {position: 'end', align: 'left', formatter: '{yyyy}.{yy}.{MM}.{M} {nameMap}', margin: 4, fontSize: 9},
            dayLabel: {position: 'end', firstDay: 3, nameMap: ['a', 'b', 'c', 'd', 'e', 'f', 'g'], margin: '50%'}
        }, {
            range: ['2016-12-15', '2017-03-20'], cellSize: 16, left: 420, top: 70, orient: 'vertical',
            yearLabel: {position: 'right', formatter: params => params.start + ' to ' + params.end, silent: true},
            monthLabel: {position: 'end', formatter: params => params.nameMap + params.yy + params.M, nameMap: 'EN', silent: true},
            dayLabel: {position: 'end', nameMap: 'unknown', silent: true}
        }]
    }),
    calendarYearLabels: still({
        calendar: ['left', 'right', 'top', 'bottom'].flatMap((position, i) => ['horizontal', 'vertical'].map((orient, j) => ({
            range: ['2017-01', '2017-01-28'], cellSize: 12, left: 40 + i * 145, top: 50 + j * 190, orient,
            yearLabel: {position, margin: 25}, monthLabel: {align: 'left'}, dayLabel: {show: j === 0}
        })))
    }),
    calendarNames: still({calendar: {
        range: '2017-06', cellSize: 30, monthLabel: {nameMap: ['1', '2', '3', '4', '5', 'six']}, dayLabel: {nameMap: 'EN'}
    }}),
    calendarStyles: still({
        backgroundColor: '#404a59',
        calendar: {
            range: ['2017-01-10', '2017-05-10'], top: 80, left: 60, zlevel: 0, z: 5,
            splitLine: {show: true, lineStyle: {color: '#000', width: 4, type: 'solid'}},
            itemStyle: {color: '#323c48', borderWidth: 3, borderColor: '#111', shadowBlur: 2, shadowColor: '#fff'},
            yearLabel: {show: false}, monthLabel: {color: '#fff', backgroundColor: '#333', padding: 3}, dayLabel: {color: '#fff'}
        },
        series: [scatter(days('2017-01-10', 40, 3), {itemStyle: {color: '#ddb926'}})]
    }),
    calendarNothing: still({calendar: {range: '2017-05', splitLine: {show: false}, yearLabel: {show: false},
        monthLabel: {show: false}, dayLabel: {show: false}}}),
    calendarLayouts: {steps: [
        ['setOption', {animation: false, calendar: [
            {range: '2017-01', width: 200, height: 100},
            {range: '2017-01', left: '50%', right: '5%', top: 60, cellSize: [null, 18]},
            {range: '2017-01', right: 30, bottom: 20, left: null, top: null, cellSize: ['auto', 20], width: '40%'},
            {range: '2017-01', bottom: 20, top: 'auto', left: 60, cellSize: [20]}
        ]}], ['frame', 16],
        ['resize', 800, 500], ['frame', 16],
        ['setOption', {calendar: [{cellSize: 15}, {width: 100}, {left: 300, width: null}, {right: 200, cellSize: [30, 'auto'], height: 70}]}],
        ['frame', 16]
    ]},
    calendarUpdates: animated(
        {calendar: {range: '2017-02', cellSize: 40}, series: [scatter(days('2017-02-01', 28), {id: 'a'})]},
        {calendar: {range: '2017-03'}, series: [scatter(days('2017-03-01', 31), {id: 'a'})]},
        {calendar: {orient: 'vertical', cellSize: 30}},
        {calendar: {dayLabel: {firstDay: 2}, range: ['2017-02-20', '2017-03-10']}}
    ),
    calendarRemoved: {steps: [
        ['setOption', {animation: false, calendar: [{range: '2017-02'}, {range: '2017-02', left: 300}], title: {text: 'x'}}], ['frame', 16],
        ['setOption', {calendar: [{range: '2017-03'}]}, {replaceMerge: ['calendar']}], ['frame', 16],
        ['setOption', {title: {text: 'y'}}, {notMerge: true}], ['frame', 16]
    ]},
    calendarTheme: {theme: 'dark', ...still({calendar: {range: ['2017-01-01', '2017-03-31']}})},
    calendarEffectScatter: animated({
        calendar: {range: ['2017-02-01', '2017-04-30'], cellSize: 20},
        series: [
            scatter(days('2017-02-01', 30, 3), {itemStyle: {color: '#ddb926'}}),
            {type: 'effectScatter', coordinateSystem: 'calendar', data: days('2017-02-03', 6, 14), symbolSize: 12, showEffectOn: 'render',
                rippleEffect: {brushType: 'stroke'}, zlevel: 1}
        ]
    }),
    calendarVisualMapAndTooltip: still(
        {
            tooltip: {position: 'top', formatter: params => `${params.value[0]}: ${params.value[1]}`}, legend: {},
            visualMap: {min: 0, max: 1000, calculable: true, orient: 'horizontal', left: 'center', bottom: 10},
            calendar: {range: ['2017-02-01', '2017-04-30'], cellSize: 20, top: 100},
            series: [scatter(days('2017-02-01', 89), {name: 'values', symbolSize: 14, emphasis: {itemStyle: {borderColor: '#000', borderWidth: 2}}})]
        },
        ['mouse', 'mousemove', 90, 170], ['frame', 16], ['frame', 400], ['mouse', 'click', 90, 170], ['frame', 16],
        ['mouse', 'mousemove', 230, 110], ['frame', 16], ['frame', 400], ['mouse', 'mousemove', 500, 300], ['frame', 16], ['frame', 400]
    ),
    calendarDefaultTooltip: still(
        {
            tooltip: {}, calendar: {range: ['2017-02-01', '2017-03-10'], cellSize: 30, top: 100},
            series: [scatter(days('2017-02-01', 30), {name: 'values', symbolSize: 20})]
        },
        ['mouse', 'mousemove', 95, 205], ['frame', 16], ['frame', 400],
        ['dispatchAction', {type: 'showTip', seriesIndex: 0, dataIndex: 12}], ['frame', 16], ['frame', 400],
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 12}], ['frame', 16]
    ),
    calendarPie: animated({
        calendar: {range: '2017-02', orient: 'vertical', cellSize: [70, 60], left: 'center', yearLabel: {show: false}, top: 40,
            dayLabel: {margin: 10, firstDay: 1}},
        series: ['2017-02-03', '2017-02-14', '2017-02-27', '2017-03-04'].map((day, i) => ({
            type: 'pie', id: i + 'pie', center: day, radius: 25, coordinateSystem: 'calendar', label: {formatter: '{c}', position: 'inside'},
            data: [{name: 'work', value: 5 + i}, {name: 'play', value: 3}, {name: 'sleep', value: 8 - i}]
        }))
    }),
    calendarLines: animated({
        calendar: {range: ['2017-02-01', '2017-04-30'], cellSize: 24},
        series: [{type: 'lines', coordinateSystem: 'calendar', symbol: ['none', 'arrow'], lineStyle: {width: 2, curveness: 0.2},
            effect: {show: true, period: 3}, data: [
                {coords: [['2017-02-05'], ['2017-03-07']]}, {coords: [['2017-03-20'], ['2017-04-22']]}, {coords: [['2017-04-20'], ['2017-05-22']]}
            ]}]
    }),
    calendarHeatmap: animated(
        {
            visualMap: {type: 'piecewise', min: 0, max: 1000, orient: 'horizontal', left: 'center', top: 5},
            calendar: {range: ['2017-02-01', '2017-04-30'], cellSize: ['auto', 22], left: 60, right: 30, top: 80, itemStyle: {borderWidth: 3}},
            series: [{type: 'heatmap', coordinateSystem: 'calendar', data: days('2017-02-01', 50)}]
        },
        {series: [{data: days('2017-02-20', 30, 2)}], calendar: {itemStyle: {borderWidth: 0.5}}}
    ),
    calendarHeatmapStates: still(
        {
            tooltip: {}, visualMap: {min: 0, max: 1000, calculable: true, orient: 'vertical', left: 400, top: 60, inRange: {color: ['#fff', '#a00']}},
            calendar: {range: '2017-02', cellSize: [40, 30], orient: 'vertical', dayLabel: {firstDay: 1}},
            series: [{
                type: 'heatmap', coordinateSystem: 'calendar', data: [...days('2017-01-29', 33), ['2017-02-10', '-'], [null, 3]],
                itemStyle: {borderRadius: 6, borderColor: '#333', borderWidth: 1}, label: {show: true, formatter: params => params.value[1]},
                emphasis: {focus: 'self', itemStyle: {shadowBlur: 8, shadowColor: '#000'}}, blur: {itemStyle: {opacity: 0.2}},
                select: {itemStyle: {borderWidth: 4}}, selectedMode: 'multiple'
            }]
        },
        ['mouse', 'mousemove', 180, 110], ['frame', 16], ['frame', 400], ['mouse', 'click', 180, 110], ['frame', 16],
        ['mouse', 'mousemove', 500, 350], ['frame', 16], ['frame', 400],
        ['dispatchAction', {type: 'selectDataRange', selected: [200, 600]}], ['frame', 16]
    ),
    calendarDataset: still({
        calendar: {range: '2017-02', cellSize: 30},
        dataset: {source: [['size', 'when', 'what'], [500, '2017-02-03', 'x'], [800, '2017-02-10', 'y'], [200, '2017-02-20', 'z']]},
        series: [
            {type: 'scatter', coordinateSystem: 'calendar', encode: {time: 'when', value: 'size'}, label: {show: true, formatter: '{@what}'}},
            {type: 'scatter', coordinateSystem: 'calendar', encode: {time: 1, value: 0, tooltip: [2]}, symbol: 'rect'}
        ]
    }),
    calendarDates: still({
        calendar: {range: [new Date(2017, 1, 3), new Date(2017, 3, 5).getTime()], cellSize: 20},
        series: [scatter([[new Date(2017, 1, 10), 900], [new Date(2017, 2, 10, 23, 59).getTime(), 900], ['2017/3/20', 900], [null, 900], '-'])]
    }),
    /** Other components in the cell of a day */
    calendarBox: still({
        calendar: {range: '2017-02', cellSize: 80, orient: 'vertical', left: 20, top: 5, monthLabel: {show: false}, yearLabel: {show: false},
            dayLabel: {show: false}, itemStyle: {borderWidth: 4}},
        title: [
            {text: 'Feb 7', coordinateSystem: 'calendar', coord: '2017-02-07', left: 'center', top: 'middle', textStyle: {fontSize: 12}},
            {text: 'Feb 22', coordinateSystem: 'calendar', coord: ['2017-02-22'], right: 0, bottom: 0, textStyle: {fontSize: 12}}
        ],
        grid: [{coordinateSystem: 'calendar', coord: '2017-02-09', left: 4, right: 4, top: 4, bottom: 4},
            {coordinateSystem: 'calendar', coord: '2017-02-16', left: 15, right: 4, top: 4, bottom: 15}],
        xAxis: [0, 1].map(gridIndex => ({gridIndex, show: gridIndex === 1, type: 'category'})),
        yAxis: [0, 1].map(gridIndex => ({gridIndex, show: gridIndex === 1})),
        series: [
            {type: 'line', data: [3, 5, 2], symbol: 'none', xAxisIndex: 0, yAxisIndex: 0},
            {type: 'bar', data: [3, 5, 2], xAxisIndex: 1, yAxisIndex: 1}
        ]
    }),
    calendarConvert: still(
        {
            calendar: [
                {range: ['2017-01-10', '2017-04-20'], cellSize: 20},
                {range: ['2017-01-10', '2017-04-20'], cellSize: 15, orient: 'vertical', left: 450}
            ],
            series: [scatter([], {id: 'first'}), scatter([], {calendarIndex: 1})]
        },
        ...[{calendarIndex: 0}, {calendarIndex: 1}, {seriesIndex: 1}, {seriesId: 'first'}, 'calendar'].flatMap(finder => [
            ...convert('convertToPixel', finder, '2017-02-03', ['2017-02-05', 12], '2017-01-01', 1489294800000, null),
            ...convert('convertToLayout', finder, '2017-02-03', ['2017-04-20'], '2018-01-01'),
            ...convert('convertFromPixel', finder, [85, 125], [200, 100], [470, 200], [10, 10], [230, 195], [330, 65], [560, 300])
        ]),
        ['frame', 16]
    ),
    calendarContainPixel: still(
        {calendar: {range: '2017-02'}, series: [scatter([['2017-02-03', 900]])]},
        ...convert('containPixel', 'calendar', [90, 90], [500, 300]), ...convert('containPixel', 'series', [90, 90]), ['frame', 16]
    )
};
