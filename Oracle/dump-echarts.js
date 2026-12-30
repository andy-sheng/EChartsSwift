'use strict';
/*
 * Records what the real ECharts does, for the tests of rust/crates/echarts. See README.md.
 *
 *     node Oracle/dump-echarts.js [name of a fixture …]
 */

// Also set for the Rust tests, in rust/.cargo/config.toml. It has a daylight saving time.
process.env.TZ = 'America/New_York';

const fs = require('fs');
const path = require('path');
const {load, clock} = require('./internals');

const OUT = process.env.OUT || path.join(__dirname, '..', 'rust', 'crates', 'echarts', 'tests', 'fixtures');

const inside = load('echarts');

let seed = 1;
function random(min, max) {
    seed = (seed * 48271) % 2147483647;
    return min + (max - min) * seed / 2147483647;
}
const pick = list => list[Math.floor(random(0, list.length - 1e-6))];

/** JSON has no NaN and no Infinity. */
function plain(value) {
    if (typeof value === 'number' && !isFinite(value)) {
        return String(value);
    }
    if (value instanceof Date) {
        return plain(value.getTime());
    }
    if (ArrayBuffer.isView(value)) {
        return Array.from(value, plain);
    }
    if (Array.isArray(value)) {
        return value.map(plain);
    }
    if (value && typeof value === 'object') {
        return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, plain(v)]));
    }
    return value;
}

// ---------------------------------------------------------------------------
// Pure functions: {name of the function: [[arguments, result], …]}

