'use strict';

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'];
const category = (data, option) => ({type: 'category', data, ...option});
const basic = {xAxis: category(days), yAxis: {}};
const values = {xAxis: {}, yAxis: {}};
const points = [[1, 10], [2, 30], [3, 20], [4, 45]];
const custom = (renderItem, data = points, option) => ({type: 'custom', renderItem, data, ...option});
const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 300, 700, 1500)])
});
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
/** What happens to elements whose option changes with the round of rendering */
const rounds = (...elements) => {
    const render = round => ({series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return elements[round](x, y, params, api);
    })]});
    return elements.map((_, round) => (round ? render(round) : {...values, ...render(round)}));
};
const mouse = (...points) => points.flatMap(([x, y]) => [['mouse', 'mousemove', x, y], ...frames(16, 400)]);

const errorBar = (params, api) => {
    const x = api.value(0);
    const high = api.coord([x, api.value(1)]);
    const low = api.coord([x, api.value(2)]);
    const half = api.size([1, 0])[0] * 0.1;
    const style = api.style({stroke: api.visual('color'), fill: undefined});
    const line = (x1, y1, x2, y2) => ({type: 'line', transition: ['shape'], shape: {x1, y1, x2, y2}, style});
    return {type: 'group', children: [
        line(high[0] - half, high[1], high[0] + half, high[1]),
        line(high[0], high[1], low[0], low[1]),
        line(low[0] - half, low[1], low[0] + half, low[1])
    ]};
};
const errors = shift => days.map((_, i) => [i, 40 + i * 7 + shift, 20 + i * 3 - shift]);

/** One element of each type */
const shapes = [
    (x, y) => ({type: 'circle', shape: {cx: x, cy: y, r: 20}, style: {fill: 'red', stroke: 'blue', lineWidth: 3}}),
    (x, y) => ({type: 'ellipse', shape: {cx: x, cy: y, rx: 20, ry: 10}, style: {fill: 'green'}}),
    (x, y) => ({type: 'sector', shape: {cx: x, cy: y, r0: 5, r: 25, startAngle: 1, endAngle: 5}, style: {fill: 'orange'}}),
    (x, y) => ({type: 'ring', shape: {cx: x, cy: y, r0: 15, r: 20}, style: {fill: 'purple', opacity: 0.5}}),
    (x, y) => ({type: 'polygon', shape: {points: [[x, y], [x + 20, y + 5], [x + 5, y + 25]], smooth: 0.3}, style: {fill: 'cyan'}}),
    (x, y) => ({type: 'polyline', shape: {points: [[x, y], [x + 20, y + 5], [x + 5, y + 25]]}, style: {stroke: 'brown', fill: 'none'}}),
    (x, y) => ({type: 'rect', shape: {x, y, width: 30, height: 20, r: [5, 0]}, style: {fill: 'pink', shadowBlur: 5, shadowColor: '#333'}}),
    (x, y) => ({type: 'line', shape: {x1: x, y1: y, x2: x + 30, y2: y - 20, percent: 0.5}, style: {lineWidth: 4, lineDash: [4, 2]}}),
    (x, y) => ({type: 'bezierCurve', shape: {x1: x, y1: y, x2: x + 30, y2: y, cpx1: x + 10, cpy1: y - 30}, style: {stroke: 'red'}}),
    (x, y) => ({type: 'arc', shape: {cx: x, cy: y, r: 18, startAngle: 0, endAngle: 2}, style: {stroke: 'navy', fill: 'transparent'}}),
    (x, y) => ({type: 'text', x, y, style: {text: 'text\nof two', fill: 'red', align: 'center', fontSize: 16}, rotation: 0.3}),
    (x, y) => ({type: 'image', style: {image: 'a.png', x, y, width: 30, height: 20, opacity: 0.7}}),
    (x, y) => ({type: 'path', shape: {pathData: 'M0,0 L10,0 L10,20 Z', x, y, width: 30, height: 30}, style: {fill: 'lime'}}),
    (x, y) => ({type: 'path', shape: {d: 'M0,0 L10,0 L10,20 Z', layout: 'cover', x, y, width: 30, height: 30}}),
    (x, y) => ({type: 'path', x, y, shape: {pathData: 'M0,0 L10,0 A 5 5 0 0 1 10,20 Z'}, scaleX: 2, scaleY: 1.5}),
    (x, y) => ({type: 'compoundPath', shape: {paths: [
        {type: 'rect', shape: {x, y, width: 10, height: 30}},
        {type: 'circle', shape: {cx: x + 20, cy: y, r: 6}},
        {type: 'path', shape: {pathData: `M${x},${y} l30,30 l-20,0 Z`}}
    ]}, style: {fill: 'gold', stroke: 'black'}}),
    (x, y) => ({type: 'group', x, y, scaleX: 1.5, children: [
        {type: 'circle', shape: {r: 10}},
        {type: 'group', rotation: 0.5, originX: 10, children: [{type: 'rect', shape: {width: 20, height: 8}, style: {fill: 'red'}}]}
    ]})
];
const shapeData = shapes.map((_, i) => [i % 6, Math.floor(i / 6), i]);

