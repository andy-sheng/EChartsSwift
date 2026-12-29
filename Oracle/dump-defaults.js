'use strict';
/*
 * Writes the default options of ECharts, its design tokens and its dark theme as JSON files for the Rust port, which
 * includes them. Run it after a new version of ECharts has been checked out. See README.md.
 *
 *     node Oracle/dump-defaults.js
 */

const fs = require('fs');
const path = require('path');
const {load} = require('./internals');

const OUT = process.env.OUT || path.join(__dirname, '..', 'rust', 'crates', 'echarts', 'src', 'defaults');
const inside = load('echarts');

const functions = [];
function check(value, where) {
    if (typeof value === 'function') {
        functions.push(where);
    }
    else if (value && typeof value === 'object') {
        for (const key of Object.keys(value)) {
            check(value[key], `${where}.${key}`);
        }
    }
}
function write(name, value) {
    check(value, name);
    // 1e999 is read as Infinity.
    const text = JSON.stringify(value, (_, v) => (v === Infinity ? '__Infinity__' : v), 1);
    fs.writeFileSync(path.join(OUT, name + '.json'), text.replace(/"__Infinity__"/g, '1e999') + '\n');
}

fs.rmSync(OUT, {recursive: true, force: true});
fs.mkdirSync(OUT, {recursive: true});

write('tokens', inside('tokens'));
write('globalDefault', inside('globalDefault'));
// `theme/dark.ts`
write('theme.dark', inside('theme'));

const ComponentModel = inside('ComponentModel');
for (const mainType of ComponentModel.getAllClassMainTypes()) {
    for (const clazz of ComponentModel.getClassesByMainType(mainType)) {
        const option = clazz.prototype && clazz.prototype.defaultOption || clazz.defaultOption;
        if (option) {
            write(clazz.type, option);
        }
    }
}

console.log(`${fs.readdirSync(OUT).length} files`);
if (functions.length) {
    console.log('Functions, which have to be written in Rust:\n  ' + functions.join('\n  '));
}
