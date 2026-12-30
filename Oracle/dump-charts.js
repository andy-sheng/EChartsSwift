#!/usr/bin/env node
'use strict';
/*
 * Runs charts in the real ECharts and records every frame, for rust/crates/echarts/tests/charts.rs. See README.md.
 * Every file of Oracle/charts has its own output, rust/crates/echarts/tests/fixtures/charts/<file>.jsonl.
 *
 *     node Oracle/dump-charts.js                     the cases in Oracle/charts
 *     node Oracle/dump-charts.js line bar            only these files of Oracle/charts
 *     DEMOS='official-(line|bar)' OUT=/tmp/x.jsonl node Oracle/dump-charts.js
 *                                                    the examples of the gallery (assets/examples) whose names match
 *     SWEEP=pointer DEMOS=. OUT=/tmp/x.jsonl node Oracle/dump-charts.js
 *                                                    … and what they do when the pointer uses them, see `usePointer`
 *     SWEEP=dark DEMOS=. OUT=/tmp/x.jsonl node Oracle/dump-charts.js
 *                                                    … with the theme `dark`, decals and the Chinese locale
 *
 *     INTERVALS=3 DEMOS=transition OUT=/tmp/x.jsonl node Oracle/dump-charts.js
 *                                                    the same, and calls what an example has given to `setInterval` three times
 *
 * A line of the output is one case: {name, width, height, steps, frames}, and {tiles} if there are decals. A step is one of
 *     ['setOption', option, opts], ['resize', width, height, opts], ['dispatchAction', payload, opt],
 *     ['setTheme', theme, opts], ['mouse', name, x, y, more], ['pinch', x, y, scale], ['frame', milliseconds],
 *     ['timers', milliseconds], ['dataView', 'refresh', content], ['dataView', 'close'],
 *     ['convert', method, finder, value, opt], ['registerMap', name, definition, specialAreas],
 *     ['appendData', params], ['on', event, query, index of the handler in `calls`], ['clock', tick],
 *     ['showLoading', name, cfg], ['hideLoading'], ['clear'], ['dispose'],
 *     ['chart', index], ['group', name], ['connect', name], ['connectCharts', indices], ['disconnect', name]
 * where `more` can have other members of the event, like {zrDelta: 1, shiftKey: true}, `timers` lets the time pass and
 * calls what `setTimeout` has scheduled for it (nothing else does), `dataView` presses a button of the data view of the
 * toolbox after its content has been changed, `convert` calls a method of the chart like `convertToPixel`, `containPixel`,
 * `getVisual` or `getOption`, whose result is recorded with the events, `clock` lets each reading of the time take so many
 * milliseconds from now on (a frame of a progressive rendering has one part with 1 and four parts with 0.3; without this
 * step, all parts are in the first frame),
 * and every `frame` has a record of what is painted, of the events of the chart, and of the attributes of its element.
 *
 * A handler of an element, like `onclick`, or of `chart.on` has its calls in `calls`, each with the steps that it takes
 * itself.
 *
 * A case of Oracle/charts can also have `queries`, a list of [event, query] for `chart.on`, `events`, the names of events
 * that are recorded in addition to `EVENTS`, `customSeries`, functions for `registerCustomSeries`, `transforms`, a list
 * for `registerTransform`, and `locales`, objects for `registerLocale` by their names, which are registered before the chart
 * is created. `charts` is a list of further charts, {width, height, left, top, theme, locale}, where `left` and `top` are the
 * place on the page, which the case also has for its own one. A step `chart` tells which one the next steps are for, and
 * `others` of a frame has the frames of the further ones.
 *
 * A case with `throws: true` is one where a step ends with an exception. Its record has the message as `throws`, and no
 * frames: there is nothing to compare with, but the test takes the steps too.
 */

process.env.TZ = 'America/New_York';

const fs = require('fs');
const path = require('path');
const vm = require('vm');
const {load, clock} = require('./internals');

// For the maps that are an SVG
global.DOMParser = require('./dom').DOMParser;

// The random numbers are the same in every case, and in the test. The bundle keeps the function when it is loaded.
let seed = 1;
Math.random = () => (seed = seed * 48271 % 2147483647) / 2147483647;

const inside = load('echarts');
// Only the steps of a case move the animations and fire the timers.
inside('requestAnimationFrame$1 = function () {}');
let timers = [];
let timerId = 0;
const {setTimeout, clearTimeout} = global;
function installTimers() {
    timers = [];
    global.setTimeout = (callback, delay) => {
        timers.push({id: ++timerId, at: clock.now + (delay || 0), callback});
        return timerId;
    };
    global.clearTimeout = id => {
        timers = timers.filter(timer => timer.id !== id);
    };
}

const env = inside('env');
const getECData = inside('getECData');

const STYLE_KEYS = [
    'fill', 'stroke', 'lineWidth', 'opacity', 'fillOpacity', 'strokeOpacity', 'shadowBlur', 'shadowColor', 'shadowOffsetX',
    'shadowOffsetY', 'lineDash', 'lineDashOffset', 'lineCap', 'lineJoin', 'miterLimit', 'strokeFirst', 'strokeNoScale',
    'text', 'x', 'y', 'font', 'textAlign', 'textBaseline', 'image', 'width', 'height', 'blend'
];

const EVENTS = [
    'click', 'mouseover', 'mouseout', 'highlight', 'downplay', 'selectchanged', 'legendselectchanged', 'legendselected',
    'legendunselected', 'legendselectall', 'legendinverseselect', 'datazoom', 'showtip', 'hidetip', 'updated', 'finished',
    'globalcursortaken', 'restore', 'magictypechanged', 'dataviewchanged', 'brush', 'brushselected', 'brushend',
    'timelinechanged', 'timelineplaychanged', 'axisbreakchanged',
    'geoselectchanged', 'geoselected', 'geounselected', 'georoam'
];