function util() {
    const result = {};
    const record = (name, cases, call) => {
        const f = inside(name);
        result[name] = cases.map(args => [plain(args), plain(call ? call(f, ...args) : f(...args))]);
    };
    const numbers = [0, 1, -1, 0.1, 0.5, 1.5, 2.5, -2.5, 1.005, 0.045, 123.456, 1234567.891, -0.0001, 1e-7, 3.4e-12, 5e-324, 1e21,
        1.7976931348623157e308, 9.995, 99.99499999999999, 1000, 0.30000000000000004, NaN, Infinity,
        ...Array.from({length: 40}, () => random(-1, 1) * Math.pow(10, Math.round(random(-8, 12))))];
    const finite = numbers.filter(isFinite);

    record('linearMap', finite.slice(0, 20).flatMap(x => [
        [x, [0, 10], [0, 100], true], [x, [10, -5], [3, 100], false], [x, [2, 2], [3, 7], false], [x, [2, 2], [3, 3], true]
    ]));
    const sizes = ['50%', '12', ' 7.5% ', 'center', 'left', 'bottom', 'abc', '12px', '', null, 5, true, '1e2%', '-.5', '%'];
    record('parsePositionOption', sizes.map(s => [s, 80, 4]));
    record('parsePositionSizeOption', sizes.map(s => [s, 80]));
    record('isPositionSizeOptionPercent', sizes.map(s => [s]));
    record('round', numbers.flatMap(x => [0, 1, 2, 5, 14, 20, 25, -1, NaN].map(p => [x, p])));
    result.roundToString = numbers.flatMap(x => [0, 1, 2, 3, 10, 20].map(p => [[plain(x), p], inside('round')(x, p, true)]));
    record('getPrecision', numbers.map(x => [x]));
    record('getPrecisionSafe', numbers.map(x => [x]));
    const extents = [[0, 10], [0.001, 0.002], [-1e6, 1e8], [5, 5], [3, 1], [0, Infinity], [0, 1e-300]];
    record('getPixelPrecision', extents.map(e => [e, [0, 300]]));
    record('getAcceptableTickPrecision', extents.flatMap(e => [[e, 300, null], [e, 7, 0.5], [e, 0, 1]]));
    record('getPercentWithPrecision', [[1, 2, 3], [1, 1, 1], [0, 0], [50.5, NaN, 12, 7, 0]].flatMap(l =>
        l.map((_, i) => [l, i, 2]).concat([[l, 0, 0]])));
    record('addSafe', finite.slice(0, 25).map((x, i) => [x, finite[i + 7]]));
    record('remRadian', finite.map(x => [x]));
    record('quantity', finite.filter(x => x >= 0).map(x => [x]));
    record('quantityExponent', finite.filter(x => x >= 0).map(x => [x]));
    record('nice', finite.filter(x => x >= 0).flatMap(x => [[x, false], [x, true], [x, 2]]));
    record('quantile', [0, 0.25, 0.5, 0.9, 1].flatMap(p => [[[1, 3, 4, 10], p], [[2], p]]));
    record('reformIntervals', [[
        [[18, 62, 1, 1], [-Infinity, -70, 0, 0], [-70, -26, 1, 1], [-26, 18, 1, 1], [62, 150, 1, 1], [106, 150, 1, 1], [150, Infinity, 0, 0]],
        [[0, 5, 1, 1], [0, 5, 0, 1], [3, 3, 1, 1], [3, 3, 1, 0], [2, 9, 0, 0]]
    ].map(l => [l])].flat(), (f, list) => f(list.map(([a, b, c, d]) => ({interval: [a, b], close: [c, d]})))
        .map(({interval, close}) => [...interval, ...close]));
    const texts = ['-123', '123', '2e3', '011', 'Infinity', ' -123 \n ', null, true, 'NaN', NaN, '123ab', '', ' ', '0x12', '012', 5.5, '-0', '.5', '5.'];
    record('numericToNumber', texts.map(t => [t]));

    // What the conditions of a filter transform can have
    const patterns = [
        ['^asdf$', ''], ['a.c', ''], ['a.c', 's'], ['^b', ''], ['^b', 'm'], ['a$', 'm'], ['A|b|', 'i'], ['[a-c]+x', ''],
        ['[^a-c]', ''], ['[\\d-]+$', ''], ['[a\\-z]', ''], ['[]', ''], ['[^]', ''], ['\\bfoo\\b', ''], ['\\Boo', ''],
        ['(a+)+$', ''], ['(a|ab)(c|bcd)(d*)$', ''], ['a{2}', ''], ['^a{2,}$', ''], ['^a{1,2}?$', ''], ['a{,2}', ''], ['a{x', ''],
        ['^(?:ab)*c', ''], ['^(a*)*b', ''], ['(?:)*x', ''], ['^(?:a?){3}$', ''], ['(a)\\1', ''], ['(?<x>[ab])-\\k<x>', ''],
        ['foo(?=bar)', ''], ['foo(?!bar)', ''], ['(?<=o)b', ''], ['(?<!o)b', ''], ['\\x61\\u0062', ''], ['\\t|\\n', ''],
        ['\\w+@\\w+\\.\\w+', ''], ['^\\s*$', ''], ['\\S', ''], ['\\W\\D', ''], ['[\\w.]+', ''], ['é', 'i'], ['[à-ý]', 'i'],
        ['.*?c', ''], ['^.+?$', ''], ['a+?b', ''], ['2\\.5', ''], ['\\/', ''], ['[\\]]', ''], ['\\cJ', ''], ['x*', ''], ['中.*国', '']
    ];
    const subjects = [
        '', 'asdf', 'abc', 'a\nc', 'a\nb', 'AB', 'aabcx', 'foo bar', 'food', 'foobar', 'aaaa', 'aa', 'abcd', 'a{,2}', 'a{x', 'ababc',
        'a-a', 'a-b', 'b-b', '2012-12-12', '2.5', '205', 'me@home.org', '  ', '\t', 'É', 'x]/', '中华人民共和国', 'undefined'
    ];
    result.regExpTest = patterns.flatMap(([source, flags]) => subjects.map(
        text => [[source, flags, text], new RegExp(source, flags).test(text)]));
    result.regExpIsValid = ['(', ')', '[a', 'a**', '*', '+a', 'a{2,1}', '\\', '(?<x>a)\\k<y>', '(?a)', '[b-a]', '(?<>a)', 'a|*', '^*', '(?<=a)*',
        '(?=a)*', ']', '}', '{', 'a{1', '()', '(?:', '\\k'].map(source => {
        try {
            return [[source], !!new RegExp(source)];
        }
        catch (e) {
            return [[source], false];
        }
    });
    record('getLeastCommonMultiple', [[4, 6], [null, 3], [3, null], [0.1, 0.3]]);

    const dates = ['2012', '2012-3-1', '2012/3/1', '2012-03', '2009/6/12 2:00', '2009/6/12 2:05:08', '2009/6/12 2:05:08.123', '2012-03-01T12:22:33Z',
        '2012-03-01T12:22:33+0800', '2012-03-01 05', '2012-03-01T12:22:33.1234-05:00', '2012-03-01x', '12-03-01', '', '2020-02-30', '2016-11-06 01:30',
        '2016-03-13 02:30', '2016-03-13 03:00', '1900-01-01', '2100-12-31 23:59:59,999', '1969-12-31Z', '2012-03-01 05:06Z', 1.4, null, '1970-01-01',
        '2012-1-1T', 'abc', '2012-13-40 25:61:61'];
    record('parseDate', dates.map(d => [d]));
    const times = [0, 1478411999999, 1478412000000, 1457852400000, -1e12, 1e12, 1330605353123, 951782400000, 4102444799999, 1609459200000, 1609477200000,
        1577836800000, ...Array.from({length: 30}, () => Math.round(random(-2e12, 5e12)))];
    const template = '{yyyy}|{yy}|{Q}|{MMMM}|{MMM}|{MM}|{M}|{dd}|{d}|{eeee}|{ee}|{e}|{HH}|{H}|{hh}|{h}|{mm}|{m}|{ss}|{s}|{SSS}|{S}|{a}|{A}|{b|{d}}{';
    result.timeFormat = times.flatMap(t => [true, false].map(utc => [[t, template, utc, 'ZH'], inside('format')(t, template, utc, 'ZH')]));
    record('getUnitFromValue', times.concat(1262322000000, 1262408400000, 1264996800000, 1265000400000, 1265000460000, 1265000461000)
        .flatMap(t => [[t, true], [t, false]]));
    result.roundTime = times.flatMap(t => ['year', 'month', 'day', 'hour', 'minute', 'second'].flatMap(unit =>
        [true, false].map(utc => [[t, unit, utc], +inside('roundTime')(new Date(t), unit, utc)])));
    const formatters = [null, '{yyyy}', {year: '{yy}', month: ['{MM}', '{b|{MM}}'], day: {month: '{M}/{d}', day: '{dd}'}}, {hour: '{HH}'}];
    const units = ['year', 'month', 'day', 'hour', 'minute', 'second', 'millisecond'];
    result.leveledFormat = formatters.flatMap(f => times.slice(0, 10).map((t, i) => {
        const lower = i % 7, upper = Math.floor(random(0, lower + 0.999));
        const tick = {value: t};
        if (i % 3) {
            tick.time = {level: i % 4, lowerTimeUnit: units[lower], upperTimeUnit: units[upper]};
        }
        return [[tick, f], inside('leveledFormat')(tick, i, inside('parseTimeAxisLabelFormatter')(f), 'EN', true)];
    }));

    record('addCommas', numbers.concat('1234567', '12345.678', 'abc', '-', null, '-123456').map(x => [x]));
    record('toCamelCase', [['foo-bar-Baz', true], ['a-', false], ['', true], ['x--y', false]]);
    const values = [1234.5, '1234.5', NaN, Infinity, null, '', ' ', 'abc', true, '2012-03-01', 1330605353123];
    record('makeValueReadable', values.flatMap(v => ['float', 'ordinal', 'time'].map(type => [v, type, true])));
    record('formatTpl', [
        ['{a}<br>{b}: {c} {a} {d}', [{$vars: ['x', 'y', 'z'], x: 'A&B', y: 5, z: null}], true],
        ['{a} {a1} {b0} {b1}', [{$vars: ['x', 'y'], x: 1, y: 2}, {x: 3, y: 4}], false], ['{a}', [], false]
    ]);
    record('convertToColorString', [['red', null], [{colorStops: [{color: 'blue'}]}, null], [{colorStops: []}, 'pink'], [null, null]]);
    record('getTooltipMarker', [[{color: 'red'}], [{color: 'a"b', type: 'subItem', extraCssText: 'x:y'}], [{color: ''}],
        [{color: 'red', renderMode: 'richText', markerId: 'm1'}], [{color: 'red', renderMode: 'richText', type: 'subItem'}]]);
    record('sliderMove', Array.from({length: 600}, () => {
        const extent = pick([[0, 100], [20, 50], [-10, 10], [1, 101], [0, 0]]);
        const end = () => pick([random(-20, 120), Math.round(random(-20, 120)), extent[0], extent[1]]);
        const span = () => pick([null, null, 0, 0.1, 10, 16, 300, random(0, 60)]);
        return [pick([0, 1, -1, 5, -30, 200, NaN, random(-60, 60)]), [end(), end()], extent, pick(['all', 0, 1]), span(), span()];
    }), (f, delta, ends, ...rest) => f(delta, ends.slice(), ...rest));
    return result;
}

