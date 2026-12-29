'use strict';
/*
 * The search for the best rotation and the best first point of a shape compares sums that are equal for a symmetric shape,
 * for a line, and for a part that grows from a point. Then the last bit of a sine decides, which is not the same in every
 * library. So the shapes here have no symmetry where they are morphed, except in rectangles, whose sides are not equal.
 */

const {feature, collection, registerMap} = require('../maps');

const frames = (...times) => times.map(ms => ['frame', ms]);
/** The first option without its animation, and then the transitions to the other options, which are at their end at last */
const transitions = (first, ...options) => [
    ['setOption', {animationDuration: 0, ...first}], ...frames(16),
    ...options.flatMap(option => [['setOption', option], ...frames(16, 180, 200, 600)])
];
const between = (first, ...options) => ({steps: transitions(first, ...options)});
/** The same with options that replace each other */
const replacing = (first, ...options) => ({
    steps: transitions(first, ...options).map(([step, option, opts], i) =>
        (step === 'setOption' && i ? [step, option, {notMerge: true}] : [step, option, opts]).filter(v => v !== undefined))
});

const people = [
    ['Ann', 41, 'Engineer', 314], ['Ben', 20, 'Teacher', 351], ['Cleo', 52, 'Musician', 287], ['Dan', 37, 'Teacher', 219],
    ['Eva', 25, 'Engineer', 253], ['Finn', 19, 'Teacher', 164], ['Gil', 71, 'Engineer', 131]
];
const dataset = {dimensions: ['name', 'age', 'profession', 'score'], source: people};
const axes = {xAxis: {type: 'category'}, yAxis: {}};
const hidden = {xAxis: {show: false}, yAxis: {show: false}};
const shown = {xAxis: {show: true}, yAxis: {show: true}};
const main = (type, option) => ({
    id: 'main', type, encode: {x: 'name', y: 'score', itemName: 'name', value: 'score'}, universalTransition: true, ...option
});
const values = {xAxis: {}, yAxis: {}};
const on = option => ({enabled: true, ...option});

/** A chart with groups, the one with the items of a group, and the one with all items */
const groups = ['animals', 'fruits', 'cars'];
const items = {animals: [4, 7, 2], fruits: [8, 3], cars: [5, 6, 9, 2]};
const overview = option => ({
    xAxis: {type: 'category', data: groups}, yAxis: {}, animationDurationUpdate: 500,
    series: {
        type: 'bar', id: 'sales', universalTransition: on({divideShape: 'clone'}),
        data: groups.map((groupId, i) => ({value: [15, 11, 22][i], groupId})), ...option
    }
});
const detail = (dataGroupId, option) => ({
    xAxis: {type: 'category', data: items[dataGroupId].map((_, i) => `${dataGroupId} ${i}`)}, yAxis: {},
    series: {
        type: 'bar', id: 'sales', dataGroupId, data: items[dataGroupId], universalTransition: on({divideShape: 'clone'}), ...option
    }
});

const points = groups.flatMap((group, g) => items[group].map((value, i) => [g * 7 + i * 2.3 + 1, value * (1 + g * 0.3), group]));
const scatter = option => ({
    ...values,
    series: {
        type: 'scatter', id: 'group', data: points, dimensions: ['x', 'y', 'group'], encode: {x: 0, y: 1, itemGroupId: 2},
        symbolSize: 17, universalTransition: on(), ...option
    }
});
const means = option => ({
    xAxis: {type: 'category', data: groups}, yAxis: {},
    series: {
        type: 'bar', id: 'group', data: groups.map((groupId, i) => ({value: 3 + i * 2, groupId})), universalTransition: on(),
        encode: {x: 0, y: 1}, dimensions: [], ...option
    }
});

const tree = [
    {name: 'A', value: 10, children: [{name: 'A1', value: 4}, {name: 'A2', value: 6, itemStyle: {color: 'orange'}}]},
    {name: 'B', value: 7, children: [{name: 'B1', value: 5, children: [{name: 'B11', value: 2}, {name: 'B12', value: 3}]},
        {name: 'B2', value: 2}]},
    {name: 'C', value: 5}
];