/** What is recorded of the parameters of an event in addition to `argument`. The test has the same list. */
const EVENT_KEYS = {
    click: ['info', 'break'],
    datazoom: ['start', 'end', 'startValue', 'endValue', 'dataZoomId', 'batch'],
    globalcursortaken: ['key', 'brushOption', 'dataZoomSelectActive'],
    // (Not `newOption`, into which upstream writes while it is merged)
    magictypechanged: ['currentType', 'newTitle', 'featureName'],
    brush: ['brushId', 'command', 'areas'],
    brushend: ['brushId', 'areas'],
    brushselected: ['batch'],
    timelinechanged: ['currentIndex'],
    timelineplaychanged: ['playState'],
    axisbreakchanged: ['fromAction', 'breaks'],
    geoselectchanged: ['selected', 'allSelected'],
    geoselected: ['selected', 'allSelected'],
    geounselected: ['selected', 'allSelected'],
    georoam: ['geoId', 'seriesId', 'dx', 'dy', 'zoom', 'originX', 'originY']
};

/** As much of an element of a page as the toolbox needs */
class PageElement {
    constructor(name) {
        this.name = name;
        this.style = {};
        this.children = [];
        this.listeners = {};
    }
    appendChild(child) {
        this.children.push(child);
    }
    addEventListener(name, listener) {
        this.listeners[name] = listener;
    }
}

/**
 * The canvas for the tile of a decal. The paths that are drawn into it are its record. Texts are measured with the table of
 * ZRender, because there is no context as long as a canvas has no size.
 */
class TileCanvas {
    getContext() {
        const {width, height} = this;
        this.tile = {width, height, scene: []};
        return width && {
            clearRect() {},
            fillRect: function (...rect) {
                this.brush([7, ...rect], {fill: this.fillStyle});
            },
            brush: (path, {fill, stroke, lineWidth}) => {
                this.tile.scene.push({path, fill, stroke, lineWidth: stroke && lineWidth});
            }
        };
    }
    // `getConnectedDataURL` paints the images of the charts into one, with an instance of ZRender.
    addEventListener() {}
    toDataURL(type) {
        const {width, height, painted} = this.painter;
        const image = {type, width, height, charts: []};
        for (const [{type, style}] of painted) {
            if (type === 'image') {
                image.charts.push({...JSON.parse(style.image.toDataURL()).charts[0], x: style.x, y: style.y});
            }
            else {
                image.connectedBackgroundColor = style.fill;
            }
        }
        return JSON.stringify(image);
    }
}
/**
 * As much of a canvas as the layer of a heatmap on a geo needs: images on it have only an alpha channel. A shadow is a
 * Gaussian blur, computed like `HeatmapLayer.rs` does it, because every browser does it in another way. So the comparison
 * is about where the points are and which opacity and color they have.
 */
class PixelCanvas {
    set width(width) {
        this.size = [Math.trunc(width), 0];
        this.alphas = null;
    }
    get width() {
        return this.size[0];
    }
    set height(height) {
        this.size[1] = Math.trunc(height);
        this.alphas = new Uint8Array(this.size[0] * this.size[1]);
    }
    get height() {
        return this.size[1];
    }
    getContext() {
        return this;
    }
    clearRect() {}
    beginPath() {}
    closePath() {}
    arc(...arc) {
        this.circle = arc;
    }
    fill() {
        const [d] = this.size;
        const [cx, cy, radius] = this.circle;
        const r = cx + this.shadowOffsetX;
        let alphas = Array.from({length: d * d}, (_, i) =>
            Math.min(Math.max(radius + 0.5 - Math.hypot(i % d + 0.5 - r, Math.floor(i / d) + 0.5 - cy), 0), 1));
        const deviation = this.shadowBlur / 2;
        if (deviation > 0) {
            const reach = Math.ceil(deviation * 3);
            const weights = Array.from({length: reach + 1}, (_, i) => Math.exp(-(i * i) / (2 * deviation * deviation)));
            const sum = weights[0] + 2 * weights.slice(1).reduce((all, weight) => all + weight, 0);
            const kernel = weights.map(weight => weight / sum);
            const blurRows = from => Array.from({length: d * d}, (_, i) => {
                const [x, y] = [Math.floor(i / d), i % d];
                let blurred = 0;
                for (let k = Math.max(x - reach, 0); k <= Math.min(x + reach, d - 1); k++) {
                    blurred += from[y * d + k] * kernel[Math.abs(k - x)];
                }
                return blurred;
            });
            alphas = blurRows(blurRows(alphas));
        }
        this.alphas = alphas;
    }
    set globalAlpha(alpha) {
        if (alpha >= 0 && alpha <= 1) {
            this.opacity = alpha;
        }
    }
    drawImage(brush, x, y) {
        const [width, height] = this.size;
        const [d] = brush.size;
        const [left, top] = [Math.floor(x), Math.floor(y)];
        const [right, bottom] = [x - left, y - top];
        const at = (bx, by) => (bx >= 0 && by >= 0 && bx < d && by < d ? brush.alphas[by * d + bx] : 0);
        for (let py = Math.max(top, 0); py < Math.min(top + d + 1, height); py++) {
            for (let px = Math.max(left, 0); px < Math.min(left + d + 1, width); px++) {
                const [bx, by] = [px - left, py - top];
                const alpha = Math.round(((at(bx, by) * (1 - right) + at(bx - 1, by) * right) * (1 - bottom)
                    + (at(bx, by - 1) * (1 - right) + at(bx - 1, by - 1) * right) * bottom) * this.opacity * 255);
                const i = py * width + px;
                this.alphas[i] = Math.round(alpha + this.alphas[i] * (255 - alpha) / 255);
            }
        }
    }
    getImageData() {
        const data = new Uint8ClampedArray(this.alphas.length * 4);
        this.alphas.forEach((alpha, i) => (data[i * 4 + 3] = alpha));
        return {data};
    }
    putImageData({data}) {
        this.pixels = data;
    }
    /** The size, a checksum, and some of the pixels as `#rrggbbaa`, which tell more about a difference */
    summary() {
        const pixels = this.pixels || [];
        const samples = [];
        let hash = 0;
        for (let i = 0; i < pixels.length; i += 4) {
            hash = (Math.imul(hash, 31) + pixels.slice(i, i + 4).reduce((all, byte) => all * 256 + byte, 0)) >>> 0;
            if (i / 4 % 1009 === 0) {
                samples.push(Buffer.from(pixels.slice(i, i + 4)).toString('hex'));
            }
        }
        return {width: this.width, height: this.height, hash: hash.toString(16), samples: samples.join(' ')};
    }
}
const heatmapLayer = inside('HeatmapLayer').prototype;
const updateLayer = heatmapLayer.update;
heatmapLayer.update = function (...args) {
    this.canvas = new PixelCanvas();
    this._brushCanvas = new PixelCanvas();
    return updateLayer.apply(this, args);
};