// ---------------------------------------------------------------------------
// Sources, their dimensions and the data of a series

const VALUES = [() => Math.round(random(-50, 50)), () => random(-5, 5), () => '-', () => null, () => String(Math.round(random(0, 9))),
    () => pick(['a', 'b', 'c', 'd']), () => '2012-0' + pick([1, 2, 3]) + '-01', () => NaN, () => ''];

function randomColumnKinds(count) {
    return Array.from({length: count}, () => {
        const main = pick(VALUES);
        return () => random(0, 1) < 0.85 ? main() : pick(VALUES)();
    });
}

/** The results of the calls that do not throw */
function tryAll(count, call) {
    const results = [];
    for (let i = 0; i < count; i++) {
        try {
            results.push(call());
        }
        catch (e) {
            process.env.DEBUG && console.error(e);
        }
    }
    console.log(`${results.length} of ${count} recorded`);
    return results;
}

function randomSource() {
    const names = ['name', 'x', 'y', 'value', 'other', '1', 'amount'];
    const colCount = Math.floor(random(1, 6));
    const rowCount = Math.floor(random(0, 8));
    const kinds = randomColumnKinds(colCount);
    const row = () => kinds.map(kind => kind());
    const rows = Array.from({length: rowCount}, row);
    const header = names.slice(0, colCount);
    const meta = {
        seriesLayoutBy: pick([undefined, undefined, 'row', 'column']),
        sourceHeader: pick([undefined, undefined, undefined, 'auto', true, false, 1, 2]),
        dimensions: pick([undefined, undefined, undefined,
            header.map(name => pick([name, {name}, {name, type: pick(['ordinal', 'float', 'time', 'int', 'number'])}, null,
                {name, displayName: 'The ' + name}, 'name']))])
    };
    let format = null;
    let data;
    switch (pick(['original', 'original', 'arrayRows', 'arrayRows', 'objectRows', 'keyedColumns'])) {
        case 'original':
            format = 'original';
            data = rows.map(row => pick([
                () => row, () => row[0], () => ({value: row}), () => ({value: row[0], name: pick(['n1', 'n2', 'n3'])}),
                () => ({value: row, id: pick(['i1', 'i2', 5]), itemStyle: {color: 'red'}})
            ])());
            if (random(0, 1) < 0.5) {
                data = random(0, 1) < 0.5 ? rows : rows.map(row => row[0]);
            }
            break;
        case 'arrayRows':
            data = random(0, 1) < 0.5 ? [header, ...rows] : rows;
            if (meta.seriesLayoutBy === 'row' && data.length) {
                data = data[0].map((_, i) => data.map(row => row[i]));
            }
            break;
        case 'objectRows':
            data = rows.map(row => Object.fromEntries(header.filter(() => random(0, 1) < 0.95).map((name, i) => [name, row[i]])));
            break;
        case 'keyedColumns':
            data = Object.fromEntries(header.map((name, i) => [name, rows.map(row => row[i])]));
            break;
    }
    return {data, meta, format};
}

