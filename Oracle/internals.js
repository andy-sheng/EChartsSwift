'use strict';
/*
 * Loads the pinned bundle of ZRender or ECharts with access to everything inside of it, also what it does not
 * export: `load('zrender')('Animator')`.
 *
 * The time stands still and only moves with `clock.now`, so animations are the same in every run.
 */

const fs = require('fs');
const path = require('path');
const vm = require('vm');

const clock = {now: 0};

class FixedDate extends Date {
    constructor(...args) {
        super(...(args.length ? args : [clock.now]));
    }
    static now() {
        return clock.now;
    }
}

function load(name) {
    const file = path.join(__dirname, '..', 'upstream', name, 'dist', name + '.js');
    const source = fs.readFileSync(file, 'utf8');
    // The bundle is one function with all modules in it. Its last statement marks the exports as a module.
    const end = source.lastIndexOf('Object.defineProperty(exports, \'__esModule\'');
    if (end < 0) {
        throw new Error('Unexpected end of ' + file);
    }
    const code = source.slice(0, end) + 'exports.__inside = function (__name) { return eval(__name); };\n' + source.slice(end);
    const module = {exports: {}};
    const run = vm.runInThisContext(
        '(function (module, exports, Date) {' + code + '\n})', {filename: file});
    run(module, module.exports, FixedDate);
    return module.exports.__inside;
}

module.exports = {load, clock};