const brushSingle = inside('brushSingle');
inside('(function (brush) { brushSingle = brush; })')((ctx, el) => {
    if (!ctx.brush) {
        return brushSingle(ctx, el);
    }
    el.innerBeforeBrush();
    if (el.type === 'image') {
        const {x, y, width, height, image} = el.style;
        return ctx.brush([x, y, width, height], {fill: image});
    }
    const proxy = el.getUpdatedPathProxy();
    ctx.brush(Array.from(proxy.data.slice(0, proxy.len())), el.style);
});

/** The element of the chart in a page. It reports what the toolbox does with the page, and presses its buttons. */
class Page extends PageElement {
    constructor({height, left = 0, top = 0}, report) {
        super('div');
        this.clientHeight = height;
        this.place = {left, top};
        this.report = report;
    }
    getBoundingClientRect() {
        const {left, top} = this.place;
        return {left, top, right: left + this.chart.getWidth(), bottom: top + this.chart.getHeight()};
    }
    /** For the frame: `role` and `aria-label` */
    setAttribute(name, value) {
        if (name !== '_echarts_instance_') {
            this.attributes = {...this.attributes, [name]: value};
        }
    }
    appendChild(root) {
        const [header, main, buttons] = root.children;
        const [close, refresh] = buttons.children.slice().reverse();
        const [textarea] = main.children;
        this.view = {main, textarea, close, refresh};
        this.report('showDataView', {
            title: header.innerHTML,
            text: textarea && textarea.value,
            html: main.innerHTML,
            closeText: close.innerHTML,
            refreshText: refresh && refresh.innerHTML,
            colors: [
                root.style.backgroundColor, header.style.color,
                ...(textarea ? [textarea.style.backgroundColor, textarea.style.borderColor] : []),
                .../background-color:(.*);color:(.*)$/.exec(close.style.cssText).slice(1)
            ]
        });
    }
    removeChild() {
        this.view = null;
        this.report('hideDataView', {});
    }
    press(button, content) {
        const {main, textarea} = this.view;
        if (content != null) {
            Object.assign(textarea || main, {[textarea ? 'value' : 'innerHTML']: content});
        }
        this.view[button].listeners.click();
    }
    install() {
        const {report} = this;
        const openLink = (link, target) => report('openLink', {link, target});
        global.MouseEvent = class {};
        // See `windowOpen` of `util/format.ts`
        global.window = {
            open: (link, target) => (link === undefined
                ? {location: {set href(url) { openLink(url, '_blank'); }}} : openLink(link, target))
        };
        global.document = {
            createElement(name) {
                if (name === 'canvas') {
                    return new TileCanvas();
                }
                const element = new PageElement(name);
                // The link to the image of `saveAsImage`
                element.dispatchEvent = () => report('saveAsImage', {name: element.download, ...JSON.parse(element.href)});
                return element;
            }
        };
    }
    uninstall() {
        delete global.MouseEvent;
        delete global.window;
        delete global.document;
    }
}

class RecordingPainter {
    constructor(root, storage, opts) {
        if (root instanceof TileCanvas) {
            this.canvas = root;
            root.painter = this;
        }
        this.storage = storage;
        this.width = opts.width;
        this.height = opts.height;
        this.type = 'canvas';
        this.dpr = 1;
    }
    getType() {
        return 'canvas';
    }
    getWidth() {
        return this.width;
    }
    getHeight() {
        return this.height;
    }
    getViewportRoot() {
        return this.canvas;
    }
    setBackgroundColor(color) {
        this.background = color;
    }
    resize(width, height) {
        this.width = width;
        this.height = height;
    }
    clear() {}
    dispose() {}
    /** Motion blur: what the chart does with the layers is in the frame, if it does anything. */
    configLayer(zlevel, config) {
        (this.layers = this.layers || []).push([zlevel, {...config}]);
    }
    getLayer(zlevel) {
        return {
            clear: () => {
                (this.layers = this.layers || []).push([zlevel, 'clear']);
            }
        };
    }
    refresh() {
        const list = this.storage.getDisplayList(true);
        this.painted = list.map(el => {
            const painted = el.shouldBePainted(this.width, this.height, true, true);
            // The parts of a compound path are no longer dirty.
            painted && el.afterBrush && el.afterBrush();
            el.__dirty = 0;
            return [el, painted];
        });
    }
    refreshHover() {}
    getRenderedCanvas({backgroundColor, pixelRatio}) {
        const elements = this.storage.getDisplayList(true).length;
        const [width, height] = [this.width * pixelRatio, this.height * pixelRatio];
        const charts = [{x: 0, y: 0, backgroundColor, pixelRatio, elements}];
        return {toDataURL: type => JSON.stringify({type, width, height, charts})};
    }
}