/** `encode: {x: ['no dimension', 'y']}` leaves a hole in the list. The Rust version returns the list without them. */
const withoutHoles = list => list.filter(item => item != null);

function data() {
    const createSource = inside('createSource');
    const prepareSeriesDataSchema = inside('prepareSeriesDataSchema');
    const SeriesData = inside('SeriesData');
    const names = ['x', 'y', 'value', 'name', 'other', '1', 0, 1, 2, 9, -1, 'nothing'];
    // Upstream throws for some of them, like `encode: {x: [0, -1]}`.
    return tryAll(700, () => {
        const input = randomSource();
        const coordDimensions = pick([['x', 'y'], ['value'], [{name: 'x', type: 'ordinal'}, {name: 'y', type: 'float'}],
            [{name: 'lng'}, {name: 'lat'}],
            [{name: 'x', type: 'time'}, {name: 'y', type: 'float', dimsDef: [{name: 'open'}, {name: 'close', defaultTooltip: false}], otherDims: {tooltip: false}}]]);
        const option = {
            coordDimensions,
            encodeDefine: pick([undefined, undefined, Object.fromEntries(['x', 'y', 'value', 'tooltip', 'label', 'itemName', 'itemId', 'seriesName']
                .filter(() => random(0, 1) < 0.35).map(key => [key, random(0, 1) < 0.6 ? pick(names) : [pick(names), pick(names)]]))]),
            generateCoord: pick([undefined, undefined, 'value', 'extra']),
            generateCoordCount: pick([undefined, undefined, 0, 1, 2]),
            dimensionsCount: pick([undefined, undefined, undefined, 1, 3])
        };
        const recorded = {input: plain(structuredClone(input)), option: plain(structuredClone(option))};
        const source = createSource(input.data, input.meta, input.format);
        const schema = prepareSeriesDataSchema(source, structuredClone(option));
        const list = new SeriesData(schema, {getDataParams() {}});
        list.initData(source);
        const dims = list.dimensions;
        const numeric = dims.filter(dim => list.getDimensionInfo(dim).type !== 'ordinal');
        const describe = list => ({
            count: list.count(),
            values: dims.map(dim => Array.from({length: list.count()}, (_, i) => list.get(dim, i))),
            names: Array.from({length: list.count()}, (_, i) => list.getName(i)),
            ids: Array.from({length: list.count()}, (_, i) => list.getId(i)),
            // (Strings are only compared if a dimension has no axis with categories. Nobody needs that.)
            extents: numeric.map(dim => list.getDataExtent(dim)),
            medians: numeric.map(dim => +list.getMedian(dim)),
            sums: numeric.map(dim => list.getSum(dim)),
            hasValue: Array.from({length: list.count()}, (_, i) => list.hasValue(i)),
            indices: Array.from(list.getIndices())
        });
        const result = {
            source: {
                format: source.sourceFormat, seriesLayoutBy: source.seriesLayoutBy, startIndex: source.startIndex,
                dimensions: source.dimensionsDefine, count: source.dimensionsDetectedCount
            },
            schema: schema.dimensions.map(dim => ({
                name: dim.name, type: dim.type, coordDim: dim.coordDim, coordDimIndex: dim.coordDimIndex, storeDimIndex: dim.storeDimIndex,
                otherDims: dim.otherDims, isExtraCoord: !!dim.isExtraCoord, displayName: dim.displayName, defaultTooltip: !!dim.defaultTooltip
            })),
            raw: describe(list),
            mapped: Object.fromEntries(['x', 'y', 'value', 'itemName', 'tooltip', 'label', 'defaultedLabel', 'defaultedTooltip', 'extra']
                .map(dim => [dim, withoutHoles(list.mapDimensionsAll(dim))])),
            coordDims: withoutHoles(list.getDimensionsOnCoord()),
            items: Array.from({length: list.count()}, (_, i) => list.getRawDataItem(i))
        };
        const clone = list.cloneShallow();
        const dim = dims[dims.length - 1];
        clone.filterSelf(dim, value => value > -10);
        result.filtered = describe(clone);
        const range = [-3, 20];
        clone.selectRange({[dims[0]]: range});
        result.selected = describe(clone);
        return [recorded, plain(result)];
    });
}

