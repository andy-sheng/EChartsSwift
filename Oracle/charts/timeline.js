'use strict';

const years = ['2002-01-01', '2003-01-01', '2004-01-01', '2005-01-01', '2006-01-01', '2007-01-01'];
const names = ['A', 'B', 'C', 'D', 'E'];
const values = [[5, 20, 36, 10], [15, 25, 6, 30], [30, 2, 16, 20], [8, 18, 28, 38], [40, 30, 20, 10], [1, 2, 3, 4]];

/** A chart whose data depends on the timeline */
const chart = (timeline, more) => ({
    baseOption: {
        timeline, xAxis: {type: 'category', data: ['a', 'b', 'c', 'd']}, yAxis: {}, series: [{type: 'bar'}], ...more
    },
    options: values.map((data, i) => ({title: {text: 'Title ' + i}, series: [{data}]}))
});

const still = (...options) => ({
    steps: options.flatMap(option => [
        ['setOption', option.baseOption ? {...option, baseOption: {animation: false, ...option.baseOption}} : {animation: false, ...option}], ['frame', 16]
    ])
});

/** Only the timeline, each option in an empty chart */
const alone = (...timelines) => ({
    steps: timelines.flatMap(timeline => [['setOption', {animation: false, timeline}, {notMerge: true}], ['frame', 16]])
});

const change = currentIndex => [['dispatchAction', {type: 'timelineChange', currentIndex}], ['frame', 16], ['frame', 150], ['frame', 2000]];