const dot = (x, y, more) => ({type: 'circle', x, y, shape: {r: 12}, style: {fill: 'steelblue'}, ...more});

module.exports = {
    // ------------------------------------------------------------ What `api` returns
    customErrorBar: animated(
        {...basic, legend: {}, series: [custom(errorBar, errors(0), {name: 'error', encode: {x: 0, y: [1, 2]}, itemStyle: {borderWidth: 2}})]},
        {series: [{data: errors(6)}]},
        {series: [{data: errors(3).slice(1, 4)}]}
    ),
    customApi: still({
        ...basic, tooltip: {}, textStyle: {fontFamily: 'Arial'}, color: ['#123456', '#654321'],
        dataset: {source: [['day', 'low', 'high', 'extra'], ['Mon', 1, 4, 7], ['Tue', 2, 5, 8], ['Fri', 3, 6, 9]]},
        series: [
            {type: 'bar', encode: {x: 'day', y: 'low'}},
            {type: 'custom', name: 'the custom', id: 'c', encode: {x: 'day', y: ['low', 'high'], tooltip: 'extra', itemName: 'day'},
                itemPayload: {a: 1, b: [2, 3]},
                renderItem(params, api) {
                    params.context.count = (params.context.count || 0) + 1;
                    const text = [
                        api.value(0), api.value('low'), api.value('high'), api.value(3, 0), api.value('nothing'), api.value(9), api.value(),
                        api.ordinalRawValue(0), api.ordinalRawValue('day'), api.ordinalRawValue('low'), api.ordinalRawValue('nothing'),
                        api.ordinalRawValue(3, 1), api.getWidth(), api.getHeight(), api.getDevicePixelRatio(), api.visual('color'),
                        api.visual('borderColor'), api.visual('symbol'), api.visual('symbolSize', 0), api.visual('legendIcon'),
                        api.visual('style'), api.currentSeriesIndices().join(), api.font({fontSize: 20, fontWeight: 'bold'}),
                        api.font({}), api.size([1, 2]).join(), api.size([1, 2], [3, 4]).join(), params.context.count
                    ];
                    api.barLayout({count: 2});
                    api.barLayout({count: 3, barGap: '10%', barCategoryGap: '30%', barMaxWidth: 10});
                    api.barLayout({count: 1, barWidth: 14});
                    const bar = api.barLayout({count: 2, barGap: '0%'})[1];
                    const [x, y] = api.coord([api.value(0), api.value(2)]);
                    const zero = api.coord([0, 0])[1];
                    return {type: 'rect', shape: {x: x + bar.offset, y, width: bar.width, height: zero - y},
                        textContent: {style: {text: text.length}}, style: {fill: api.visual('color')}};
                }}
        ]
    }),
    customApiOfItems: still({
        ...basic, series: [custom((params, api) => {
            api.style(null, 0);
            api.styleEmphasis({}, 1);
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return {type: 'rect', shape: {x: x - 10, y, width: 40, height: 40}, style: api.style(), styleEmphasis: api.styleEmphasis()};
        }, [
            [0, 10], {value: [1, 20], itemStyle: {color: 'red', borderColor: 'blue', borderWidth: 2, opacity: 0.6}},
            {value: [2, 30], label: {show: true, position: 'right', color: '#333'}},
            {value: [3, 10], label: {show: true, formatter: '{c}', rotate: 20, distance: 9, offset: [3, 4]}},
            {value: [4, 20], name: 'last', label: {show: true, formatter: p => 'f' + p.name + p.status, rich: {a: {color: 'red'}}, fontSize: 15},
                emphasis: {label: {show: true, formatter: 'E', position: 'left', color: 'green'}, itemStyle: {color: 'yellow'}}}
        ], {encode: {x: 0, y: 1}})]
    }),
    customStyleOfEC4: {steps: [
        ['setOption', {animation: false, ...basic, series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            const styles = [
                api.style({text: 'text', textFill: 'red', textPosition: 'top'}),
                api.style({text: 'in', fill: 'orange', stroke: 'red', textDistance: 3, textRotation: 0.3, textOffset: [4, 5]}),
                {text: 'plain', textBackgroundColor: 'yellow', textPadding: 5, textBorderColor: 'green', textBorderWidth: 2, textBorderRadius: 4,
                    textBoxShadowColor: 'gray', textBoxShadowBlur: 4, textBoxShadowOffsetX: 2, textBoxShadowOffsetY: 3, fontSize: 15,
                    fontWeight: 'bold', textStroke: 'white', textStrokeWidth: 3, textLineHeight: 30, textWidth: 60, textHeight: 40},
                {text: '{a|rich} text', rich: {a: {textFill: 'blue', textPadding: [2, 5], textBackgroundColor: '#eee', textAlign: 'right', textFont: '20px serif'}}, legacy: true},
                {text: 'not converted', legacy: false, fill: 'green'}
            ];
            return {type: 'rect', shape: {x: x - 25, y, width: 50, height: 40}, style: styles[params.dataIndex],
                styleEmphasis: params.dataIndex === 3 ? false : api.styleEmphasis({text: 'over', textFill: 'black', fill: 'white'})};
        }, days.map((_, i) => [i, 20 + i * 5]), {label: {show: true}})]}], ['frame', 16],
        ...mouse([135, 212], [225, 181], [315, 149], [405, 117], [495, 85], [10, 10])
    ]},
    customTextOfEC4: still({...basic, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        const styles = [
            {text: 'a', textFill: 'red', textStroke: 'blue', textStrokeWidth: 1, textAlign: 'center', textVerticalAlign: 'middle'},
            {text: 'b', fill: 'green', textFont: 'italic 20px serif'},
            {text: '{x|b}b', rich: {x: {textFill: 'red', textBorderColor: 'blue', textBorderWidth: 1, textPadding: 3}}},
            api.style({text: 'c', x: 5, y: 6}),
            {text: 'd', legacy: false, textFill: 'red', textAlign: 'center'}
        ];
        return {type: 'text', x, y, style: styles[params.dataIndex]};
    }, days.map((_, i) => [i, 20 + i * 5]))]}),
    customTextData: still({...values, series: [custom((params, api) => {
        api.ordinalRawValue(2);
        api.ordinalRawValue('text');
        return {type: 'text', x: api.coord([api.value(0), 1])[0], y: 100, style: {text: api.value('text') + api.value(2), fill: api.value(3)}};
    }, [[1, 10, 'one', '#f88'], [2, 30, 'two', 'red'], [3, 20, null, 'blue'], [4, 45, 'one', 5]], {dimensions: ['x', 'y', {name: 'text', type: 'ordinal'}]})]}),
    customVisualMap: still({
        ...basic, visualMap: {min: 0, max: 40, dimension: 1, inRange: {color: ['blue', 'red'], opacity: [0.3, 1], symbolSize: [5, 20]}},
        series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return {type: 'circle', shape: {cx: x, cy: y, r: api.visual('symbolSize') || 8}, style: {fill: api.visual('color'), opacity: 0.5}};
        }, [[0, 5], [1, 15], [2, 25], [3, 35], [4, 60]], {encode: {x: 0, y: 1}})]
    }),
    customLogAndTime: still({
        xAxis: {type: 'log'}, yAxis: {type: 'time'},
        series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            const size = api.size([api.value(0), 36e5 * 24], [api.value(0), api.value(1)]);
            return {type: 'rect', shape: {x, y, width: size[0], height: size[1]}, style: {fill: 'none', stroke: api.visual('color')}};
        }, [[1, '2020-01-01'], [10, '2020-01-03'], [200, '2020-01-06']])]
    }),
    customRegistered: {
        customSeries: {dots: (params, api) => ({type: 'circle', x: 50 + 100 * params.dataIndex, y: api.value(1), shape: {r: params.itemPayload.r}})},
        steps: still({series: [{type: 'custom', coordinateSystem: 'none', renderItem: 'dots', itemPayload: {r: 9}, data: points}]},
            {series: [{itemPayload: {r: 20}}]}).steps
    },

    // ------------------------------------------------------------ Coordinate systems
    customPolar: animated(
        {angleAxis: category(days), radiusAxis: {}, polar: {radius: ['10%', '70%']}, series: [custom((params, api) => {
            const {cx, cy} = params.coordSys;
            const [, , radius, angle] = api.coord([api.value(1), api.value(0)]);
            const size = api.size([0, 1], [api.value(1), api.value(0)]);
            const zero = api.coord([0, api.value(0)])[2];
            return {type: 'sector', transition: 'shape', shape: {
                cx, cy, r: radius, r0: zero, startAngle: -angle - size[1] / 3, endAngle: -angle + size[1] / 3
            }, style: {fill: api.visual('color')}};
        }, days.map((_, i) => [i, 10 + i * 4]), {coordinateSystem: 'polar', encode: {angle: 0, radius: 1}})]},
        {series: [{data: days.map((_, i) => [i, 25 - i * 4])}]}
    ),
    customPolarValues: still({angleAxis: {min: 0, max: 360}, radiusAxis: {inverse: true}, polar: {}, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        const [r] = api.size([2, 30]);
        return {type: 'circle', shape: {cx: x, cy: y, r}, style: {fill: 'none', stroke: 'red'}};
    }, [[1, 20], [5, 150], [8, 300]], {coordinateSystem: 'polar', clip: true})]}),
    customSingleAxis: animated(
        {singleAxis: {bottom: 60, height: 120}, series: [custom((params, api) => {
            const {y, height} = params.coordSys;
            const [x, middle] = api.coord(api.value(0));
            const width = api.size(3, api.value(0));
            return {type: 'group', children: [
                {type: 'rect', transition: 'shape', shape: {x: x - width / 2, y, width, height}, style: {fill: '#ddd'}},
                {type: 'circle', transition: 'shape', shape: {cx: x, cy: middle, r: api.value(1)}, style: {fill: api.visual('color')}}
            ]};
        }, [[2, 8], [9, 14], [17, 5]], {coordinateSystem: 'singleAxis'})]},
        {series: [{data: [[4, 12], [9, 6], [14, 10]]}]}
    ),
    customSingleAxisCategory: still({singleAxis: {...category(days), orient: 'vertical', left: 200, width: 100}, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0)]);
        const size = api.size([1], [api.value(0)]);
        return {type: 'rect', shape: {x: x - 30, y: y - size / 2, width: 60, height: size - 2}, style: {fill: 'orange'}};
    }, days.map((_, i) => [i, i]), {coordinateSystem: 'singleAxis'})]}),
    customCalendar: still({calendar: {range: '2020-02', cellSize: 40, left: 60, top: 60}, series: [custom((params, api) => {
        const [x, y] = api.coord(api.value(0));
        const {rect} = api.layout(api.value(0));
        return {type: 'group', children: [
            {type: 'rect', shape: {...rect}, style: {fill: 'none', stroke: 'blue'}},
            {type: 'text', x, y, style: {text: params.coordSys.cellWidth + api.value(1), align: 'center'}}
        ]};
    }, [['2020-02-01', 3], ['2020-02-15', 5], ['2020-02-29', 8], ['2020-03-05', 1]], {coordinateSystem: 'calendar'})]}),
    customMatrix: still({matrix: {x: {data: ['A', 'B', 'C']}, y: {data: ['u', 'v']}}, series: [custom((params, api) => {
        const at = [api.value(0), api.value(1)];
        const [cx, cy] = api.coord(at);
        const {rect} = api.layout(at, {clamp: 'body'});
        return {type: 'group', children: [
            {type: 'rect', shape: {x: rect.x, y: rect.y, width: rect.width, height: rect.height, r: 8}, style: {fill: '#eee'}},
            {type: 'circle', shape: {cx, cy, r: 5}}
        ]};
    }, [['A', 'u', 1], ['C', 'v', 2]], {coordinateSystem: 'matrix'})]}),
    customWithoutCoordinates: animated({series: [custom((params, api) => ({
        type: 'rect', x: 40 + params.dataIndex * 70, y: 60, shape: {width: 50, height: api.value(0)}, style: {fill: 'teal'}
    }), [40, 80, 120], {coordinateSystem: 'none'})]}),
    customClip: still(
        {xAxis: {min: 1.5, max: 3.5}, yAxis: {}, series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return dot(x, y, {shape: {r: 40}});
        }, points, {clip: true})]},
        {series: [{clip: false}]}
    ),
    customDataZoom: {steps: [
        ['setOption', {...basic, dataZoom: [{type: 'inside', startValue: 0, endValue: 3}], series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return {type: 'rect', shape: {x: x - 10, y, width: 20, height: params.coordSys.y + params.coordSys.height - y},
                style: {fill: params.actionType === 'dataZoom' ? 'red' : 'blue'}, transition: 'shape'};
        }, days.map((_, i) => [i, 10 + i * i]))]}], ...frames(16, 1200),
        ['dispatchAction', {type: 'dataZoom', startValue: 2, endValue: 4}], ...frames(16, 200, 1000),
        ['dispatchAction', {type: 'dataZoom', startValue: 0, endValue: 4}], ...frames(16, 200, 1000)
    ]},

    // ------------------------------------------------------------ Elements
    customShapes: animated({...values, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return shapes[api.value(2)](x, y);
    }, shapeData)]}),
    /** Every element becomes the next type */
    customOtherTypes: animated(...[0, 1, 2].map(round => ({...values, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return shapes[(api.value(2) + round * 5) % shapes.length](x, y);
    }, shapeData)]}))),
    /** Every shape moves */
    customShapeTransition: animated(...[0, 1].map(round => ({...values, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return {...shapes[api.value(2)](x + round * 20, y - round * 30), transition: ['x', 'y', 'shape', 'style']};
    }, shapeData)]}))),
    customAttributes: still({...values, series: [custom((params, api) => {
        const [x, y] = api.coord([api.value(0), api.value(1)]);
        return [
            dot(x, y, {position: [x, y - 20], scale: [2, 1], origin: [5, 5], silent: true}),
            dot(x, y, {invisible: true, name: 'hidden'}),
            dot(x, y, {ignore: true}),
            dot(x, y, {z2: 100, skewX: 0.3, anchorX: 4, anchorY: 8, rotation: 1, autoBatch: true})
        ][params.dataIndex];
    })]}),
    customNothing: animated(
        {...values, series: [custom((params, api) => params.dataIndex % 2 ? null : dot(...api.coord([api.value(0), api.value(1)])))]},
        {series: [custom((params, api) => params.dataIndex % 2 ? dot(...api.coord([api.value(0), api.value(1)])) : false)]},
        {series: [custom(() => {})]},
        {series: [custom((params, api) => dot(...api.coord([api.value(0), api.value(1)])), [])]}
    ),
    customTextContent: {steps: [
        ['setOption', {animation: false, ...values, series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return [
                {type: 'rect', shape: {x, y, width: 60, height: 40}, style: {fill: '#5470c6'}, textContent: {style: {text: 'inside'}}, textConfig: {position: 'inside'}},
                {type: 'rect', shape: {x, y, width: 60, height: 40}, textContent: {type: 'text', style: {text: 'top', fill: 'red'}, emphasis: {style: {fill: 'blue', fontSize: 20}}},
                    textConfig: {position: 'top', distance: 10, rotation: 0.2}, emphasis: {textConfig: {position: 'bottom'}, style: {fill: 'yellow'}, z2: 50}},
                {type: 'circle', shape: {cx: x, cy: y, r: 30}, textContent: {style: {text: 'only over'}, invisible: true, emphasis: {style: {fill: 'green'}}},
                    emphasis: {style: {fill: 'orange', lineWidth: 2, stroke: 'black'}}},
                {type: 'compoundPath', shape: {paths: [{type: 'circle', shape: {cx: x, cy: y, r: 20}}]}, style: {fill: 'pink'}, textContent: {style: {text: 'compound'}}}
            ][params.dataIndex];
        })]}], ['frame', 16], ...mouse([232, 289], [345, 187], [428, 218], [540, 90], [10, 10])
    ]},
    customTextContentUpdates: still(...rounds(
        (x, y) => dot(x, y, {textContent: {style: {text: 'first', fill: 'red'}}, textConfig: {position: 'right'}}),
        (x, y) => dot(x, y, {textContent: {style: {text: 'second'}}}),
        (x, y) => dot(x, y, {textContent: {x: 5, style: {fontSize: 20}}, textConfig: {position: 'left'}}),
        (x, y) => dot(x, y, {textContent: false}),
        (x, y) => dot(x, y, {textContent: null}),
        (x, y) => dot(x, y, {emphasis: {style: {text: 'of ec4'}}})
    )),
    customStates: {steps: [
        ['setOption', {...values, series: [custom((params, api) => {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return {type: 'group', focus: 'self', blurScope: 'global', children: [
                {type: 'circle', x, y, shape: {r: 20}, style: {fill: 'green'}, emphasis: {style: {fill: 'red'}, z2: 9},
                    blur: {style: {opacity: 0.3}}, select: {style: {stroke: 'black', lineWidth: 4}}},
                {type: 'rect', x, y, shape: {width: 40, height: 8}, styleEmphasis: {fill: 'yellow'}},
                {type: 'rect', x, y, shape: {width: 8, height: 40}, emphasis: {style: false}}
            ]};
        }, points, {selectedMode: 'multiple'}), {type: 'line', data: [[1, 40], [4, 5]]}]}], ...frames(16, 1200),
        ...mouse([190, 260], [350, 170], [317, 200], [10, 10]),
        ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: [1, 2]}], ...frames(16, 400),
        ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ...frames(16, 400),
        ['setOption', {series: [{data: points.slice(0, 3)}]}], ...frames(16, 400, 1000),
        ['dispatchAction', {type: 'downplay', seriesIndex: 0}], ...frames(16, 400)
    ]},
    customEmphasisDisabled: {steps: [
        ['setOption', {animation: false, ...values, series: [custom((params, api) => dot(...api.coord([api.value(0), api.value(1)]), {
            emphasisDisabled: params.dataIndex === 0, emphasis: {style: {fill: 'red'}}, focus: params.dataIndex === 1 ? 'series' : [0, 3]
        }), points), {type: 'scatter', data: [[2, 5], [3, 35]]}]}], ['frame', 16], ...mouse([202, 269], [315, 167], [428, 218], [10, 10])
    ]},
    customEvents: {
        queries: [['click', {element: 'inner'}], ['click', {element: 'outer'}], ['click', {seriesIndex: 0, element: 'other'}], ['mouseover', {element: 'outer'}]],
        steps: [
            ['setOption', {animation: false, ...values, tooltip: {}, series: [custom((params, api) => {
                const [x, y] = api.coord([api.value(0), api.value(1)]);
                return params.dataIndex === 3 ? dot(x, y, {name: 'other', info: 5, tooltipDisabled: true}) : {
                    type: 'group', name: 'outer', x, y, info: {of: 'group'}, children: [
                        {type: 'rect', name: 'inner', shape: {width: 30, height: 30}, info: {number: params.dataIndex}, style: {fill: 'red'}, textContent: {style: {text: 'in'}}},
                        {type: 'rect', shape: {x: -30, width: 30, height: 30}}
                    ]
                };
            }, points, {name: 'series'})]}], ['frame', 16],
            ...[[217, 284], [187, 284], [330, 182], [540, 90]].flatMap(([x, y]) => [
                ...['mousemove', 'mousedown', 'mouseup', 'click'].map(name => ['mouse', name, x, y]), ...frames(16, 300)
            ])
        ]
    },
    customTooltip: {steps: [
        ['setOption', {animation: false, tooltip: {trigger: 'item'}, xAxis: category(days), yAxis: {}, series: [
            custom((params, api) => dot(...api.coord([api.value(0), api.value(1)]), {shape: {r: 20}}),
                days.map((day, i) => ({name: day + '!', value: [i, 10 + i * 5, i * 1000]})),
                {name: 'custom', dimensions: ['day', 'height', 'other'], encode: {x: 0, y: 1, tooltip: [1, 2]}}),
            custom((params, api) => dot(...api.coord([api.value(0), api.value(1)]), {shape: {r: 5}}), [[0, 5], [1, 15]], {tooltip: {formatter: '{a} {b} {c}'}})
        ]}], ['frame', 16], ...mouse([135, 235], [315, 150], [135, 278], [10, 10]),
        ['setOption', {tooltip: {trigger: 'axis'}}], ['frame', 16], ...mouse([330, 200])
    ]},
    customGradient: animated(...rounds(...[0, 1].map(round => (x, y) => dot(x, y, {
        shape: {r: 30}, transition: ['style'], style: {
            fill: {type: 'linear', x: 0, y: 0, x2: 0, y2: 1, colorStops: [{offset: 0, color: round ? 'red' : 'blue'}, {offset: 1, color: 'white'}]}
        }
    })))),

    // ------------------------------------------------------------ Children
    customMergeByIndex: animated(...rounds(
        (x, y) => ({type: 'group', children: [dot(x, y), dot(x, y - 30), dot(x, y - 60)]}),
        (x, y) => ({type: 'group', children: [{x: x + 10}, null, {style: {fill: 'red'}}]}),
        (x, y) => ({type: 'group', children: [{}, {y}]}),
        () => ({type: 'group'}),
        () => ({type: 'group', children: []}),
        (x, y) => ({type: 'group', x: 10, children: [{type: 'rect', x, y, shape: {width: 10, height: 10}}, dot(x, y), dot(x + 20, y), dot(x + 40, y)]})
    )),
    customMergeByName: animated(...rounds(
        (x, y) => ({type: 'group', children: [dot(x, y, {name: 'a'}), dot(x, y - 30, {name: 'b'}), dot(x, y - 60)]}),
        (x, y) => ({type: 'group', $mergeChildren: 'byName', children: [dot(x + 30, y - 30, {name: 'b'}), dot(x + 30, y, {name: 'a'}), dot(x, y, {name: 'c'})]}),
        (x, y) => ({type: 'group', diffChildrenByName: true, children: [dot(x, y, {name: 'c'}), dot(x, y - 30)]}),
        () => ({type: 'group', $mergeChildren: 'byName'})
    )),
    customReplaceChildren: animated(...rounds(
        (x, y) => ({type: 'group', children: [dot(x, y), dot(x, y - 30)]}),
        (x, y) => ({type: 'group', $mergeChildren: false, children: [dot(x + 30, y)]}),
        () => ({type: 'group', $mergeChildren: false})
    )),
    customClipPath: animated(...rounds(
        (x, y) => dot(x, y, {shape: {r: 30}, clipPath: {type: 'rect', shape: {x: -30, y: -30, width: 30, height: 60}}}),
        (x, y) => dot(x, y, {clipPath: {type: 'rect', transition: ['shape'], shape: {width: 45}}}),
        (x, y) => dot(x, y, {clipPath: {type: 'circle', shape: {cx: 10, cy: 0, r: 20}, enterFrom: {scaleX: 0}}}),
        (x, y) => ({type: 'group', x, y, clipPath: {type: 'circle', shape: {r: 15}}, children: [dot(0, 0, {shape: {r: 30}})]}),
        (x, y) => ({type: 'group', x, y, clipPath: false})
    )),

    // ------------------------------------------------------------ Transitions
    customTransition: animated(...rounds(
        (x, y) => dot(x, y),
        (x, y) => dot(x + 40, y, {style: {fill: 'red', opacity: 0.5}, shape: {r: 30}}),
        (x, y) => dot(x, y - 40, {transition: 'y', style: {fill: 'green', transition: 'fill'}, shape: {r: 10, transition: ['r']}}),
        (x, y) => dot(x, y, {transition: [], style: {fill: 'red', opacity: 1}}),
        (x, y) => dot(x + 40, y, {transition: 'all', rotation: 1, scaleX: 2, style: {fill: 'blue', lineWidth: 3, stroke: 'red'}, shape: {cx: 5, r: 20}}),
        (x, y) => dot(x, y, {style: {transition: 'all', fill: 'yellow', lineWidth: 1}, shape: {transition: 'all', cx: 0, r: 12}})
    )),
    customTransitionStopped: {steps: rounds(
        (x, y) => dot(x, y, {enterFrom: {x: 0, style: {opacity: 0}}, style: {fill: 'red', enterFrom: {opacity: 0}}}),
        (x, y) => dot(x, y - 50, {style: {fill: 'red'}}),
        (x, y) => dot(x, y, {transition: ['x', 'y', 'style'], style: {fill: 'blue', opacity: 0.8}})
    ).flatMap(option => [['setOption', option], ...frames(16, 200, 100)]).concat(frames(500, 500, 1000))},
    customEnter: animated(...rounds(
        (x, y) => dot(x, y, {enterFrom: {x: 0, scaleX: 0, rotation: 3}, shape: {r: 20, enterFrom: {r: 0}}, style: {fill: 'red', enterFrom: {opacity: 0, fill: 'blue'}}}),
        (x, y) => ({type: 'group', enterFrom: {y: 100}, children: [dot(x, y, {enterFrom: {x: 0}}), {type: 'text', x, y, style: {text: 'new', enterFrom: {opacity: 0}}}]})
    )),
    customAnimationOption: animated(...rounds(
        (x, y, params) => dot(x, y, {enterFrom: {x: 0}, enterAnimation: {duration: 300 * (1 + params.dataIndex), delay: 100, easing: 'linear'}}),
        (x, y) => dot(x, y - 30, {updateAnimation: {duration: 600, easing: 'bounceOut'}}),
        (x, y) => dot(x, y, {updateAnimation: {delay: 500}})
    )),
    customAnimationOfSeries: animated({...values, series: [custom((params, api) => dot(...api.coord([api.value(0), api.value(1)]), {
        enterFrom: {y: 0}, style: {fill: 'red', enterFrom: {opacity: 0}}
    }), points, {animationDuration: i => 200 + i * 300, animationDelay: i => i * 100, animationEasing: 'elasticOut', animationDurationUpdate: 500})]},
    {series: [{data: points.map(([x, y]) => [x, 50 - y])}]}),
    customWithoutAnimation: still(...rounds(
        (x, y) => dot(x, y, {enterFrom: {x: 0}, enterAnimation: {duration: 300}, keyframeAnimation: {duration: 500, keyframes: [{percent: 1, x: 0}]}}),
        (x, y) => dot(x + 50, y)
    )),
    customDuring: animated(...rounds(
        (x, y) => ({type: 'polygon', x, y, enterFrom: {x: 0}, extra: {size: 30, enterFrom: {size: 0}}, style: {fill: 'red'}, during(api) {
            const size = api.getExtra('size');
            api.setShape('points', [[0, 0], [size, 0], [size, size * 2]]).setStyle('opacity', size / 30);
            api.setExtra('last', api.getTransform('x'));
        }}),
        (x, y) => ({type: 'polygon', x, y, transition: ['extra', 'x'], extra: {size: 10}, style: {fill: 'red'}, during(api) {
            const size = api.getExtra('size');
            api.setShape('points', [[0, 0], [size, 0], [size, size]]);
            api.setTransform('rotation', size / 20 + api.getStyle('strokePercent') + api.getShape('smooth'));
            api.setStyle('lineWidth', api.getExtra('last') / 100);
        }}),
        (x, y) => ({type: 'polygon', x, y, extra: {size: 40, transition: 'size'}, style: {fill: 'blue'}, during(api) {
            api.setShape('points', [[0, 0], [api.getExtra('size'), 0], [10, 50]]);
        }}),
        (x, y) => ({type: 'polygon', x: x + 20, y, extra: {size: 40}})
    )),
    /** The function stays the same, and another one takes over before the end */
    customDuringTwice: {steps: (during => rounds(
        (x, y) => dot(x, y, {enterFrom: {x: 0}, extra: {n: 1, enterFrom: {n: 0}}, during}),
        (x, y) => dot(x + 30, y, {during, extra: {n: 3, transition: 'all'}, transition: 'all'}),
        (x, y) => dot(x, y, {during: api => {
            api.setShape('r', 5 + api.getExtra('n') * 2);
        }})
    ))(api => {
        api.setShape('r', 5 + api.getExtra('n') * 10);
    }).flatMap(option => [['setOption', option], ...frames(16, 150, 100)]).concat(frames(500, 500, 1000))},
    customCompoundPath: animated(...rounds(...[0, 1, 2].map(round => (x, y) => ({
        type: 'compoundPath', transition: 'all', x: round * 10,
        shape: {paths: [{type: 'rect', shape: {x, y, width: 10 + round * 10, height: 30}}, {type: 'sector', shape: {cx: x + 20, cy: y, r: 10 + round * 5, startAngle: 0, endAngle: 2}}]},
        ...(round < 2 && {style: {fill: round ? 'red' : 'blue'}})
    })))),

    // ------------------------------------------------------------ Keyframes
    customKeyframes: {steps: rounds(
        (x, y) => dot(x, y, {keyframeAnimation: [
            {duration: 1000, loop: true, keyframes: [{percent: 0.5, easing: 'sinusoidalInOut', y: y - 40}, {percent: 1, easing: 'sinusoidalInOut', y}]},
            {duration: 800, delay: 100, keyframes: [{percent: 1, style: {fill: 'red', opacity: 0.2}, shape: {r: 30}}, {percent: 0.3, scaleX: 2, style: {fill: 'yellow'}}]}
        ]}),
        (x, y) => dot(x, y, {keyframeAnimation: {duration: 600, easing: 'linear', keyframes: [{percent: 0, scaleY: 0.5, rotation: 1}, {percent: 1, scaleY: 2, rotation: 0}]}}),
        (x, y) => dot(x + 20, y, {enterFrom: {x: 0}})
    ).flatMap(option => [['setOption', option], ...frames(16, 200, 300, 400, 300)]).concat(frames(1000))},
    customKeyframesOfText: {steps: rounds(
        (x, y) => ({type: 'text', x, y, style: {text: 'text', fontSize: 20, stroke: 'red', fill: 'none', lineDash: [0, 200], lineDashOffset: 0, lineWidth: 1},
            extra: {n: 1}, keyframeAnimation: {duration: 1000, keyframes: [
                {percent: 0.7, style: {fill: 'transparent', lineDashOffset: 200, lineDash: [200, 0]}, extra: {n: 5}}, {percent: 1, style: {fill: 'black'}}
            ]}}),
        (x, y) => ({type: 'group', x, y, keyframeAnimation: {loop: true, keyframes: [{percent: 1, rotation: 1}]}, children: [
            {type: 'image', style: {image: 'a.png', width: 20, height: 20}, keyframeAnimation: {duration: 400, keyframes: [{percent: 1, style: {width: 50, opacity: 0}}]}}
        ]})
    ).flatMap(option => [['setOption', option], ...frames(16, 200, 300, 400, 300)])},
    customKeyframesAndTransition: {steps: rounds(
        (x, y) => dot(x, y, {enterFrom: {x: 0, y: 0}, keyframeAnimation: {duration: 500, keyframes: [{percent: 1, x: x + 50}]}}),
        (x, y) => dot(x, y - 20, {transition: 'all', keyframeAnimation: {keyframes: [{percent: 0.5, y: 100}, {percent: 1, y: y - 20}]}})
    ).flatMap(option => [['setOption', option], ...frames(16, 200, 300, 400, 300, 1000)])}
};