/** Short, and without what JSON does not have */
function number(value) {
    const rounded = Math.round(value * 1e6) / 1e6;
    // (The product may be infinite if the value is not.)
    return isFinite(rounded) ? rounded : isFinite(value) ? value : String(value);
}

/** Callbacks of the option: what they have returned for which arguments, or for a `SESSION` the list of its calls. */
let calls;
/** The recorded functions of the option that are a `SESSION`, so that the same function stays the same. */
let sessions;
/** The number of frames of the case until now */
let frameCount;

/**
 * These functions get an object with methods, and what they do with it depends on the state of the chart. So each call is
 * recorded in its order as [parameters, [[method, arguments, result], …], returned value].
 */
const SESSION = ['renderItem', 'during'];

/** Where the steps go that are taken now: the list of the case, or the one of a call of a handler */
let taken;

/**
 * The calls of a handler `on…` of an element of the graphic component, as [event, element, steps, returned value], where
 * the steps are what it does with the chart. The element is `this` of the handler.
 */
function handlerCall(list, func, el, event) {
    const about = ({type, name}) => ({type, name: name === undefined ? '' : name});
    const outer = taken;
    taken = [];
    const element = {
        ...about(el), id: el.id, x: el.x, y: el.y, rotation: el.rotation, scaleX: el.scaleX, silent: el.silent, shape: el.shape
    };
    const {type, offsetX, offsetY, wheelDelta, target} = event;
    const call = [plain({type, offsetX, offsetY, wheelDelta, target: target && about(target)}), plain(element), taken, null];
    list.push(call);
    try {
        const result = func.call(el, event);
        call[3] = plain(result);
        return result;
    } finally {
        taken = outer;
    }
}

/** The different tiles of the decals of a case, as JSON. The elements that are filled with them have only their index. */
let tiles;

function color(value) {
    if (!value || !(value.image instanceof TileCanvas)) {
        return plain(value);
    }
    const {image, repeat, rotation, scaleX, scaleY} = value;
    const tile = JSON.stringify(plain(image.tile));
    if (!tiles.includes(tile)) {
        tiles.push(tile);
    }
    return {tile: tiles.indexOf(tile), repeat, rotation: number(rotation), scaleX, scaleY};
}

/**
 * Marks a callback that the test has, too, as `natives` in `rust/crates/echarts/tests/common/natives.rs`. It is for one
 * that is called too often for a table, or with functions.
 */
function native(name, callback) {
    callback.$native = name;
    return callback;
}

function argument(value, depth = 0) {
    if (value instanceof Date) {
        return value.getTime();
    }
    if (typeof value === 'number') {
        return number(value);
    }
    if (Array.isArray(value)) {
        return depth > 3 ? null : value.map(v => argument(v, depth + 1));
    }
    if (value instanceof PageElement) {
        // The host has only the content.
        return value.innerHTML;
    }
    if (value && typeof value === 'object') {
        // The core does not pass its objects, its elements and its events to a function of the option.
        if (depth > 3 || value.topTarget
            || ['GlobalModel', 'ExtensionAPI', 'Element'].some(name => value instanceof inside(name))) {
            return null;
        }
        const keys = ['componentType', 'seriesType', 'seriesIndex', 'seriesName', 'name', 'dataIndex', 'data', 'value', 'color',
            'dimensionNames', 'percent', 'axisValue', 'axisDim', 'axisIndex', 'level', 'current', 'total', 'index', 'count',
            'nameMap', 'yyyy', 'yy', 'MM', 'M', 'coord', 'time',
            'upperTimeUnit', 'lowerTimeUnit'];
        return Object.fromEntries(keys.filter(key => value[key] !== undefined && typeof value[key] !== 'function')
            .map(key => [key, argument(value[key], depth + 1)]));
    }
    return typeof value === 'function' || value === undefined ? null : value;
}

function session(func) {
    if (!sessions.has(func)) {
        const list = [];
        const id = calls.push({session: list}) - 1;
        const live = (...args) => {
            const api = args.pop();
            const methods = [];
            const call = [args.map(params => plain({...params, context: undefined})), methods, null];
            list.push(call);
            const recording = {};
            for (const name of Object.keys(api)) {
                recording[name] = (...given) => {
                    // What the method gets, before it can change it
                    const method = [name, option(given).json, null];
                    methods.push(method);
                    const result = api[name](...given);
                    if (result === api) {
                        method[2] = {$this: true};
                        return recording;
                    }
                    method[2] = name === 'getZr' ? null : plain(result);
                    return result;
                };
            }
            const returned = option(func(...args, recording));
            call[2] = returned.json === undefined ? null : returned.json;
            return returned.live;
        };
        sessions.set(func, {json: {$callback: id}, live});
    }
    return sessions.get(func);
}