// ---------------------------------------------------------------------------

function model() {
    const result = {};
    const mappingToExists = inside('mappingToExists');
    const internal = inside('makeInternalComponentId');
    const item = () => {
        const option = {};
        random(0, 1) < 0.4 && (option.id = pick(['a', 'b', 'c', 1, '1', internal('x'), internal('y')]));
        random(0, 1) < 0.4 && (option.name = pick(['a', 'b', 'c', 1, '1', '']));
        return option;
    };
    result.mappingToExists = [];
    for (let i = 0; i < 600; i++) {
        const unique = list => list.filter((item, i) => item.id == null || list.findIndex(other => String(other.id) === String(item.id)) === i);
        const existings = unique(Array.from({length: Math.floor(random(0, 5))}, () => ({id: 'e' + i, name: 'n', ...item()})))
            .map(item => random(0, 1) < 0.1 ? null : {id: String(item.id), name: String(item.name)});
        const options = unique(Array.from({length: Math.floor(random(0, 5))}, item))
            .map(item => random(0, 1) < 0.1 ? pick([null, 5]) : item);
        const mode = pick(['normalMerge', 'replaceMerge', 'replaceAll']);
        const recorded = structuredClone([existings, options, mode]);
        const mapped = mappingToExists(existings, options, mode);
        result.mappingToExists.push([recorded, mapped.map(({existing, newOption, brandNew, keyInfo}) =>
            [existing, newOption, !!brandNew, keyInfo.name, keyInfo.id].map(v => v === undefined ? null : v))]);
    }

    const position = () => {
        const option = {};
        for (const name of ['left', 'right', 'top', 'bottom', 'width', 'height']) {
            random(0, 1) < 0.4 && (option[name] = pick([10, '20%', 'auto', null, 'center', 'right', 'middle', 'bottom', 30, 0]));
        }
        return option;
    };
    result.mergeLayoutParam = Array.from({length: 500}, () => {
        const [target, option, ignoreSize] = [position(), position(), [pick([true, false]), pick([true, false])]];
        const recorded = structuredClone([target, option, ignoreSize]);
        inside('mergeLayoutParam')(target, option, {type: 'box', ignoreSize});
        return [recorded, target];
    });
    result.getLayoutRect = Array.from({length: 500}, () => {
        const info = position();
        random(0, 1) < 0.3 && (info.aspect = random(0.2, 3));
        const container = {x: pick([0, 15]), y: pick([0, -7]), width: 400, height: 300};
        const margin = pick([undefined, 5, [1, 2], [1, 2, 3], [1, 2, 3, 4]]);
        const rect = inside('getLayoutRect')(info, container, margin);
        return [plain([info, container, margin]), plain([rect.x, rect.y, rect.width, rect.height, ...rect.margin])];
    });

    const batch = () => Array.from({length: Math.floor(random(0, 4))}, () => ({
        seriesId: pick(['a', 'b', 'c']), dataIndex: pick([3, [1, 2, 3], [5, 1, 1], []])}));
    result.compressBatches = Array.from({length: 60}, () => {
        const args = [batch(), batch()];
        return [args, inside('compressBatches')(...args)];
    });

    // The order in which the components of an option are made and updated
    const components = inside('ComponentModel');
    const names = components.getAllClassMainTypes();
    result.topologicalTravel = Array.from({length: 200}, (_, i) => {
        const targets = i ? Array.from({length: Math.floor(random(0, 12))}, () => pick(names)) : names;
        const order = [];
        components.topologicalTravel(targets, names, type => order.push(type));
        return [[targets], order];
    });
    return result;
}