module.exports = {
    timelineCategory: still(chart({axisType: 'category', data: names})),
    timelineTime: still(chart({data: years}), {baseOption: {timeline: {currentIndex: 2}}}),
    timelineValue: still(chart({axisType: 'value', data: [1, 3, 8, 20, 21]})),
    timelineTypes: alone(
        {type: 'number', data: [1, 2, 5]}, {type: 'time', data: years}, {axisType: 'category', data: [2001, 2002, {value: 2003}, 'x', null]},
        {axisType: 'category', data: []}, {data: []}, {axisType: 'value', data: [5]}, {axisType: 'category', data: ['one']},
        {axisType: 'time', data: ['2020-01-01', '2020-01-15', '2020-02-01', '2020-03-05']}, {axisType: 'value', data: [0, 30, 45]}
    ),
    timelinePlaces: alone(
        {axisType: 'category', data: names, left: 0, right: 0, top: 0}, {axisType: 'category', data: names, left: 50, width: 300, bottom: 20, height: 60, padding: [5, 30]},
        {axisType: 'category', data: names, orient: 'vertical', left: 10, top: 20, bottom: 20, width: 50, height: null},
        {axisType: 'category', data: names, orient: 'vertical', inverse: true, right: 0, left: null, top: 20, bottom: 20, width: 80, height: null},
        {axisType: 'category', data: names, inverse: true}, {axisType: 'category', data: names, show: false}
    ),
    timelineLabels: alone(
        ...['auto', 'top', 'bottom', 'left', 15, -20].map(position => ({axisType: 'category', data: names, label: {position}})),
        ...['auto', 'left', 'right', 25, -5].map(position => ({axisType: 'category', data: names, orient: 'vertical', left: 100, top: 20, bottom: 20, width: 80, height: null, label: {position}})),
        {axisType: 'category', data: names, label: {rotate: 30, align: 'right', verticalAlign: 'middle', color: 'red', fontSize: 16, formatter: '{value}!'}},
        {axisType: 'category', data: names, label: {formatter: (value, index) => index + ':' + value, interval: 1}},
        {axisType: 'category', data: Array.from({length: 40}, (_, i) => 'long name ' + i)}, {axisType: 'category', data: names, label: {show: false}},
        {data: years, label: {formatter: s => 'y' + new Date(s).getFullYear()}}, {axisType: 'category', data: years, label: {formatter: s => new Date(s).getFullYear()}}, {data: years, label: {formatter: '{yyyy}/{MM}'}},
        {axisType: 'category', data: names, label: {interval: index => index % 2 === 0}}
    ),
    timelineControls: alone(
        ...['left', 'right', 'top', 'bottom', 'none'].map(controlPosition => ({axisType: 'category', data: names, controlPosition})),
        {axisType: 'category', data: names, controlStyle: {position: 'right', itemSize: 40, itemGap: 5, playBtnSize: '50%', nextBtnSize: 10, prevBtnSize: '80%', color: 'red', borderColor: 'blue', borderWidth: 1}},
        {axisType: 'category', data: names, controlStyle: {showNextBtn: false}}, {axisType: 'category', data: names, controlStyle: {showPlayBtn: false, showPrevBtn: false}},
        {axisType: 'category', data: names, controlStyle: {show: false}}, {axisType: 'category', data: names, controlStyle: {playIcon: 'path://M0,0L10,5L0,10Z', nextIcon: 'image://x.png'}},
        {axisType: 'category', data: names, orient: 'vertical', autoPlay: true, left: 20, top: 10, bottom: 10, width: 50, height: null}
    ),
    timelineStyles: alone(
        {axisType: 'category', symbol: 'diamond', symbolSize: [20, 10], symbolRotate: 45, symbolOffset: [0, 5], lineStyle: {color: 'red', width: 5, type: 'dashed'}, itemStyle: {color: 'green', borderColor: 'black', borderWidth: 2, opacity: 0.5},
            checkpointStyle: {symbol: 'pin', symbolSize: 40, color: 'blue', borderWidth: 1, symbolOffset: [0, '-50%']}, progress: {lineStyle: {color: 'purple', width: 9}, itemStyle: {color: 'yellow'}, label: {color: 'orange'}},
            currentIndex: 2, data: names},
        {axisType: 'category', currentIndex: 1, data: ['A', {value: 'B', symbol: 'rect', symbolSize: 20, tooltip: {formatter: 'B!'}, itemStyle: {color: 'red'}, checkpointStyle: {color: 'black', symbol: 'triangle', symbolSize: 30}}, {value: 'C', label: {color: 'blue', fontSize: 20}}, {value: 'D', symbol: 'none'}]},
        {axisType: 'category', lineStyle: {show: false}, currentIndex: 3, data: names}
    ),
    timelineThemes: {theme: 'dark', ...still(chart({axisType: 'category', data: names, currentIndex: 2}))},
    timelineOld: alone(
        {axisType: 'category', data: [{name: 'x'}, {name: 'y', itemStyle: {normal: {color: 'red'}, emphasis: {color: 'blue', label: {show: true}}}}], label: {normal: {color: 'green'}, emphasis: {color: 'red'}, fontSize: 18}},
        {axisType: 'category', data: names, label: {color: 'red'}, itemStyle: {emphasis: {label: {color: 'blue'}}}, controlPosition: 'none', controlStyle: {normal: {color: 'red'}, emphasis: {color: 'green'}}}
    ),
    timelineOnRoot: still({timeline: {axisType: 'category', data: names}, ...{baseOption: chart({}).baseOption, options: chart({}).options}, baseOption: {xAxis: {data: ['a', 'b']}, yAxis: {}, series: [{type: 'bar'}]}}),
    timelineWithoutBase: still({timeline: {axisType: 'category', data: names}, xAxis: {data: ['a', 'b']}, yAxis: {}, series: [{type: 'bar', data: [1, 2]}], options: [{series: [{data: [3, 4]}]}]}),
    timelineSets: {
        steps: [
            ['setOption', chart({axisType: 'category', data: names})], ['frame', 16], ['frame', 2000],
            ['setOption', {options: values.map(data => ({series: [{data: data.map(v => v * 2)}]}))}], ['frame', 16], ['frame', 2000],
            ...change(3),
            ['setOption', {baseOption: {timeline: {currentIndex: 1, data: ['V', 'W', 'X']}}}], ['frame', 16], ['frame', 2000],
            ['resize', 400, 300], ['frame', 16], ['frame', 2000]
        ]
    },

    timelineChange: {
        steps: [
            ['setOption', chart({axisType: 'category', data: names, loop: false})], ['frame', 16], ['frame', 2000],
            ...change(1), ...change(4), ...change(99), ...change(-5), ['dispatchAction', {type: 'timelineChange'}], ['frame', 16]
        ]
    },
    timelineLoops: {
        steps: [['setOption', chart({axisType: 'category', data: names, checkpointStyle: {animation: false}})], ['frame', 16], ['frame', 2000], ...change(7), ...change(-1)]
    },
    timelineReplaces: {
        steps: [
            ['setOption', {
                baseOption: {timeline: {axisType: 'category', data: ['one', 'two'], replaceMerge: 'series'}, xAxis: {data: ['a', 'b']}, yAxis: {}},
                options: [{series: [{type: 'bar', data: [1, 2]}, {type: 'line', data: [2, 3]}]}, {series: [{type: 'line', data: [4, 1]}]}]
            }], ['frame', 16], ['frame', 2000], ...change(1), ...change(0)
        ]
    },
    timelinePlays: {
        steps: [
            ['setOption', chart({axisType: 'category', data: names.slice(0, 3), autoPlay: true, playInterval: 1000, loop: false})], ['frame', 16],
            ['timers', 1000], ['frame', 16], ['frame', 400], ['timers', 1000], ['frame', 16], ['timers', 1000], ['frame', 16], ['timers', 1000], ['frame', 16],
            ['dispatchAction', {type: 'timelinePlayChange', playState: true}], ['frame', 16], ['timers', 1000], ['frame', 16],
            ['dispatchAction', {type: 'timelinePlayChange', playState: false}], ['frame', 16], ['timers', 3000], ['frame', 16]
        ]
    },
    timelineRewinds: {
        steps: [
            ['setOption', chart({axisType: 'category', data: names, autoPlay: true, rewind: true, playInterval: 500})], ['frame', 16],
            ['timers', 500], ['frame', 16], ['timers', 500], ['frame', 16], ['frame', 1000]
        ]
    },
    timelineClicks: {
        // The controls and the ticks: find their places in the list of a frame.
        script(run, instance) {
            const zr = instance.getZr();
            const click = (x, y) => {
                run.mouse('mousemove', x, y);
                run.frame(16);
                run.frame(400);
                run.mouse('mousedown', x, y);
                run.mouse('mouseup', x, y);
                run.mouse('click', x, y);
                run.frame(16);
                run.frame(1500);
            };
            const center = el => {
                const rect = el.getBoundingRect().clone();
                rect.applyTransform(el.getComputedTransform());
                return [Math.round(rect.x + rect.width / 2), Math.round(rect.y + rect.height / 2)];
            };
            run.setOption(chart({axisType: 'category', data: names, tooltip: {formatter: '{b}: {c}'}}, {tooltip: {}}));
            run.frame(16);
            run.frame(2000);
            const list = zr.storage.getDisplayList(true).filter(el => el.z === 4 && !el.silent);
            const places = list.map(center);
            const known = new Set();
            for (const [x, y] of places) {
                if (!known.has(x + ',' + y)) {
                    known.add(x + ',' + y);
                    click(x, y);
                }
            }
            run.mouse('mousemove', 5, 5);
            run.frame(500);
        }
    },
    timelineDrags: {
        script(run, instance) {
            run.setOption(chart({axisType: 'category', data: names}));
            run.frame(16);
            run.frame(2000);
            const pointer = instance.getZr().storage.getDisplayList(true).find(el => el.draggable && el.z === 4);
            const [x, y] = [pointer.transform[4], pointer.transform[5]].map(Math.round);
            run.mouse('mousemove', x, y);
            run.mouse('mousedown', x, y);
            for (const dx of [10, 60, 150, 90, 1000]) {
                run.mouse('mousemove', x + dx, y + 3);
                run.frame(16);
            }
            run.mouse('mousemove', x + 130, y);
            run.mouse('mouseup', x + 130, y);
            run.frame(16);
            run.frame(1500);
        }
    },
    timelineDragsLazily: {
        script(run, instance) {
            run.setOption(chart({axisType: 'value', data: [1, 3, 8, 20], realtime: false, orient: 'vertical', left: 20, top: 20, bottom: 20, width: 60, height: null, inverse: true}));
            run.frame(16);
            run.frame(2000);
            const pointer = instance.getZr().storage.getDisplayList(true).find(el => el.draggable && el.z === 4);
            const [x, y] = [pointer.transform[4], pointer.transform[5]].map(Math.round);
            run.mouse('mousemove', x, y);
            run.mouse('mousedown', x, y);
            for (const dy of [-10, 60, 150, -100]) {
                run.mouse('mousemove', x, y + dy);
                run.frame(16);
            }
            run.mouse('mouseup', x, y - 100);
            run.frame(16);
            run.frame(1500);
        }
    },

    // Media queries
    media: {
        steps: [
            ['setOption', {
                baseOption: {animation: false, title: {text: 'base'}, series: [{type: 'pie', data: [1, 2, 3], radius: 50}]},
                media: [
                    {query: {maxWidth: 400}, option: {title: {text: 'small'}, series: [{center: ['50%', '30%']}]}},
                    {query: {minWidth: 401, maxAspectRatio: 1}, option: {title: {text: 'tall', left: 'right'}}},
                    {query: {minHeight: 500}, option: {series: [{radius: 90}]}},
                    {option: {title: {text: 'default', left: 0}, series: [{center: ['50%', '50%'], radius: 50}]}}
                ]
            }], ['frame', 16],
            ['resize', 380, 400], ['frame', 16], ['resize', 500, 550], ['frame', 16], ['resize', 700, 300], ['frame', 16], ['resize', 390, 600], ['frame', 16],
            ['setOption', {media: [{query: {minWidth: 100}, option: {title: {text: 'new'}}}]}], ['frame', 16], ['resize', 50, 50], ['frame', 16]
        ]
    },
    mediaWithTimeline: {
        steps: [
            ['setOption', {...chart({axisType: 'category', data: names}, {animation: false}), media: [{query: {maxWidth: 400}, option: {timeline: {left: 0, right: 0}, xAxis: {data: ['w', 'x', 'y', 'z']}}}, {option: {timeline: {left: '20%', right: '20%'}}}]}], ['frame', 16],
            ['resize', 350, 300], ['frame', 16], ...change(2), ['resize', 600, 300], ['frame', 16]
        ]
    }
};