function option(value, name) {
    if (typeof value === 'function' && SESSION.includes(name)) {
        return session(value);
    }
    if (typeof value === 'function' && value.$native) {
        return {json: {$native: value.$native}, live: value};
    }
    if (typeof value === 'function') {
        const id = calls.length;
        const table = [];
        calls.push(table);
        const known = new Map();
        const wrapped = function (...args) {
            if (args.length === 1 && args[0] && args[0].cancelBubble !== undefined) {
                calls[id] = calls[id].handler ? calls[id] : {handler: []};
                return handlerCall(calls[id].handler, value, this, args[0]);
            }
            const result = value.apply(this, args);
            if (name === 'project') {
                // Upstream gives the center of a region with its area as a third number, which is not a part of a point.
                args = args.map(point => Array.from(point).slice(0, 2));
            }
            const key = JSON.stringify(argument(args));
            // (A number is not rounded, because a delay with another last digit is another progress of the animation.)
            const returned = typeof result !== 'number' ? plain(result) : isFinite(result) ? result : {$number: String(result)};
            if (known.get(key) !== JSON.stringify(returned)) {
                // The same arguments can have another result later, for example if it depends on the size of the chart.
                table.push([argument(args), returned, ...(known.has(key) ? [frameCount] : [])]);
                known.set(key, JSON.stringify(returned));
            }
            return result;
        };
        return {json: {$callback: id}, live: wrapped};
    }
    if (typeof value === 'number') {
        return {json: isFinite(value) ? value : {$number: String(value)}, live: value};
    }
    if (value instanceof Date) {
        return {json: {$date: value.getTime()}, live: new (inside('Date'))(value.getTime())};
    }
    if (Object.prototype.toString.call(value) === '[object RegExp]') {
        return {json: {source: value.source, flags: value.flags}, live: value};
    }
    if (ArrayBuffer.isView(value)) {
        return {json: {$typed: Array.from(value, v => (isFinite(v) ? v : String(v)))}, live: value};
    }
    if (Array.isArray(value)) {
        const items = value.map(v => option(v));
        return {json: items.map(v => (v.json === undefined ? {$undefined: true} : v.json)), live: items.map(v => v.live)};
    }
    if (value && typeof value === 'object') {
        if (Object.getPrototypeOf(value) !== Object.prototype && !(value.colorStops)
            && Object.getPrototypeOf(value) && Object.getPrototypeOf(value).constructor.name !== 'Object') {
            throw new Error('not plain: ' + Object.getPrototypeOf(value).constructor.name);
        }
        const json = {};
        const live = {};
        for (const key of Object.keys(value)) {
            const member = option(value[key], key);
            // (A member that is undefined keeps the default value away.)
            json[key] = member.json === undefined ? {$undefined: true} : member.json;
            live[key] = member.live;
        }
        return {json, live};
    }
    return {json: value, live: value};
}

function plain(value) {
    if (typeof value === 'number') {
        return number(value);
    }
    if (value instanceof Date || value instanceof inside('Date')) {
        return value.getTime();
    }
    if (ArrayBuffer.isView(value)) {
        return Array.from(value, plain);
    }
    if (Array.isArray(value)) {
        return value.map(plain);
    }
    if (value && typeof value === 'object') {
        // (`__ec_primitive__` is the mark of an object that `clone` of ZRender does not copy.)
        return Object.fromEntries(Object.entries(value)
            .filter(([k, v]) => typeof v !== 'function' && v !== undefined && k !== '__ec_primitive__')
            .map(([k, v]) => [k, plain(v)]));
    }
    return value === undefined ? null : value;
}

function record([el, painted]) {
    const own = Object.prototype.hasOwnProperty.call(el, 'style') ? el.style : {};
    const defaults = Object.getPrototypeOf(own);
    const style = {};
    for (const key of STYLE_KEYS) {
        if (el.style[key] != null && el.style[key] !== defaults[key]) {
            const value = el.style[key];
            style[key] = key !== 'image' ? color(value) : value instanceof PixelCanvas ? value.summary() : 'image';
        }
        else if (el.style[key] == null && defaults[key] != null) {
            style[key] = null;
        }
    }
    const result = {
        type: ['tspan', 'image'].includes(el.type) ? el.type : 'path', painted: +painted,
        z: [el.zlevel, el.z, el.z2].map(number), style
    };
    if (el.transform) {
        result.transform = Array.from(el.transform, number);
    }
    if (result.type === 'path') {
        const proxy = el.getUpdatedPathProxy();
        result.path = Array.from(proxy.data.slice(0, proxy.len()), number);
    }
    if (el.silent) {
        result.silent = 1;
    }
    if (el.incremental) {
        result.incremental = el.incremental;
    }
    const states = el.currentStates || [];
    if (states.length) {
        result.states = states.slice();
    }
    const clips = (el.__clipPaths || []).map(clip => {
        const rect = clip.getBoundingRect();
        return [rect.x, rect.y, rect.width, rect.height].map(number);
    });
    if (clips.length) {
        result.clips = clips;
    }
    const {dataIndex, seriesIndex} = getECData(el);
    if (dataIndex != null) {
        result.data = [seriesIndex == null ? null : seriesIndex, dataIndex];
    }
    return result;
}

/**
 * Every call of an external transform is recorded in its order as [parameters, result]. The parameters are what
 * a transform can read with the functions of the sources.
 */
function recordTransform(external, transforms) {
    const list = transforms[external.type] = [];
    inside('registerExternalTransform')({
        ...external,
        transform(params) {
            const upstreamList = params.upstreamList.map(source => {
                const data = source.cloneRawData();
                return {
                    sourceFormat: source.sourceFormat, startIndex: data.length - source.count(), data,
                    dimensions: source.cloneAllDimensionInfo()
                };
            });
            const given = plain({upstreamList, config: params.config});
            const result = external.transform(params);
            list.push([given, option(result).json]);
            return result;
        }
    });
}

/** One chart, and `log`, what it has told since the last frame */
function createChart({width = 600, height = 400, left, top, theme, locale}, events, queries) {
    const own = {log: []};
    const page = own.page = new Page({height, left, top}, (what, about) => own.log.push([what, plain(about)]));
    page.install();
    // There is no DOM for the handler of its events. Without `node`, series are animated.
    env.node = true;
    const chart = own.chart = page.chart = inside('init$1')(page, theme, {renderer: 'canvas', width, height, locale});
    env.node = false;
    own.zr = chart.getZr();
    for (const event of [...EVENTS, ...events]) {
        chart.on(event, params => {
            const about = argument(params || {});
            delete about.data;
            for (const key of EVENT_KEYS[event] || []) {
                if (params[key] != null) {
                    about[key] = plain(params[key]);
                    if (key === 'batch') {
                        // The number in the id of a sender counts the objects that have been created.
                        about[key].forEach(item => item.from && (item.from = item.from.replace(/\d+$/, '')));
                    }
                }
            }
            own.log.push([event, about]);
        });
    }
    for (const [event, query] of queries) {
        chart.on(event, query, params => own.log.push([event, query, params.dataIndex]));
    }
    return own;
}