// ---------------------------------------------------------------------------
// Scales: [[description, result], …]

/** The ticks, labels and mappings of a scale */
function measure(target, about) {
    const span = about.extent[1] - about.extent[0];
    const ticks = target.getTicks();
    const probe = [...about.extent, about.extent[0] + span / 3, about.extent[1] + span, 3].filter(isFinite);
    return plain({
        extent: target.getExtent(),
        ticks: ticks.map(tick => [tick.value, tick.time && [tick.time.level, tick.time.upperTimeUnit], !!tick.notNice, !!tick.offInterval]),
        labels: ticks.map(tick => target.getLabel(tick) || ''),
        expanded: about.type === 'time' ? null : target.getTicks({expandToNicedExtent: true}).map(tick => tick.value),
        minor: target.getMinorTicks(about.minor),
        normalize: probe.map(value => target.normalize(value)),
        scale: [0, 0.25, 0.5, 1, 1.5].map(value => target.scale(value)),
        contain: probe.map(value => target.contain(value)),
        transformIn: probe.map(value => target.transformIn(value, null) ?? NaN),
        transformOut: probe.map(value => target.transformOut(value, null) ?? NaN),
    });
}

/** Scales with axis breaks: some touch each other, some are not inside of the extent */
function scalesWithBreaks() {
    const locale = inside('getLocaleModel')('EN');
    const cases = [];
    for (let i = 0; i < 450; i++) {
        const type = pick(['interval', 'log', 'time']);
        const nice = random(0, 1) < 0.5 ? Math.round : x => x;
        const about = {
            type, logBase: pick([10, 2, Math.E, 3]), useUTC: pick([true, false]), splitNumber: Math.round(random(1, 12)),
            fixMinMax: [pick([true, false]), pick([true, false])], ctnShp: false, minor: Math.floor(random(2, 7)), blank: false
        };
        about.extent = {
            interval: () => {
                const magnitude = Math.pow(10, Math.round(random(0, 9)));
                return [nice(random(-1, 0) * magnitude), nice(random(0.1, 1) * magnitude) + 1];
            },
            log: () => [Math.pow(10, nice(random(-3, 2))), Math.pow(10, nice(random(3, 9)))],
            time: () => {
                const start = random(-3e11, 2e12);
                return [Math.round(start), Math.round(start + Math.pow(10, random(5, 12)))];
            }
        }[type]();
        const [min, max] = about.extent;
        const at = part => type === 'log' ? min * Math.pow(max / min, part) : min + (max - min) * part;
        const edges = Array.from({length: 2 * Math.floor(random(1, 5))}, () => random(-0.2, 1.2)).sort((a, b) => a - b);
        about.breaks = [];
        for (let k = 0; k < edges.length; k += 2) {
            const [start, end] = [at(edges[k]), at(edges[k + 1])].map(type === 'time' ? Math.round : x => x);
            about.breaks.push({
                start, end, isExpanded: random(0, 1) < 0.1,
                gap: pick([undefined, 0, '2%', '15%', (end - start) * 0.1, (end - start) * 2])
            });
        }
        // The next one begins where this one ends.
        random(0, 1) < 0.2 && about.breaks.length > 1 && (about.breaks[1].start = about.breaks[0].end);

        const setting = {breakOption: about.breaks, logBase: about.logBase, locale, useUTC: about.useUTC};
        const target = new (inside({interval: 'IntervalScale', log: 'LogScale', time: 'TimeScale'}[type]))(setting);
        target.setExtent(...about.extent);
        const recorded = plain(about);
        try {
            inside('scaleCalcNiceDirectly')(target, {...about, rawExtentResult: {ctnShp: false}});
        }
        catch {
            // Nothing is left between the breaks: `ensureValidExtent` of the axes does not let that happen.
            continue;
        }
        if (target.getTicks().length > 200) {
            continue;
        }
        const probe = [-0.1, 0, 0.13, 0.4, 0.77, 1, 1.3].map(at).concat(about.breaks.flatMap(({start, end}) => [start, end, (start + end) / 2]));
        const values = ticks => ticks.map(({value, break: brk}) => [value, brk && [brk.type, brk.parsedBreak.vmin, brk.parsedBreak.vmax]]);
        cases.push([recorded, {
            ...measure(target, about),
            ...plain({
                breakTicks: values(target.getTicks()),
                noPrune: values(target.getTicks({pruneByBreak: 'no'})),
                preserve: values(target.getTicks({pruneByBreak: 'preserve_extent_bound'})),
                onlyBreak: values(target.getTicks({breakTicks: 'only_break'})),
                noBreak: values(target.getTicks({breakTicks: 'none'})),
                breakNormalize: probe.map(value => target.normalize(value)),
                breakIn: [null, 2, 3].map(depth => probe.map(value => target.transformIn(value, depth && {depth}) ?? NaN)),
                breakOut: [null, 2, 3].map(depth => probe.map(value => target.transformOut(value, depth && {depth}) ?? NaN))
            })
        }]);
    }
    return cases;
}

