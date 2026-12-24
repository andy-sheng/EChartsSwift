#!/usr/bin/env node
/*
 * Oracle/dump-interactions.js
 *
 * The oracle for what a chart looks like AFTER something happened to it: a second `setOption`, a
 * highlight, a selection, a mouse move, a resize. `dump-displaylist.js` records a first paint only.
 *
 * Every scenario of `interactions.json` is a list of steps. A step is one of
 *
 *   { "option": {...}, "notMerge": true? }
 *   { "action": { "type": "highlight", ... } }
 *   { "mouse": ["mousemove", x, y] }
 *   { "resize": [width, height] }
 *
 * After each step the animations run to their end, on a clock of this script, and the display list
 * is recorded. The scenarios use short durations, because the Swift test
 * (Tests/EChartsKitTests/InteractionGoldenTests.swift) has to wait for its animations.
 *
 * A row is one element in paint order, without the values that are at their default. 0 stands for the
 * row at the same place of the step before.
 *
 *   k      'path', 'text' (one line of it) or 'image'          cs   current states
 *   d      path commands in pixels, transform included          text, at  the text and its place
 *   fill, stroke    [r, g, b, a], or a gradient as a string     lw, op, dash, font, z, z2, off
 *
 * Usage:
 *   node dump-interactions.js                 # fixtures/interactions.json
 *   node dump-interactions.js in.json out.json
 *
 * The echarts build is found as described in README.md.
 */

'use strict';

const fs = require('fs');
const path = require('path');

const input = process.argv[2] || path.join(__dirname, 'interactions.json');
const output = process.argv[3] || path.join(__dirname, 'fixtures', 'interactions.json');

// ---- a clock and random numbers that give the same result every time ----

let clock = 1700000000000;
const RealDate = Date;
global.Date = class extends RealDate {
  constructor(...args) { args.length ? super(...args) : super(clock); }
  static now() { return clock; }
};
global.setTimeout = global.setInterval = global.setImmediate = () => 0;
let seed = 1;
Math.random = () => (seed = seed * 16807 % 2147483647) / 2147483647;

const STEP = 5;        // ms between two frames
const MAX_FRAMES = 400;

function loadECharts() {
  if (process.env.ECHARTS_DIST) return require(process.env.ECHARTS_DIST);
  const pinned = path.join(__dirname, '..', 'upstream', 'echarts', 'dist', 'echarts.js');
  return require(fs.existsSync(pinned) ? pinned : 'echarts');
}
const echarts = loadECharts();
// Without a DOM echarts takes itself for a server and leaves out axis pointers and series warnings.
echarts.env.node = false;
// The scenarios provoke warnings on purpose.
console.warn = console.error = () => {};

// ---- one row per element ----

const round = (v) => {
  if (!isFinite(v)) return null;
  const r = Math.round(v * 100) / 100;
  return r === 0 ? 0 : r;
};

function pathCommands(el, withTransform) {
  if (!el.path) el.createPathProxy();
  el.path.beginPath();
  el.buildPath(el.path, el.shape, false);
  const m = withTransform && el.transform || [1, 0, 0, 1, 0, 0];
  const px = (x, y) => round(m[0] * x + m[2] * y + m[4]) + ' ' + round(m[1] * x + m[3] * y + m[5]);
  const scale = Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2]));
  const turn = Math.atan2(m[1], m[0]);
  const out = [];
  const points = (op) => (...a) => {
    const list = [];
    for (let i = 0; i < a.length; i += 2) list.push(px(a[i], a[i + 1]));
    out.push(op + list.join(' '));
  };
  el.path.rebuildPath({
    moveTo: points('M'),
    lineTo: points('L'),
    bezierCurveTo: points('C'),
    quadraticCurveTo: points('Q'),
    arc(cx, cy, r, start, end, counterClockwise) {
      out.push('A' + [px(cx, cy), round(r * scale), round(start + turn), round(end + turn), counterClockwise ? 1 : 0].join(' '));
    },
    ellipse(cx, cy, rx, ry, rotation, start, end, counterClockwise) {
      out.push('E' + [px(cx, cy), round(rx * scale), round(ry * scale), round(rotation + turn), round(start), round(end), counterClockwise ? 1 : 0].join(' '));
    },
    rect(x, y, w, h) { out.push('R' + [px(x, y), px(x + w, y + h)].join(' ')); },
    closePath() { out.push('Z'); }
  }, 1);
  return out.join('');
}

