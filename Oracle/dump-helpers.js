#!/usr/bin/env node
'use strict';
/*
 * What the global functions of ECharts return that `ech_call` of rust/crates/ffi has:
 * `echarts.format`, `time`, `number`, `graphic` and `color`.
 *
 *   node dump-helpers.js    # writes rust/crates/ffi/tests/fixtures/helpers.json, a list of [name, arguments, result]
 */

const fs = require('fs');
const path = require('path');
const echarts = require('../upstream/echarts/dist/echarts.js');

const calls = [
    ['format.addCommas', [1234567.891]],
    ['format.addCommas', ['-1234']],
    ['format.addCommas', ['abc']],
    ['format.addCommas', [null]],
    ['format.toCamelCase', ['border-top-color', true]],
    ['format.normalizeCssArray', [[5, 10]]],
    ['format.encodeHTML', ['<a href="x">&\'']],
    ['format.formatTpl', ['{a}: {b} {c}', {$vars: ['name', 'value', 'x'], name: 'n<', value: 3, x: null}, true]],
    ['format.formatTpl', ['{a0}/{a1}', [{$vars: ['name'], name: 'p'}, {$vars: ['name'], name: 'q'}]]],
    ['format.getTooltipMarker', ['#f00', 'top:1px']],
    ['format.getTooltipMarker', [{color: '#f00', type: 'subItem', renderMode: 'richText', markerId: 'm'}]],
    ['format.formatTime', ['yyyy-MM-dd hh:mm:ss SSS', 1600000000123, true]],
    ['format.formatTime', ['M/d/yy h:m:s', '2020-01-02T03:04:05Z', true]],
    ['format.formatTime', ['month', 1600000000123, true]],
    ['format.capitalFirst', ['echarts']],
    ['time.parse', ['2020-09-13T12:26:40Z']],
    ['time.format', [1600000000123, '{yyyy}-{MM}-{dd} {HH}:{mm}:{ss}.{SSS} {MMM} {ee} {a}', true, 'EN']],
    ['time.format', ['2020-09-13T12:26:40Z', '{MMMM}{eeee}', true, 'ZH']],
    ['time.roundTime', [1600000000123, 'hour', true]],
    ['number.linearMap', [5, [0, 10], [100, 200]]],
    ['number.linearMap', [15, [0, 10], [100, 200], true]],
    ['number.linearMap', [15, [0, 10], [100, 200]]],
    ['number.round', [1.23456, 2]],
    ['number.round', [1.5, 3, true]],
    ['number.round', [0.1 + 0.2]],
    ['number.asc', [[3, 1, 2]]],
    ['number.getPrecision', [0.125]],
    ['number.getPrecisionSafe', [1.5e-7]],
    ['number.getPixelPrecision', [[0, 10], [0, 300]]],
    ['number.getPercentWithPrecision', [[1, 1, 1], 0, 2]],
    ['number.parsePercent', ['20%', 50]],
    ['number.parsePercent', ['center', 50]],
    ['number.parsePercent', [7, 50]],
    ['number.remRadian', [-1]],
    ['number.isRadianAroundZero', [1e-5]],
    ['number.quantity', [345]],
    ['number.quantityExponent', [0.0345]],
    ['number.nice', [47]],
    ['number.nice', [47, true]],
    ['number.quantile', [[1, 2, 3, 4], 0.5]],
    ['number.isNumeric', [' -123 ']],
    ['number.isNumeric', ['12px']],
    ['number.numericToNumber', ['2e3']],
    ['graphic.clipPointsByRect', [[[5, 5], [30, -4]], {x: 0, y: 0, width: 20, height: 10}]],
    ['graphic.clipRectByRect', [{x: -5, y: 2, width: 20, height: 20}, {x: 0, y: 0, width: 10, height: 10}]],
    ['graphic.clipRectByRect', [{x: 50, y: 2, width: 20, height: 20}, {x: 0, y: 0, width: 10, height: 10}]],
    ['color.parse', ['rgba(1,2,3,0.5)']],
    ['color.lift', ['#5070dd', 0.3]],
    ['color.lift', ['#5070dd', -0.3]],
    ['color.toHex', ['rgb(80, 112, 221)']],
    ['color.fastLerp', [0.25, [[0, 0, 0, 1], [100, 200, 40, 0]]]],
    ['color.lerp', [0.5, ['#000', '#fff', 'red']]],
    ['color.modifyHSL', ['#5070dd', 120, null, '50%']],
    ['color.modifyAlpha', ['red', 0.25]],
    ['color.stringify', [[1, 2, 3, 0.5], 'rgba']],
    ['color.stringify', [[1, 2, 3], 'rgb']],
    ['color.lum', ['#5070dd', 1]],
    ['color.liftColor', ['#5070dd']],
    ['version', []],
];

const results = calls.map(([name, args]) => {
    const [space, member] = name.split('.');
    let own = JSON.parse(JSON.stringify(args));
    if (name === 'time.roundTime') {
        own = [new Date(args[0]), ...args.slice(1)];
    }
    let result = member ? echarts[space][member](...own) : echarts[space];
    if (result instanceof Date) {
        result = result.getTime();
    }
    else if (result instanceof echarts.graphic.BoundingRect) {
        const {x, y, width, height} = result;
        result = {x, y, width, height};
    }
    return [name, args, result === undefined ? null : result];
});
const file = path.join(__dirname, '..', 'rust', 'crates', 'ffi', 'tests', 'fixtures', 'helpers.json');
fs.mkdirSync(path.dirname(file), {recursive: true});
fs.writeFileSync(file, '[\n' + results.map(result => JSON.stringify(result)).join(',\n') + '\n]\n');