function recordFrame(own) {
    const {page, zr: {painter}} = own;
    // A copy, because animations write into the arrays.
    const frame = structuredClone({background: painter.background || null, list: painter.painted.map(record), log: own.log});
    if (painter.layers) {
        frame.layers = plain(painter.layers);
        painter.layers = null;
    }
    if (page.attributes) {
        frame.attributes = page.attributes;
    }
    own.log = [];
    return frame;
}

function runCase({
    name, width = 600, height = 400, left, top, theme, locale, locales = {}, queries = [], events = [], charts: others = [],
    customSeries = {}, transforms = [], steps, script, throws = false
}) {
    inside('registerPainter')('canvas', RecordingPainter);
    Object.assign(clock, {now: 1000000, tick: 0, ahead: 0});
    seed = 1;
    calls = [];
    sessions = new Map();
    tiles = [];
    installTimers();
    for (const name of Object.keys(locales)) {
        inside('registerLocale')(name, structuredClone(locales[name]));
    }
    const charts = [{width, height, left, top, theme, locale}, ...others].map(about => createChart(about, events, queries));
    let own = charts[0];
    own.page.install();
    const customSeriesJson = {};
    for (const name of Object.keys(customSeries)) {
        const {json, live} = session(customSeries[name]);
        customSeriesJson[name] = json;
        inside('registerCustomSeries')(name, live);
    }
    const transformCalls = {};
    transforms.forEach(external => recordTransform(external, transformCalls));
    const recorded = taken = [];
    const frames = [];
    frameCount = 0;
    const run = {
        registerTransform(external) {
            recordTransform(external, transformCalls);
        },
        chart(index) {
            taken.push(['chart', index]);
            own = charts[index];
            own.page.install();
        },
        group(name) {
            taken.push(['group', name]);
            own.chart.group = name;
        },
        connect(name) {
            taken.push(['connect', name]);
            inside('connect')(name);
        },
        connectCharts(indices) {
            taken.push(['connectCharts', indices]);
            inside('connect')(indices.map(index => charts[index].chart));
        },
        disconnect(name) {
            taken.push(['disconnect', name]);
            inside('disconnect')(name);
        },
        setOption(opt, opts) {
            const both = option(opt);
            taken.push(['setOption', both.json, opts || null]);
            own.chart.setOption(both.live, opts && structuredClone(opts));
        },
        resize(width, height, opts) {
            taken.push(opts ? ['resize', width, height, opts] : ['resize', width, height]);
            own.chart.resize({width, height, ...opts});
        },
        /** Every call of the handler is recorded as the list of the steps that it takes. */
        on(event, query, handler) {
            const list = [];
            taken.push(['on', event, query === undefined ? null : query, calls.push({listener: list}) - 1]);
            own.chart.on(event, query, function (...args) {
                const outer = taken;
                list.push(taken = []);
                try {
                    return handler.apply(this, args);
                } finally {
                    taken = outer;
                }
            });
        },
        dispatchAction(payload, opt) {
            taken.push(opt ? ['dispatchAction', payload, opt] : ['dispatchAction', payload]);
            own.chart.dispatchAction(structuredClone(payload), opt);
        },
        setTheme(theme, opts) {
            taken.push(opts ? ['setTheme', theme, opts] : ['setTheme', theme]);
            own.chart.setTheme(theme, opts);
        },
        showLoading(name, cfg) {
            taken.push(['showLoading', name || null, cfg || null]);
            own.chart.showLoading(name, cfg);
        },
        hideLoading() {
            taken.push(['hideLoading']);
            own.chart.hideLoading();
        },
        clear() {
            taken.push(['clear']);
            own.chart.clear();
        },
        dispose() {
            taken.push(['dispose']);
            own.chart.dispose();
        },
        mouse(event, x, y, more) {
            taken.push(more ? ['mouse', event, x, y, more] : ['mouse', event, x, y]);
            own.zr.handler.dispatch(event, {zrX: x, zrY: y, preventDefault() {}, stopPropagation() {}, ...more});
        },
        pinch(x, y, scale) {
            taken.push(['pinch', x, y, scale]);
            const {handler} = own.zr;
            handler.dispatchToElement({target: handler.findHover(x, y).target}, 'pinch', {
                zrX: x, zrY: y, gestureEvent: 'pinch', pinchX: x, pinchY: y, pinchScale: scale, preventDefault() {}, stopPropagation() {}
            });
        },
        appendData(params) {
            const both = option(params);
            taken.push(['appendData', both.json]);
            own.chart.appendData(both.live);
        },
        clock(tick) {
            taken.push(['clock', tick]);
            clock.tick = tick;
        },
        timers(ms) {
            taken.push(['timers', ms]);
            const end = clock.now + ms;
            for (;;) {
                const next = timers.filter(timer => timer.at <= end).sort((a, b) => a.at - b.at || a.id - b.id)[0];
                if (!next) {
                    break;
                }
                timers.splice(timers.indexOf(next), 1);
                clock.now = Math.max(clock.now, next.at);
                next.callback();
            }
            clock.now = end;
        },
        dataView(button, content) {
            taken.push(['dataView', button, content == null ? null : content]);
            own.page.press(button, content);
        },
        convert(method, finder = null, value = null, opt) {
            taken.push(['convert', method, finder, value, opt === undefined ? null : opt]);
            own.log.push([method, plain(own.chart[method](structuredClone(finder), structuredClone(value), opt))]);
        },
        registerMap(name, definition, specialAreas) {
            taken.push(['registerMap', name, definition, specialAreas || null]);
            inside('geoSourceManager').registerMap(name, structuredClone(definition), specialAreas && structuredClone(specialAreas));
        },
        frame(ms) {
            taken.push(['frame', ms]);
            clock.now += ms;
            const shown = charts.filter(({chart}) => !chart.isDisposed());
            shown.forEach(({zr}) => zr.animation.update());
            // (A chart that has been disposed has no frame.)
            const [frame, ...others] = charts.map(own => shown.includes(own) ? recordFrame(own) : null);
            frameCount = frames.push(others.length ? {...frame, others} : frame);
        }
    };
    if (script) {
        script(run, charts[0].chart);
    }
    let thrown;
    for (const [step, ...args] of steps || []) {
        clock.ahead = 0;
        try {
            run[step](...args);
        }
        catch (e) {
            if (!throws) {
                throw e;
            }
            thrown = thrown || e;
        }
    }
    charts.forEach(({chart, page}) => {
        // (What is left of a chart after an exception can be too little for that.)
        chart.isDisposed() || thrown || chart.dispose();
        page.uninstall();
    });
    Object.assign(global, {setTimeout, clearTimeout});
    const more = {
        ...(left && {left}), ...(top && {top}), ...(others.length && {charts: others}),
        ...(locale && {locale}), ...(Object.keys(locales).length && {locales}),
        ...(queries.length && {queries}), ...(events.length && {events}),
        ...(tiles.length && {tiles: tiles.map(tile => JSON.parse(tile))}),
        ...(Object.keys(customSeries).length && {customSeries: customSeriesJson}),
        ...(Object.keys(transformCalls).length && {transforms: transformCalls})
    };
    if (throws && !thrown) {
        throw new Error('does not throw');
    }
    const result = throws ? {throws: thrown.message.split('\n')[0] || 'an assertion'} : {frames};
    return {name, width, height, theme: theme || null, ...more, steps: recorded, calls, ...result};
}