/** Regular shapes with nothing that makes two rotations or orders equal */
const shapes = {
    kite: (x, y) => ({type: 'polygon', shape: {points: [[x, y - 20], [x + 13, y], [x + 4, y + 31], [x - 22, y + 3]]}}),
    rect: (x, y) => ({type: 'rect', shape: {x: x - 10, y: y - 17, width: 21, height: 33}}),
    flag: (x, y) => ({type: 'path', shape: {pathData: 'M0,0 L30,4 L22,15 L33,28 L1,22 Z'}, x, y}),
    circle: (x, y) => ({type: 'circle', shape: {cx: x, cy: y, r: 14}}),
    sector: (x, y) => ({type: 'sector', shape: {cx: x, cy: y, r0: 6, r: 25, startAngle: 0.4, endAngle: 2.7}})
};
const custom = (draw, data, option) => ({
    ...values,
    series: {
        type: 'custom', id: 'custom', data, universalTransition: on(),
        renderItem(params, api) {
            const [x, y] = api.coord([api.value(0), api.value(1)]);
            return draw(x, y, api, params.dataIndexInside);
        },
        ...option
    }
});
const spots = [[1, 12], [2.2, 30], [3.7, 21], [4.4, 44]];
const filled = (shape, fill, more) => ({...shape, style: {fill, ...(more && more.style)}, ...(more && {...more, style: {fill, ...more.style}})});