function scale() {
    const maybe = (chance, value) => random(0, 1) < chance ? value() : null;
    const locale = inside('getLocaleModel')('EN');
    const cases = [];
    for (let i = 0; i < 1600; i++) {
        const type = pick(['interval', 'log', 'time', 'ordinal']);
        const about = {
            type, logBase: pick([10, 2, Math.E, 3]), useUTC: pick([true, false]),
            categories: Array.from({length: Math.floor(random(1, 30))}, (_, i) => 'c' + i),
            splitNumber: maybe(0.6, () => Math.round(random(0, 12))),
            minInterval: maybe(0.1, () => random(0, 100)), maxInterval: maybe(0.1, () => random(1, 100)),
            userInterval: maybe(0.1, () => random(1, 100)), fixMinMax: [pick([true, false]), pick([true, false])],
            ctnShp: pick([true, false]), minor: Math.floor(random(2, 7)), blank: random(0, 1) < 0.05,
        };
        const magnitude = Math.pow(10, Math.round(random(-6, 9)));
        const nice = random(0, 1) < 0.3 ? Math.round : x => x;
        about.extent = {
            interval: () => [nice(random(-1, 1) * magnitude), nice(random(-1, 1) * magnitude)],
            log: () => [Math.pow(10, nice(random(-6, 6))), Math.pow(10, nice(random(-6, 9)))],
            time: () => {
                const start = random(-3e11, 2e12);
                return [Math.round(start), Math.round(start + Math.pow(10, random(1, 12)))];
            },
            ordinal: () => [Math.floor(random(0, 3)), about.categories.length + Math.floor(random(-3, 2))],
        }[type]().sort((a, b) => a - b);
        random(0, 1) < 0.1 && (about.extent[1] = about.extent[0]);
        random(0, 1) < 0.02 && (about.extent = [Infinity, -Infinity]);
        const span = about.extent[1] - about.extent[0];
        for (const key of ['minInterval', 'maxInterval', 'userInterval']) {
            // Otherwise there are thousands of ticks.
            about[key] = about[key] && isFinite(span) ? Math.max(about[key], span / 40) : null;
        }
        about.mapping = maybe(0.2, () => [about.extent[0] - span / 10, about.extent[1] + span / 20]);
        about.sort = type === 'ordinal' ? maybe(0.3, () => {
            const order = about.categories.map((_, i) => i).sort(() => random(-1, 1));
            return order.slice(0, Math.ceil(random(0, order.length)));
        }) : null;

        const target = {
            interval: () => new (inside('IntervalScale'))({}),
            log: () => new (inside('LogScale'))({logBase: about.logBase}),
            time: () => new (inside('TimeScale'))({locale, useUTC: about.useUTC}),
            ordinal: () => new (inside('OrdinalScale'))({
                ordinalMeta: new (inside('OrdinalMeta'))({categories: about.categories}), extent: [Infinity, -Infinity]
            }),
        }[type]();
        about.sort && target.setSortInfo({ordinalNumbers: about.sort});
        target.setExtent(...about.extent);
        target.setBlank(about.blank);
        const recorded = plain(about);
        inside('scaleCalcNiceDirectly')(target, {...about, rawExtentResult: {ctnShp: about.ctnShp}});
        about.mapping && target.setExtent2(1, ...about.mapping);

        cases.push([recorded, measure(target, about)]);
    }
    cases.push(...scalesWithBreaks());
    return cases;
}

// ---------------------------------------------------------------------------

const fixtures = {util, data, model, scale};

for (const name of process.argv.length > 2 ? process.argv.slice(2) : Object.keys(fixtures)) {
    seed = 1;
    clock.now = 1000;
    fs.writeFileSync(path.join(OUT, name + '.json'), JSON.stringify(fixtures[name]()) + '\n');
}
process.exit();
