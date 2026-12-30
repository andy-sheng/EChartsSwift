'use strict';
/*
 * Loads the pinned bundle of ZRender or ECharts with access to everything inside of it, also what it does not
 * export: `load('zrender')('Animator')`.
 *
 * The time stands still and only moves with `clock.now`, so animations are the same in every run. With `clock.tick`, each
 * reading of the time takes so many milliseconds, which add up in `clock.ahead`. Two of them measure what is left of the
 * budget of a frame, so the tick decides how many parts of a progressive rendering a frame has.
 */

const fs = require('fs');
const path = require('path');
const vm = require('vm');

const clock = {now: 0, tick: 0, ahead: 0};

class FixedDate extends Date {
    constructor(...args) {
        const now = args.length ? undefined : FixedDate.now();
        super(...(args.length ? args : [now]));
        this.now = now;
    }
    /** A date has whole milliseconds, but a tick can be less than one. */
    getTime() {
        return this.now === undefined ? super.getTime() : this.now;
    }
    valueOf() {
        return this.getTime();
    }
    static now() {
        const now = clock.now + clock.ahead;
        clock.ahead += clock.tick;
        return now;
    }
}

/**
 * The bundle is the release, and the pinned commit, which the crates are ported from, is some days newer. These are its
 * changes that a case has met: `[code of the release, code of the pinned commit]`. The others are listed by
 * `git diff 6.1.0 HEAD -- src` in `upstream/echarts`.
 */
const CHANGES_SINCE_RELEASE = {
    echarts: [
        // component/helper/BrushController.ts, `updateCovers`
        ['merge(clone(DEFAULT_BRUSH_OPT), coverConfig, true)', 'merge(clone(this._brushOption || DEFAULT_BRUSH_OPT), coverConfig, true)'],
        ['coverConfigList = map(coverConfigList, function (coverConfig) {', 'coverConfigList = map(coverConfigList, (coverConfig) => {']
    ]
};

function load(name) {
    const file = path.join(__dirname, '..', 'upstream', name, 'dist', name + '.js');
    let source = fs.readFileSync(file, 'utf8');
    for (const [released, pinned] of CHANGES_SINCE_RELEASE[name] || []) {
        if (source.split(released).length !== 2) {
            throw new Error('Not exactly once in ' + file + ': ' + released);
        }
        source = source.replace(released, () => pinned);
    }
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