/** The examples of the gallery, `assets/examples`. A source names its data by a file of `assets`, see `ExampleSource.swift`. */
function demos(filter) {
    const assets = path.join(__dirname, '..', 'assets');
    const read = (file, encoding) => fs.readFileSync(path.join(assets, file), encoding);
    const forms = {
        '': file => read(file, 'utf8').trim(),
        'string:': file => JSON.stringify(read(file, 'utf8')),
        'base64:': file => read(file, 'base64')
    };
    return JSON.parse(read('examples/index.json', 'utf8')).filter(({name}) => filter.test(name)).map(example => ({
        ...example,
        source: read(`examples/${example.name}.js`, 'utf8')
            .replace(/{{(string:|base64:|)([\w./-]+)}}/g, (_, form, file) => forms[form](file))
    }));
}

/** What is done with the examples besides drawing them */
const {SWEEP} = process.env;

/** `new Image()` and a `<canvas>` of an example. The option of a host has the URL of the image, or here only a name. */
class ExampleImage {
    set src(url) {
        this.url = url;
        this.onload && this.onload();
    }
}

class ExampleCanvas {
    constructor() {
        this.url = 'canvas';
    }
    getContext() {
        return new Proxy({}, {get: () => () => {}, set: () => true});
    }
}

/** A copy without the objects of another context, which have another `Object.prototype` and are no `Array` */
function local(value) {
    if (value instanceof ExampleImage || value instanceof ExampleCanvas) {
        return value.url;
    }
    if (Array.isArray(value)) {
        return Array.from(value, local);
    }
    if (value && typeof value === 'object' && !ArrayBuffer.isView(value) && !(value instanceof Date)
        && Object.prototype.toString.call(value) === '[object Object]') {
        return Object.fromEntries(Object.keys(value).map(key => [key, local(value[key])]));
    }
    return value;
}

function demoCase({name, width, height, source}) {
    const isDark = SWEEP === 'dark';
    return {
        name, width, height, ...(isDark && {theme: 'dark', locale: 'ZH'}),
        script(run, chart) {
            const echarts = {
                graphic: {
                    LinearGradient: inside('LinearGradient'), RadialGradient: inside('RadialGradient'),
                    clipRectByRect: inside('clipRectByRect'), clipPointsByRect: inside('clipPointsByRect')
                },
                format: inside('format$1'), number: inside('number'), time: inside('time'), util: inside('util$1'),
                color: inside('color'), throttle: inside('throttle'),
                registerTransform: external => run.registerTransform({
                    ...external, transform: params => local(external.transform(params))
                }),
                registerMap: run.registerMap, version: inside('version$1')
            };
            // The time of an example does not matter, only that it is always the same.
            let seed = 1;
            const math = Object.create(Math, Object.getOwnPropertyDescriptors(Math));
            math.random = () => (seed = seed * 48271 % 2147483647) / 2147483647;
            // What the example does itself, like the page of the gallery (`WebPage.swift`)
            let applied = false;
            const myChart = new Proxy(chart, {
                get(target, key) {
                    if (key === 'setOption') {
                        return (opt, opts) => {
                            applied = true;
                            opt = local(opt);
                            if (isDark && opt) {
                                opt.aria = {enabled: true, decal: {show: true}};
                            }
                            run.setOption(opt, typeof opts === 'boolean' ? {notMerge: opts} : local(opts));
                        };
                    }
                    if (key === 'on') {
                        return (event, query, handler) => (handler ? run.on(event, local(query), handler)
                            : run.on(event, undefined, query));
                    }
                    if (key === 'dispatchAction' || key === 'appendData') {
                        return payload => run[key](local(payload));
                    }
                    const value = target[key];
                    return typeof value === 'function' ? value.bind(target) : value;
                }
            });
            // The timers do not fire, except those that only wait for the end of the script.
            const afterwards = [];
            const intervals = [];
            const page = {addEventListener() {}, removeEventListener() {}};
            const main = {...page, clientWidth: width, clientHeight: height};
            const context = vm.createContext({
                echarts, myChart, structuredClone, atob, option: undefined, Math: math, Date: inside('Date'),
                console: {log() {}, warn() {}, error() {}}, Image: ExampleImage,
                setTimeout(callback, delay) {
                    delay || afterwards.push(callback);
                },
                setInterval: callback => intervals.push(callback), clearInterval() {}, clearTimeout() {}, requestAnimationFrame() {}, app: {},
                // Some examples look whether they are in a page that takes pictures.
                __snapshot: false, window: {...page},
                document: {...page, getElementById: () => main, createElement: () => new ExampleCanvas()}
            }, {microtaskMode: 'afterEvaluate'});
            vm.runInContext(source.replace(/^export \{\};?$/m, ''), context, {timeout: 5000});
            const apply = () => !applied && context.option && myChart.setOption(context.option);
            apply();
            afterwards.forEach(callback => callback());
            apply();
            if (!applied) {
                throw new Error('no option');
            }
            run.frame(0);
            run.frame(150);
            run.frame(5000);
            for (let i = 0; i < (process.env.INTERVALS || 0); i++) {
                intervals.forEach(callback => callback());
                [16, 250, 5000].forEach(run.frame);
            }
            if (SWEEP === 'pointer') {
                usePointer(run, chart, width, height);
            }
        }
    };
}