function paint(value) {
  if (value == null || value === 'none' || value === '') return undefined;
  if (typeof value === 'string') {
    const rgba = echarts.color.parse(value);
    return rgba ? rgba.map((v) => Math.round(v * 100) / 100) : value;
  }
  return value.colorStops
    ? value.type + value.colorStops.map((s) => ' ' + round(s.offset) + ' ' + (echarts.color.parse(s.color) || []).map(round).join(',')).join('')
    : 'pattern';
}

function row(el) {
  const s = el.style || {};
  const out = { k: el.buildPath ? 'path' : el.type === 'tspan' ? 'text' : el.type };
  const set = (key, value, byDefault) => {
    if (value !== undefined && value !== byDefault) out[key] = value;
  };
  if (el.buildPath) {
    set('d', pathCommands(el, true), '');
  }
  else if (el.type === 'tspan') {
    const m = el.transform || [1, 0, 0, 1, 0, 0];
    out.text = s.text == null ? '' : String(s.text);
    out.at = [m[0] * s.x + m[2] * s.y + m[4], m[1] * s.x + m[3] * s.y + m[5], Math.atan2(m[1], m[0])].map(round);
    set('font', s.font);
    set('align', s.textAlign || 'left', 'left');
    set('base', s.textBaseline || 'alphabetic', 'alphabetic');
  }
  // An image can have both in its style, but it does not draw them.
  set('fill', out.k === 'image' ? undefined : paint(s.fill));
  const stroke = out.k === 'image' ? undefined : paint(s.stroke);
  if (stroke !== undefined && s.lineWidth !== 0) {
    out.stroke = stroke;
    set('lw', round(s.lineWidth == null ? 1 : s.lineWidth), 1);
    set('dash', s.lineDash && s.lineDash !== 'solid' ? String(s.lineDash) : undefined);
  }
  set('op', round(s.opacity == null ? 1 : s.opacity), 1);
  set('blur', round(s.shadowBlur || 0), 0);
  set('z', el.z, 0);
  set('z2', el.z2, 0);
  set('off', !!el.invisible, false);
  set('cs', ((el.type === 'tspan' ? el.parent : el).currentStates || []).join(' '), '');
  const clip = (el.__clipPaths || []).map((c) => pathCommands(c, true)).join('|');
  set('clip', clip, '');
  return out;
}

// ---- run ----

const file = JSON.parse(fs.readFileSync(input, 'utf8'));
for (const name in file.maps || {}) echarts.registerMap(name, file.maps[name]);

const lines = [];
for (const scenario of file.scenarios) {
  seed = 1;
  const chart = echarts.init(null, null, { renderer: 'svg', ssr: true, width: 600, height: 400 });
  chart._ssr = false;
  const zr = chart.getZr();
  let before = [];
  const steps = scenario.steps.map((step) => {
    if (step.option) chart.setOption(JSON.parse(JSON.stringify(step.option)), step.notMerge === true);
    else if (step.action) chart.dispatchAction(Object.assign({}, step.action));
    else if (step.mouse) {
      const [type, zrX, zrY] = step.mouse;
      zr.handler.dispatch(type, { type, zrX, zrY, preventDefault() {}, stopPropagation() {} });
    }
    else if (step.resize) chart.resize({ width: step.resize[0], height: step.resize[1] });
    let frames = 0;
    do {
      zr.animation.update();
      clock += STEP;
    } while (!zr.animation.isFinished() && ++frames < MAX_FRAMES);
    if (frames >= MAX_FRAMES) throw new Error(scenario.name + ': an animation does not end');
    zr.animation.update();
    const rows = zr.storage.getDisplayList(true).map((el) => JSON.stringify(row(el)));
    const lines = rows.map((text, i) => text === before[i] ? '0' : text);
    before = rows;
    return '    [\n      ' + lines.join(',\n      ').replace(/0,\n      (?=0)/g, '0, ') + '\n    ]';
  });
  chart.dispose();
  lines.push('  ' + JSON.stringify(scenario.name) + ': [\n' + steps.join(',\n') + '\n  ]');
}
fs.writeFileSync(output, '{\n  "echartsVersion": ' + JSON.stringify(echarts.version) + ',\n' + lines.join(',\n') + '\n}\n');
console.log(output + ': ' + lines.length + ' scenarios');