module.exports = {
    // One to one, with the same ids, between the types of series
    barToPie: between({dataset, ...axes, series: main('bar')}, {...hidden, series: main('pie')}, {...shown, series: main('bar')}),
    pieToScatter: between({dataset, ...axes, ...hidden, series: main('pie')},
        {...shown, series: main('scatter', {symbolSize: 30, symbol: 'diamond'})}, {...hidden, series: main('pie')}),
    lineToBar: between({dataset, ...axes, series: main('line', {symbol: 'triangle', symbolSize: [21, 13]})},
        {series: main('bar')}, {series: main('line', {symbol: 'triangle', symbolSize: [21, 13]})}),
    funnel: between({dataset, ...axes, series: main('bar')}, {...hidden, series: main('funnel')}, {...shown, series: main('bar')}),
    sorted: between({
        dataset: [dataset, {transform: {type: 'sort', config: {dimension: 'score', order: 'asc'}}}],
        ...axes, series: main('bar')
    }, {series: main('scatter', {datasetIndex: 1, symbolSize: [12, 25], symbol: 'rect'})}, {series: main('bar')}),
    heatmapToScatter: (() => {
        const data = [[0, 0, 3], [0, 1, 7], [1, 0, 5], [1, 2, 9], [2, 1, 1], [2, 2, 6]];
        const series = option => ({series: {id: 'cards', data, label: {show: true}, universalTransition: true, ...option}});
        const pin = 'path://M10,0 L25,8 L18,30 L4,27 L0,9 Z';
        return between({
            xAxis: {type: 'category', data: ['a', 'b', 'c']}, yAxis: {type: 'category', data: ['x', 'y', 'z']},
            visualMap: {min: 0, max: 10}, ...series({type: 'heatmap'})
        }, series({type: 'scatter', symbol: pin, symbolSize: 33}), series({type: 'heatmap'}));
    })(),
    treemapToSunburst: between({series: {type: 'treemap', id: 'tree', data: tree, universalTransition: true, breadcrumb: {show: false}}},
        {series: {type: 'sunburst', id: 'tree', data: tree, universalTransition: true, radius: ['15%', '80%']}},
        {series: {type: 'treemap', id: 'tree', data: tree, universalTransition: true}}),
    // The elements of the old view are in a group with a transform
    mapToBar: (() => {
        const names = ['north', 'east', 'south'];
        const regions = collection(...names.map((name, i) => feature(name, 'Polygon',
            [[[i * 9, 20], [i * 9 + 7, 21 + i], [i * 9 + 5, 28], [i * 9 + 1, 25 - i]]])));
        const map = option => ({series: {type: 'map', id: 'regions', map: 'regions', universalTransition: true,
            data: names.map((name, i) => ({name, value: i * 3 + 2})), ...option}});
        const bar = {xAxis: {type: 'category'}, yAxis: {}, series: {type: 'bar', id: 'regions', universalTransition: true,
            data: names.map((name, i) => ({name, value: [name, i * 3 + 2]}))}};
        return {steps: [registerMap('regions', regions), ...replacing(map({zoom: 0.8, roam: true}), bar, map()).steps]};
    })(),
    graphToScatter: replacing({
        series: {type: 'graph', id: 'g', layout: 'circular', symbolSize: 24, symbol: 'pin', universalTransition: true, zoom: 0.7,
            data: ['a', 'b', 'c', 'd'].map(name => ({name, value: 3})), links: [{source: 'a', target: 'b'}, {source: 'c', target: 'a'}]}
    }, {
        ...values, series: {type: 'scatter', id: 'g', universalTransition: true, symbol: 'arrow',
            data: spots.map((value, i) => ({name: 'abcd'[i], value}))}
    }),
    // (Only the end of the transition, because the whiskers are lines.)
    candlestickToBoxplot: (() => {
        const rows = [[20, 34, 10, 38], [40, 35, 30, 50], [31, 38, 33, 44], [38, 15, 5, 42]];
        const base = {animationDuration: 0, xAxis: {type: 'category', data: ['a', 'b', 'c', 'd']}, yAxis: {}};
        return {steps: [
            ['setOption', {...base, series: {type: 'candlestick', id: 'ohlc', data: rows, universalTransition: true}}], ...frames(16),
            ['setOption', {...base, series: {type: 'boxplot', id: 'ohlc', universalTransition: true,
                data: rows.map(([a, b, low, high]) => [low, Math.min(a, b), (a + b) / 2, Math.max(a, b), high])}}, {notMerge: true}],
            ...frames(1000)
        ]};
    })(),
    polarBars: between({polar: {}, angleAxis: {type: 'category'}, radiusAxis: {}, dataset,
        series: main('bar', {coordinateSystem: 'polar', encode: {angle: 'name', radius: 'score', itemName: 'name'}})},
    {...axes, series: main('bar', {coordinateSystem: 'cartesian2d'})}),

    // Not morphed, because the elements stay: only their styles
    sameElements: between({dataset, ...axes, series: main('bar', {itemStyle: {color: 'red', borderWidth: 1}})},
        {series: main('bar', {itemStyle: {color: 'blue', borderColor: 'green', borderWidth: 5, opacity: 0.4}})},
        {series: main('bar', {itemStyle: {color: 'yellow', opacity: 1}})}),
    sameSectors: between({dataset, series: main('pie')}, {series: main('pie', {itemStyle: {opacity: 0.3, borderWidth: 3}})}),

    // Groups: one to many, many to one, many to many
    drilldown: between(overview(), detail('cars'), overview()),
    drilldownReplaced: replacing(overview(), detail('animals'), overview(), detail('fruits')),
    drilldownSplit: between(overview({universalTransition: on({divideShape: 'split'})}),
        detail('cars', {universalTransition: on({divideShape: 'split'})}),
        overview({universalTransition: on({divideShape: 'split'})})),
    aggregate: replacing(scatter(), means(), scatter()),
    aggregateClone: replacing(scatter({universalTransition: on({divideShape: 'clone'})}),
        means({universalTransition: on({divideShape: 'clone'}), itemStyle: {opacity: 0.6}}),
        scatter({universalTransition: on({divideShape: 'clone'})})),
    aggregateDelay: replacing(scatter(),
        means({universalTransition: on({delay: (index, count) => index / count * 300})}),
        scatter({universalTransition: on({delay: (index, count) => (count - index) * 25})})),
    aggregateDelayUpdate: replacing(scatter(),
        means({animationDelayUpdate: index => index * 60, animationDurationUpdate: index => 200 + index * 100,
            animationEasingUpdate: 'linear'}),
        scatter({animationDelayUpdate: index => index * 20, animationEasingUpdate: 'bounceOut'})),
    // The delay of a transition without a result
    delayUndefined: between({dataset, ...axes, series: main('bar')}, {...hidden,
        series: main('pie', {animationDelayUpdate: 70, universalTransition: on({delay: index => (index % 2 ? undefined : index * 30)})})}),
    manyToMany: replacing(scatter(), scatter({type: 'custom', data: points.slice(2).reverse(),
        renderItem: (params, api) => filled(shapes.kite(...api.coord([api.value(0), api.value(1)])), api.visual('color'))})),
    // The same with ids that are found again
    manyToManyIds: (() => {
        const data = shift => points.map(([x, y, groupId], i) => ({id: `p${i}`, value: [x + shift, y], groupId})).filter(({id}, i) => i !== shift);
        return replacing(scatter({data: data(0)}), scatter({data: data(3), symbol: 'pin', symbolSize: 28}));
    })(),
    encodeOrdinal: (() => {
        const rows = [['one', 'big', 5], ['two', 'big', 8], ['three', 'small', 3], ['four', 'small', 4], ['five', 'small', 2]];
        const own = option => ({id: 'enc', universalTransition: true, ...option});
        return replacing({
            xAxis: {type: 'category'}, yAxis: {}, dataset: {dimensions: ['name', {name: 'size', type: 'ordinal'}, 'n'], source: rows},
            series: own({type: 'bar', encode: {x: 'name', y: 'n', itemGroupId: 'size'}})
        }, {
            xAxis: {type: 'category'}, yAxis: {}, dataset: {source: [['size', 'n'], ['small', 9], ['big', 13]]},
            series: own({type: 'bar', encode: {x: 'size', y: 'n', itemGroupId: 'size'}})
        });
    })(),
    // `childGroupId`: down two levels, and up again
    multiLevel: (() => {
        const level = (data, more) => ({
            xAxis: {type: 'category'}, yAxis: {}, dataset: {dimensions: ['x', 'y', 'groupId', 'childGroupId'], source: data},
            series: {type: 'bar', id: 'levels', encode: {x: 'x', y: 'y', itemGroupId: 'groupId', itemChildGroupId: 'childGroupId'},
                universalTransition: on({divideShape: 'clone'}), ...more}
        });
        const things = level([['Animals', 5, 'things', 'animals'], ['Fruits', 3, 'things', 'fruits'], ['Cars', 2, 'things', 'cars']]);
        const animals = level([['Dogs', 3, 'animals', 'dogs'], ['Cats', 4, 'animals', 'cats'], ['Birds', 1, 'animals', 'birds']]);
        const dogs = level([['Corgi', 5, 'dogs'], ['Bulldog', 2, 'dogs'], ['Shiba', 6, 'dogs']]);
        return replacing(things, animals, dogs, animals, things);
    })(),
    multiLevelItems: (() => {
        const level = (type, data) => ({
            xAxis: {type: 'category', data: data.map(({name}) => name)}, yAxis: {},
            series: {type, id: 'levels', data, symbolSize: [19, 26], symbol: 'triangle', universalTransition: true}
        });
        const top = level('bar', [{name: 'A', value: 5, groupId: 'all', childGroupId: 1}, {name: 'B', value: 7, groupId: 'all', childGroupId: 2}]);
        const below = level('scatter', [{name: 'B1', value: 3, groupId: 2}, {name: 'B2', value: 4, groupId: 2}, {name: 'B3', value: 1, groupId: 2}]);
        return replacing(top, below, top);
    })(),
    dataGroupIdNumber: replacing(overview({data: [{value: 5, groupId: 'x'}, {value: 9, childGroupId: '7'}]}),
        detail('cars', {dataGroupId: 7})),

    // From several series to one, and to several
    severalToOne: (() => {
        const several = {
            xAxis: {type: 'category', data: ['p', 'q', 'r']}, yAxis: {},
            series: [
                {type: 'bar', id: 'female', dataGroupId: 'f', data: [4, 6, 3], universalTransition: true},
                {type: 'bar', id: 'male', dataGroupId: 'm', data: [5, 2, 7], universalTransition: true},
                {type: 'line', id: 'other', data: [1, 2, 1], universalTransition: true}
            ]
        };
        const one = {
            xAxis: {type: 'category', data: ['f', 'm']}, yAxis: {},
            series: {type: 'bar', id: 'sum', data: [{value: 13, groupId: 'f'}, {value: 14, groupId: 'm'}],
                universalTransition: on({seriesKey: ['male', 'female']})}
        };
        return replacing(several, one, several);
    })(),
    seriesKey: (() => {
        const series = (type, id, seriesKey, more) => main(type, {id, universalTransition: on({seriesKey}), ...more});
        return replacing({dataset, ...axes, series: series('bar', 'one', 'people')},
            {dataset, series: series('pie', 'two', 'people')},
            {dataset, ...axes, series: [series('bar', 'two', 'people'), series('bar', 'other', 'others')]},
            {dataset, ...axes, series: series('bar', 'two', ['people', 'others'])},
            {dataset, series: series('pie', 'three', ['others', 'people'])},
            {dataset, ...axes, series: [series('bar', 'four', 'others'), series('scatter', 'five', 'people', {symbol: 'pin', symbolSize: 26})]});
    })(),
    // Several series at once, one of them without a transition
    severalSeries: (() => {
        const series = types => types.map((type, i) => main(type, {
            id: `s${i}`, symbol: 'pin', symbolSize: 22, universalTransition: i !== 1,
            encode: {x: 'name', y: i ? 'age' : 'score', itemName: 'name'}
        }));
        return replacing({dataset, ...axes, series: series(['bar', 'bar', 'scatter'])},
            {dataset, ...axes, series: series(['scatter', 'scatter', 'bar'])});
    })(),
    hiddenSeries: {
        steps: [
            ['setOption', {dataset, ...axes, legend: {}, animation: true, series: main('bar', {name: 'x'})}], ...frames(16, 2000),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'x'}], ...frames(16, 2000),
            ['setOption', {series: main('scatter', {name: 'x', symbolSize: [22, 15], symbol: 'rect'})}], ...frames(16, 200),
            ['dispatchAction', {type: 'legendToggleSelect', name: 'x'}], ...frames(16, 200, 2000)
        ]
    },
    noAnimation: between({dataset, ...axes, series: main('bar')}, {...hidden, series: main('pie', {animation: false})},
        {...shown, series: main('bar', {animationDurationUpdate: 0})}),

    // `setOption(…, {transition})`
    transitionOption: {
        steps: [
            ['setOption', {dataset, ...axes, animationDuration: 0, series: [main('bar', {id: 'a', universalTransition: false}),
                main('scatter', {id: 'b', universalTransition: false, symbol: 'pin'})]}], ...frames(16),
            ['setOption', {...hidden, series: main('pie', {id: 'c', universalTransition: false})},
                {replaceMerge: ['series'], transition: {from: {seriesId: 'a'}, to: {seriesIndex: 0}}}], ...frames(16, 180, 600),
            ['setOption', {...shown, series: [main('bar', {id: 'd', universalTransition: false}), main('bar', {id: 'e'})]},
                {replaceMerge: ['series'], transition: [{from: [{seriesIndex: 0}], to: [{seriesId: 'd'}]}, {to: {seriesId: 'e'}},
                    {from: {seriesId: 'nothing'}, to: {seriesId: 'e'}}]}], ...frames(16, 180, 600),
            ['setOption', {series: [{id: 'd'}]}], ...frames(16, 600)
        ]
    },
    lazyUpdate: {
        steps: [
            ['setOption', {dataset, ...axes, animationDuration: 0, series: main('bar')}], ...frames(16),
            ['setOption', {...hidden, series: main('pie')}, {lazyUpdate: true}], ...frames(16, 180, 600)
        ]
    },

    // Custom series
    customShapes: between(
        custom((x, y, api, i) => filled(shapes[['kite', 'rect', 'flag', 'sector'][i]](x, y), '#c44', {style: {stroke: 'black', lineWidth: 2}}), spots),
        custom((x, y, api, i) => filled(shapes[['flag', 'sector', 'kite', 'rect'][i]](x, y), '#44c', {style: {opacity: 0.5}}), spots),
        custom((x, y, api, i) => filled(shapes[['rect', 'kite', 'sector', 'flag'][i]](x, y), '#4c4', {style: {lineWidth: 7}}), spots.map(([x, y]) => [x + 0.5, y - 5]))
    ),
    // The number of the paths of an item changes
    customGroups: between(...[[1, 3], [4, 2], [2, 5], [3, 0], [1, 1]].map(([kites, rects]) =>
        custom((x, y, api, i) => ({
            type: 'group', x, y, rotation: 0.2 * i,
            children: [
                ...Array.from({length: kites}, (_, k) => filled(shapes.kite(k * 25, i * 3), '#a50', {z2: k})),
                ...Array.from({length: rects}, (_, k) => filled(shapes.rect(k * 24, 45 + k * 2), '#05a', {name: `r${k}`}))
            ]
        }), spots.slice(0, 3), {id: 'custom', type: 'custom', name: `${kites}`}))),
    customNotMorphed: between(
        custom((x, y, api, i) => filled(shapes.kite(x, y), '#c44', i % 2 ? {morph: false} : {}), spots),
        custom((x, y, api, i) => filled(shapes.flag(x, y), '#44c', i === 2 ? {morph: false} : i === 3 ? {ignore: true} : {invisible: i === 0}), spots)
    ),
    // Items without an element
    customMissing: between(
        custom((x, y, api, i) => (i % 2 ? null : filled(shapes.kite(x, y), '#c44')), spots),
        custom((x, y, api, i) => (i < 3 ? filled(shapes.flag(x, y), '#44c') : null), spots),
        custom((x, y, api) => filled(shapes.rect(x, y), '#4c4'), [...spots, [5.5, 13]])
    ),
    customText: between(
        custom((x, y) => ({type: 'group', children: [filled(shapes.rect(x, y), '#c44'), {type: 'text', style: {text: 'before', x, y}}]}), spots),
        custom((x, y) => ({type: 'group', children: [filled(shapes.kite(x, y), '#44c', {textContent: {style: {text: 'in it'}}, textConfig: {position: 'right'}}),
            {type: 'image', style: {image: 'a.png', x, y, width: 10, height: 10}}]}), spots)
    ),
    // (Upstream gives a new compound path the parts of the replaced element. So they keep their types here, and there is no
    // transition from one compound path to another, which would have the same parts and jump.)
    compoundPath: (() => {
        const compound = (x, y) => filled({type: 'compoundPath', shape: {paths: [shapes.kite(x, y), shapes.rect(x + 45, y)]}}, '#c44');
        const pathData = 'M0,0 L30,4 L22,15 L33,28 L1,22 Z M40,9 L57,3 L66,24 L48,31 Z';
        return between(custom(compound, spots), custom((x, y) => filled({type: 'path', shape: {pathData}, x, y}, '#44c'), spots),
            custom(compound, spots));
    })(),
    customToBar: replacing(custom((x, y) => filled(shapes.kite(x, y), '#c44'), spots), {...values, series: {type: 'bar', id: 'custom', data: spots, barWidth: 23,
        universalTransition: true, itemStyle: {borderRadius: [6, 0, 3, 0], color: {type: 'linear', x: 0, y: 0, x2: 0, y2: 1,
            colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}}}}),

    // Another transition before the last one is at its end
    interrupted: {
        steps: [
            ['setOption', {animationDuration: 0, ...scatter()}], ...frames(16),
            ...[means(), scatter(), means({type: 'pie', encode: undefined}), scatter()].flatMap(option =>
                [['setOption', option, {notMerge: true}], ...frames(16, 170)]),
            ...frames(200, 600)
        ]
    },
    interruptedClone: {
        steps: [
            ['setOption', {animationDuration: 0, ...overview()}], ...frames(16),
            ...[detail('cars'), overview(), detail('animals'), overview()].flatMap(option => [['setOption', option], ...frames(16, 170)]),
            ...frames(200, 600)
        ]
    },
    /** Updates that are not from `setOption`, and states, during a transition */
    actions: {
        steps: [
            ['setOption', {dataset, ...axes, animationDuration: 0, tooltip: {}, series: main('bar', {emphasis: {itemStyle: {color: 'red'}}})}], ...frames(16),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 1}], ...frames(16, 100),
            ['setOption', {...hidden, series: main('pie', {emphasis: {itemStyle: {color: 'red'}}})}], ...frames(16, 150),
            ['dispatchAction', {type: 'highlight', seriesIndex: 0, dataIndex: 2}], ...frames(16, 100),
            ['resize', 500, 380], ...frames(16, 100),
            ['dispatchAction', {type: 'downplay', seriesIndex: 0}], ...frames(16, 600),
            ['dispatchAction', {type: 'select', seriesIndex: 0, dataIndex: 0}], ...frames(16, 600),
            ['setOption', {...shown, series: main('bar')}], ...frames(16, 150),
            ['mouse', 'mousemove', 300, 250], ...frames(16, 200, 600)
        ]
    },
    // Labels, a clip path, and what does not take part
    labels: replacing(
        {...axes, dataset, series: main('line', {label: {show: true}, areaStyle: {}, symbolSize: [18, 11], symbol: 'triangle'})},
        {...axes, dataset, series: main('bar', {label: {show: true, position: 'inside'}, showBackground: true, clip: true, markPoint: {data: [{type: 'max'}]}})},
        {dataset, series: main('pie', {label: {position: 'outside'}})}),
    pictorialBar: replacing({...axes, dataset, series: main('bar')},
        {...axes, dataset, series: main('pictorialBar', {symbol: 'triangle', symbolRepeat: true, symbolSize: [30, 12]})},
        {...axes, dataset, series: main('bar')})
};
