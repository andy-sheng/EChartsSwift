'use strict';

const header = ['product', 'year', 'price', 'note'];
const rows = [
    ['Cake', 2011, 12, 'x'], ['Tofu', 2012, '14.5', ''], ['Cereal', 2013, 9, null], ['Tofu', 2011, '-', 'y'],
    ['Biscuit', 2012, 31, ' z '], ['Cake', 2014, 7, 'x'], ['Tofu', 2010, 22, '12%'], ['Milk', 2015, null, '2012-05-03'],
    ['Milk', 2009, 18, '100px'], ['Apple', 2012, 14, 'Yes']
];
const source = [header, ...rows];
const objects = rows.map(row => Object.fromEntries(row.map((value, i) => [header[i], value])));
const still = (option, ...more) => ({
    steps: [option, ...more].flatMap(option => [['setOption', {animation: false, ...option}], ['frame', 16]])
});
/** A chart that shows every row of the transformed data, with all of its columns in labels */
const table = (dataset, series) => ({
    dataset, legend: {}, tooltip: {}, xAxis: {type: 'category'}, yAxis: {},
    series: series || [{
        type: 'bar', datasetIndex: Array.isArray(dataset) ? dataset.length - 1 : 0, encode: {x: 0, y: 2},
        label: {show: true, formatter: '{@[0]}|{@[1]}|{@[2]}|{@[3]}'}
    }]
});
const transformed = (transform, data = {source}) => still(table([data, {transform}]));
const filter = config => transformed({type: 'filter', config});
const sort = config => transformed({type: 'sort', config});
const rows2 = rows.map(([, year, price]) => [year, price]);