/**
 * Uses the pointer in the same way on every example: over and on some of its elements and some places, the wheel, a drag,
 * and at last another size.
 */
function usePointer(run, chart, width, height) {
    const zr = chart.getZr();
    const {handler, storage, _needsRefresh} = zr;
    const painted = storage.getDisplayList();
    const list = painted.filter(el => !el.silent && !el.ignore && !el.invisible);
    // Every frame has the paths of all elements. That many numbers of them can be recorded for one example.
    const size = painted.reduce((sum, el) => sum + 20 + (el.path ? el.path.len() : 0), 0);
    const steps = Math.min(16, Math.floor(1.5e6 / size));
    if (steps < 4) {
        return;
    }
    const places = [[0.5, 0.5], [0.3, 0.6], [0.5, 0.95]].map(([x, y]) => [Math.round(width * x), Math.round(height * y)]);
    const targets = [];
    // From the last one, because legends and buttons are above the series
    for (let i = list.length - 1; i >= 0 && targets.length < 7; i -= Math.max(1, Math.floor(list.length / 40))) {
        const rect = list[i].getBoundingRect().clone();
        list[i].transform && rect.applyTransform(list[i].transform);
        const place = [Math.round(rect.x + rect.width / 2), Math.round(rect.y + rect.height / 2)];
        const {target} = handler.findHover(...place);
        if (target && target.cursor === 'pointer' && !targets.some(one => one.target === target)) {
            targets.push({target, place});
        }
    }
    // To look for the places is not a part of the recording. It asks for the rects of elements, which can ask for a frame.
    zr._needsRefresh = _needsRefresh;
    const clicked = [...targets.map(({place}) => place).slice(0, Math.max(1, steps - 6)), ...places];
    for (const place of clicked.slice(0, steps - 3)) {
        run.mouse('mousemove', ...place);
        run.frame(100);
        run.mouse('mousedown', ...place);
        run.mouse('mouseup', ...place);
        run.mouse('click', ...place);
        run.frame(400);
    }
    const [[x, y]] = places;
    run.mouse('mousewheel', x, y, {zrDelta: 1});
    run.frame(300);
    run.mouse('mousewheel', x, y, {zrDelta: -1});
    run.mouse('mousedown', x, y);
    run.mouse('mousemove', x + 20, y + 10);
    run.mouse('mousemove', x + 40, y + 20);
    run.mouse('mouseup', x + 40, y + 20);
    run.frame(300);
    run.mouse('mouseout', -5, -5);
    run.timers(1000);
    run.frame(1000);
    run.resize(Math.round(width * 0.8), Math.round(height * 1.1));
    run.frame(2000);
}

/** @return The number of the cases that could not be recorded */
function write(out, cases) {
    // Line by line, because all examples together are longer than a string can be.
    const file = fs.openSync(out, 'w');
    let count = 0;
    const {log, warn, error} = console;
    for (const one of cases) {
        console.log = console.warn = console.error = () => {};
        try {
            fs.writeSync(file, JSON.stringify(runCase(one)) + '\n');
            count++;
        }
        catch (e) {
            console.log = log;
            log(`${one.name}: ${e.message.split('\n')[0]}`);
        }
        Object.assign(console, {log, warn, error});
    }
    fs.closeSync(file);
    console.log(`${out}: ${count} of ${cases.length} cases, ${(fs.statSync(out).size / 1e6).toFixed(1)} MB`);
    return cases.length - count;
}

let failed = 0;
if (process.env.DEMOS) {
    write(process.env.OUT, demos(new RegExp(process.env.DEMOS)).map(demoCase));
}
else {
    const names = process.argv.slice(2);
    const folder = path.join(__dirname, 'charts');
    const fixtures = path.join(__dirname, '..', 'rust', 'crates', 'echarts', 'tests', 'fixtures', 'charts');
    fs.mkdirSync(fixtures, {recursive: true});
    for (const file of fs.readdirSync(folder).filter(f => f.endsWith('.js')).sort()) {
        const base = path.basename(file, '.js');
        if (!names.length || names.includes(base)) {
            let own = require(path.join(folder, file));
            own = typeof own === 'function' ? own({native}) : own;
            const cases = Object.keys(own).map(name => ({name: `${base}/${name}`, ...own[name]}));
            failed += write(path.join(fixtures, base + '.jsonl'), cases);
        }
    }
}
// An animation that is not at its end has a timer.
process.exit(failed ? 1 : 0);