module.exports = {
    // Relational expressions
    filterEq: filter({dimension: 'product', eq: 'Tofu'}),
    filterValue: filter({dimension: 'product', value: 'Tofu'}),
    filterNe: filter({dimension: 'product', ne: 'Tofu'}),
    filterEqNumber: filter({dimension: 'price', eq: 14.5}),
    filterEqString: filter({dimension: 'year', '=': '2012'}),
    filterEqNull: filter({dimension: 'price', eq: null}),
    filterNeSign: filter({dimension: 'year', '!=': 2012}),
    filterNeOther: filter({dimension: 'year', '<>': 2012}),
    filterRange: filter({dimension: 'year', gte: 2011, lt: 2013}),
    filterRangeSigns: filter({dimension: 'price', '>': 9, '<=': 22}),
    filterSigns: filter({dimension: 1, '>=': 2012, '<': 2014}),
    filterIndexString: filter({dimension: '1', gt: 2012}),
    filterReg: filter({dimension: 'product', reg: '^[CT]'}),
    filterRegExp: filter({dimension: 'product', reg: /^c.*E$/i}),
    filterRegNumber: filter({dimension: 'year', reg: '1[0-2]$'}),
    filterRegNull: filter({dimension: 'note', reg: 'l{2}|^$'}),
    filterParserNumber: filter({dimension: 'note', parser: 'number', gte: 12}),
    filterParserTrim: filter({dimension: 'note', parser: 'trim', eq: ' z'}),
    filterParserTime: filter({dimension: 'note', parser: 'time', gt: '2012-01-01', lt: '2013'}),
    filterParserUnknown: filter({dimension: 'note', parser: 'upper', eq: 'x'}),
    filterNothing: filter({dimension: 'product', eq: 'Nothing'}),
    // Logical expressions
    filterTrue: filter(true),
    filterFalse: filter(false),
    filterAnd: filter({and: [{dimension: 'product', eq: 'Tofu'}, {dimension: 'year', gt: 2010}]}),
    filterOr: filter({or: [{dimension: 'product', eq: 'Tofu'}, {dimension: 'year', gt: 2013}, false]}),
    filterNot: filter({not: {or: [{dimension: 'product', eq: 'Tofu'}, {dimension: 'year', gt: 2013}]}}),
    filterNested: filter({and: [true, {or: [
        {dimension: 'year', gt: 2012, lt: 2019}, {and: [{dimension: 'year', '<=': 2011}, {not: {dimension: 'product', eq: 'Cake'}}]}
    ]}]}),
    // Sort
    sortAsc: sort({dimension: 'price', order: 'asc'}),
    sortDesc: sort({dimension: 'price', order: 'desc'}),
    sortString: sort({dimension: 'product', order: 'asc'}),
    sortStringDesc: sort({dimension: 0, order: 'desc'}),
    sortMixed: sort({dimension: 'note', order: 'asc'}),
    sortIncomparable: sort({dimension: 'price', order: 'asc', incomparable: 'min'}),
    sortIncomparableDesc: sort({dimension: 'price', order: 'desc', incomparable: 'max'}),
    sortSeveral: sort([{dimension: 'product', order: 'asc'}, {dimension: 'year', order: 'desc'}]),
    sortParserNumber: sort({dimension: 'note', order: 'asc', parser: 'number'}),
    sortParserTime: sort({dimension: 'note', order: 'desc', parser: 'time'}),
    sortParserTrim: sort({dimension: 'note', order: 'asc', parser: 'trim'}),
    // The format of the source, and its dimensions
    objects: transformed({type: 'filter', config: {dimension: 'year', gt: 2011}}, {source: objects}),
    objectsSort: transformed({type: 'sort', config: {dimension: 'product', order: 'asc'}}, {source: objects}),
    dimensions: transformed({type: 'filter', config: {dimension: 'when', gt: 2011}},
        {dimensions: ['what', {name: 'when', displayName: 'When'}, null, 'more'], source: rows}),
    objectDimensions: transformed({type: 'sort', config: {dimension: 'year', order: 'asc'}},
        {dimensions: ['product', 'price', 'year', 'note'], source: objects}),
    noHeader: transformed({type: 'filter', config: {dimension: 1, gt: 2011}}, {source: rows}),
    header: transformed({type: 'sort', config: {dimension: 1, order: 'desc'}}, {source, sourceHeader: 1}),
    headerOff: transformed({type: 'filter', config: {dimension: 1, ne: 2011}}, {source, sourceHeader: false}),
    headerTwo: transformed({type: 'filter', config: {dimension: 1, ne: 2011}}, {source: [header, header, ...rows], sourceHeader: 2}),
    keyedColumns: transformed({type: 'filter', config: {dimension: 'year', gt: 2011}},
        {source: Object.fromEntries(header.map((name, i) => [name, rows.map(row => row[i])]))}),
    rowSeries: still({
        ...table([{source}, {transform: {type: 'sort', config: {dimension: 'year', order: 'asc'}}}]),
        series: [{type: 'bar', datasetIndex: 1, seriesLayoutBy: 'row', encode: {x: 1, y: 2}}]
    }),
    // Several transforms and datasets
    pipe: transformed([
        {type: 'filter', config: {dimension: 'year', gte: 2011}}, {type: 'sort', config: {dimension: 'price', order: 'desc'}},
        {type: 'filter', config: {dimension: 'price', gt: 8}}
    ]),
    chain: still(table([
        {source, id: 'raw'}, {id: 'sorted', fromDatasetId: 'raw', transform: {type: 'sort', config: {dimension: 'year', order: 'asc'}}},
        {fromDatasetId: 'sorted', transform: {type: 'filter', config: {dimension: 'product', reg: 'a|o'}}},
        {fromDatasetIndex: 2, transform: {type: 'filter', config: {dimension: 'year', gt: 2010}}}
    ])),
    severalSeries: still({
        dataset: [{source}, ...['Tofu', 'Cake', 'Milk'].map(product => ({
            id: product, transform: {type: 'filter', config: {dimension: 'product', eq: product}}
        }))],
        legend: {}, tooltip: {trigger: 'axis'}, xAxis: {}, yAxis: {scale: true, type: 'value'},
        series: ['Tofu', 'Cake', 'Milk'].map(product => ({
            type: 'line', name: product, datasetId: product, encode: {x: 'price', y: 'year', tooltip: ['price', 'note']}
        }))
    }),
    pies: still({
        dataset: [{source}, ...[2011, 2012].map(year => ({transform: {type: 'filter', config: {dimension: 'year', eq: year}}}))],
        series: [1, 2].map(datasetIndex => ({
            type: 'pie', radius: 80, center: [datasetIndex * 200, 200], datasetIndex, encode: {itemName: 'product', value: 'price'}
        }))
    }),
    // External transforms
    external: {
        transforms: [{type: 'my:sum', transform({upstream, config}) {
            const sums = new Map();
            for (let i = 0; i < upstream.count(); i++) {
                const key = upstream.retrieveValue(i, config.by);
                sums.set(key, (sums.get(key) || 0) + (+upstream.retrieveValue(i, config.of) || 0));
            }
            return {dimensions: ['key', {name: 'sum', type: 'number'}, 'half', 'none'], data: [...sums].map(([key, sum]) => [key, sum, sum / 2])};
        }}],
        ...transformed([{type: 'my:sum', config: {by: 0, of: 2}}, {type: 'sort', config: {dimension: 'sum', order: 'desc'}}])
    },
    externalObjects: {
        transforms: [{type: 'my:double', transform: ({upstream}) => ({
            data: upstream.cloneRawData().map(row => ({...row, price: row.price * 2}))
        })}],
        ...transformed({type: 'my:double'}, {source: objects})
    },
    externalResults: {
        transforms: [{type: 'my:split', transform({upstream, config: {at}}) {
            const data = upstream.cloneRawData().slice(1);
            return [{data: data.slice(0, at)}, {data: data.slice(at)}, {dimensions: ['a', 'b'], data: data.map(row => row.slice(1, 3))}];
        }}],
        ...still({
            dataset: [
                {source}, {transform: {type: 'my:split', config: {at: 4}}}, {fromDatasetIndex: 1, fromTransformResult: 1},
                {fromDatasetIndex: 1, fromTransformResult: 2}
            ],
            legend: {}, xAxis: [{type: 'category'}, {type: 'category', gridIndex: 1}, {scale: true, gridIndex: 2}],
            yAxis: [{}, {gridIndex: 1}, {gridIndex: 2}],
            grid: [{bottom: '70%'}, {top: '40%', bottom: '40%'}, {top: '70%'}],
            series: [
                {type: 'bar', datasetIndex: 1, encode: {x: 'product', y: 'price'}},
                {type: 'bar', datasetIndex: 2, xAxisIndex: 1, yAxisIndex: 1, encode: {x: 0, y: 2}},
                {type: 'scatter', datasetIndex: 3, xAxisIndex: 2, yAxisIndex: 2, encode: {x: 'a', y: 'b'}}
            ]
        })
    },
    boxplot: still({
        dataset: [
            {source: [[850, 740, 900, 1070, 930], [960, 940, 960, 940, 880, 100], [880, 880, 880, 860, 720]]},
            {transform: {type: 'boxplot', config: {boundIQR: 0.5, itemNameFormatter: params => 'box ' + params.value}}},
            {fromDatasetIndex: 1, fromTransformResult: 1}
        ],
        xAxis: {type: 'category'}, yAxis: {}, tooltip: {},
        series: [{type: 'boxplot', datasetIndex: 1}, {type: 'scatter', datasetIndex: 2}]
    }),
    // Changes of the option
    updateData: still(table([{source}, {transform: {type: 'filter', config: {dimension: 'year', gt: 2011}}}]),
        {dataset: {source: source.slice(0, 7)}}, {dataset: {source: [header, ['New', 2020, 3, 'n'], ['Old', 1999, 3, 'o']]}}),
    updateConfig: still(table([{source}, {id: 'f', transform: {type: 'filter', config: {dimension: 'year', gt: 2011}}}]),
        {dataset: {id: 'f', transform: {type: 'filter', config: {dimension: 'product', eq: 'Tofu'}}}},
        {dataset: {id: 'f', transform: {type: 'sort', config: {dimension: 'price', order: 'asc'}}}}, {series: [{encode: {y: 1}}]}),
    updateAnimated: {steps: [
        ['setOption', table([{source}, {transform: {type: 'sort', config: {dimension: 'price', order: 'asc'}}}])],
        ['frame', 16], ['frame', 1200],
        ['setOption', {dataset: [{}, {transform: {type: 'sort', config: {dimension: 'price', order: 'desc'}}}]}],
        ['frame', 16], ['frame', 200], ['frame', 1200],
        ['mouse', 'mousemove', 200, 200], ['frame', 100], ['mouse', 'mouseout', 0, 0], ['frame', 1000]
    ]},
    timeline: {steps: [
        ['setOption', {
            baseOption: {...table([{source: [['a', 'b'], ...rows2]}, {transform: {type: 'filter', config: true}}]), animation: false, timeline: {axisType: 'category', data: ['1', '2', '3']},
                series: [{type: 'scatter', datasetIndex: 1}], xAxis: {scale: true}},
            options: [2010, 2011, 2012].map(year => ({dataset: [{}, {transform: {type: 'filter', config: {dimension: 'a', gt: year}}}]}))
        }], ['frame', 16],
        ['dispatchAction', {type: 'timelineChange', currentIndex: 2}], ['frame', 16]
    ]}
};
