#!/usr/bin/env node
'use strict';
/*
 * Writes what the pinned ZRender computes, for the tests of the Rust port: rust/crates/zrender/tests/fixtures.
 *
 *   node Oracle/dump-zrender.js
 */

const fs = require('fs');
const path = require('path');
const {load, clock} = require('./internals');

globalThis.DOMParser = require('./dom').DOMParser;

const inside = load('zrender');
const OUT = process.env.OUT || path.join(__dirname, '..', 'rust', 'crates', 'zrender', 'tests', 'fixtures');

/** Numbers that JSON does not have become strings. */
function plain(value) {
    return JSON.parse(JSON.stringify(value === undefined ? null : value, (k, v) =>
        typeof v === 'number' && !isFinite(v) ? String(v) : v));
}

function write(name, value) {
    fs.writeFileSync(path.join(OUT, name + '.json'), JSON.stringify(plain(value), null, 1) + '\n');
}

/** The same numbers in every run. */
let seed = 1;
function random(min, max) {
    seed = (seed * 48271) % 2147483647;
    return min + (max - min) * seed / 2147483647;
}

// ---------------------------------------------------------------------------

function easing() {
    const easingFuncs = inside('easingFuncs');
    const createCubicEasingFunc = inside('createCubicEasingFunc');
    const result = {};
    const percents = Array.from({length: 41}, (_, i) => i / 40);
    for (const name of Object.keys(easingFuncs)) {
        result[name] = percents.map(p => easingFuncs[name](p));
    }
    for (const name of ['cubic-bezier(0.25,0.1,0.25,1)', 'cubic-bezier(.5, 0, .5, 1.5)', 'cubic-bezier(0,0,1,1)']) {
        result[name] = percents.map(createCubicEasingFunc(name));
    }
    return result;
}

function color() {
    const colorTool = inside('color');
    const colors = [
        'rgba(17, 163, 69)', 'rgba(17, 163, 69, 0.5)', 'rgb(17, 163, 69)', 'rgb(2, 163, 254, 1)', 'rgb(2, 163, 254, 20%)',
        'rgba(2, 163, 254, 50%)', '#14c4ba00', '#14c4bacc', '#14c4ba', '#07f0', '#07fc', '#07f', 'red', 'Blue', 'transparent',
        'rebeccapurple', 'none', '', '#12', '#zzz', '#12345', '#1g3456', 'rgb(1,2)', 'rgba(1,2)', 'rgb(300,-20,50%)',
        'rgb(1.4,2.5,3.6)', 'rgba(10.5, 20.5, 30.5)', 'hsl(120, 50%, 50%)', 'hsla(-30, 0.3, 0.8, 0.4)', 'hsl(400,100%,20%)',
        'hsl(0,0%,0%)', 'hsl(1,2)', 'hsla(1,2,3)', 'rgb(1,2,3', 'foo(1,2,3)', 'rgb(1,2,3)x', '  #ABC ', '#5470c6', '#91cc75',
        'rgba(255,255,255,0)', 'rgba(0,0,0,1.5)', 'url(#a)'
    ];
    const lerps = [['#000', '#fff'], ['red', 'rgba(0,0,255,0.2)', '#0f0']];
    return {
        parse: colors.map(c => [c, colorTool.parse(c)]),
        lift: colors.flatMap(c => [-0.5, -0.1, 0.2].map(l => [c, l, colorTool.lift(c, l)])),
        toHex: colors.filter(c => !/\.5\)/.test(c)).map(c => [c, colorTool.toHex(c)]),
        modifyHSL: colors.filter(c => colorTool.parse(c)).flatMap(c =>
            [[200, null, null], [null, 0.5, null], [null, null, 0.3], [10, '20%', '90%'], [null, null, null]].map(
                ([h, s, l]) => [c, h, s, l, colorTool.modifyHSL(c, h, s, l)])),
        modifyAlpha: colors.map(c => [c, colorTool.modifyAlpha(c, 0.3)]),
        lum: colors.map(c => [c, colorTool.lum(c, 0.7)]),
        lerp: lerps.flatMap(l => [0, 0.1, 0.25, 0.5, 0.77, 1].map(v => [l, v, colorTool.lerp(v, l)])),
        liftColor: ['#5470c6', 'none', {type: 'linear', x: 0, colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: '#123'}]}]
            .map(c => [c, colorTool.liftColor(c)])
    };
}

function transform() {
    const Transformable = inside('Transformable');
    const props = inside('TRANSFORMABLE_PROPS');
    const make = i => {
        const t = new Transformable();
        t.transform = null;
        const ranges = {scale: [-3, 3], skew: [-1, 1], rotation: [-7, 7]};
        for (const p of props) {
            const range = ranges[p.replace(/[XY]$/, '')] || [-200, 200];
            // Not all members in all cases.
            if ((i >> (props.indexOf(p) % 4)) & 1) {
                t[p] = random(...range);
            }
        }
        return t;
    };
    const values = t => props.map(p => t[p]);
    return Array.from({length: 64}, (_, i) => {
        const parent = make(i >> 2);
        const child = make(i);
        const globalScaleRatio = i % 7 === 3 ? 1.5 : 1;
        child.setGlobalScaleRatio && child.setGlobalScaleRatio(globalScaleRatio);
        child.globalScaleRatio = globalScaleRatio;
        parent.updateTransform();
        child.parent = parent;
        const result = {parent: values(parent), child: values(child), globalScaleRatio};
        child.updateTransform();
        result.transform = child.transform && Array.from(child.transform);
        result.invTransform = child.invTransform && Array.from(child.invTransform);
        result.global = child.transformCoordToGlobal(10, 20);
        result.local = child.transformCoordToLocal(10, 20);
        result.lineScale = child.getLineScale();
        result.globalScale = child.getGlobalScale();
        child.decomposeTransform();
        result.decomposed = values(child);
        return result;
    });
}

function animator() {
    const Animation = inside('Animation');
    const red = 'rgba(255,0,0,1)';
    const gradient = (type, stops) => Object.assign(
        {type, x: 0, y: 0, colorStops: stops.map(([offset, color]) => ({offset, color})), global: false},
        type === 'linear' ? {x2: 0, y2: 1} : {r: 0.5});
    const cases = [
        {target: {x: 0, y: 5}, when: [[1000, {x: 100}], [500, {y: 10}]]},
        {target: {x: 0}, when: [[1000, {x: 100}]], easing: 'elasticOut'},
        {target: {x: 0}, when: [[1000, {x: 100}]], easing: 'backIn', loop: true},
        {target: {x: 0}, when: [[300, {x: 100}], [600, {x: -50}, 'bounceOut'], [900, {x: 0}, 'cubicInOut']], delay: 250},
        {target: {c: 'red'}, when: [[1000, {c: '#00f8'}]]},
        {target: {c: red, d: 'none'}, when: [[1000, {c: 'none', d: 'solid'}]]},
        {target: {a: [1, 2, 3]}, when: [[800, {a: [11, 22]}]]},
        {target: {a: [1]}, when: [[800, {a: [11, 22]}]]},
        {target: {a: [[1, 2], [3, 4], [5, 6]]}, when: [[800, {a: [[0, 0], [10, 10]]}]]},
        {target: {a: [[1, 2]]}, when: [[800, {a: [[0, 0], [10, 10]]}]]},
        {target: {a: ['a', 'b']}, when: [[800, {a: ['c']}]]},
        {target: {n: 2, m: 3}, when: [[800, {n: 4, m: '13'}]]},
        {target: {n: 2}, when: [[800, {n: 'red'}]]},
        {target: {g: gradient('linear', [[0, 'red'], [1, 'blue']])},
            when: [[1000, {g: gradient('linear', [[0, 'blue'], [0.5, 'rgba(0,0,0,0)'], [1, 'red']])}]]},
        {target: {g: gradient('radial', [[0, 'red'], [0.4, 'lime'], [1, 'blue']])},
            when: [[1000, {g: gradient('radial', [[0, 'blue'], [1, 'red']])}]]},
        {target: {g: gradient('radial', [[0, 'red'], [1, 'blue']])}, when: [[1000, {g: 'red'}]]},
        {target: {x: 1}, when: [[0, {x: 50}], [1000, {x: 100}]]},
        {target: {x: 1}, when: [[1000, {y: 5}]]},
        {target: {x: 1}, when: [], duration: 700},
        {target: {x: 1}, when: [[1000, {x: 5}]], stopAt: 400, forwardToLast: true},
        {target: {x: 1}, when: [[1000, {x: 5}]], stopAt: 400},
        {target: {x: 1, y: 1}, when: [[1000, {x: 5, y: 5}]], stopTracksAt: 400, tracks: ['x']},
        {target: {x: 1, y: 1}, when: [[1000, {x: 5, y: 5}]], stopTracksAt: 0, tracks: ['x', 'y']},
        {target: {x: 1}, when: [[1000, {x: 5}]], pauseAt: 300, resumeAt: 600},
        {target: {x: 1}, when: [[1000, {x: 5}]], changeAt: 300, final: {x: 21}},
        // A second animator that starts while the first one runs
        {target: {x: 0, c: 'red', a: [0, 0]}, when: [[1000, {x: 100, c: 'blue', a: [10, 20]}]],
            second: {at: 400, when: [[600, {x: 0, c: 'lime', a: [0, 100]}]]}},
        {target: {x: 0}, when: [[500, {x: 100}]], easing: 'cubicOut', second: {at: 200, when: [[1000, {x: 50}]], easing: 'cubicOut'}}
    ];
    const Animator = inside('Animator');
    return cases.map(spec => {
        clock.now = 1000;
        const animation = new Animation();
        animation.start();
        const target = structuredClone(spec.target);
        const log = [];
        const start = (s, additiveTo) => {
            const animator = new Animator(target, s.loop || false, true, additiveTo);
            animation.addAnimator(animator);
            if (s.delay) {
                animator.delay(s.delay);
            }
            for (const [time, props, easing] of s.when) {
                animator.when(time, structuredClone(props), easing);
            }
            if (s.duration) {
                animator.duration(s.duration);
            }
            animator.done(() => log.push('done')).aborted(() => log.push('aborted'));
            animator.start(s.easing);
            return animator;
        };
        const animator = start(spec);
        const frames = [];
        for (let t = 0; t <= 1500; t += 100) {
            clock.now = 1000 + t;
            if (spec.stopAt === t) {
                animator.stop(spec.forwardToLast);
            }
            if (spec.stopTracksAt === t) {
                animator.stopTracks(spec.tracks);
            }
            if (spec.pauseAt === t) {
                animator.pause();
            }
            if (spec.resumeAt === t) {
                animator.resume();
            }
            if (spec.changeAt === t) {
                animator.__changeFinalValue(spec.final);
            }
            if (spec.second && spec.second.at === t) {
                start(spec.second, [animator]);
            }
            animation.update();
            frames.push([structuredClone(target), log.splice(0), animation.isFinished()]);
        }
        // Its loop would keep node running.
        animation.stop();
        return {spec, frames};
    });
}

// ---------------------------------------------------------------------------
// Scenes: lists of operations that the tests of the port run, too. What both have after each `frame` must be the same.

const STYLE_KEYS = [
    'fill', 'stroke', 'lineWidth', 'opacity', 'fillOpacity', 'strokeOpacity', 'shadowBlur', 'shadowColor', 'shadowOffsetX',
    'shadowOffsetY', 'lineDash', 'lineDashOffset', 'strokeFirst', 'decal', 'text', 'x', 'y', 'font', 'textAlign',
    'textBaseline', 'image', 'width', 'height'
];

class RecordingPainter {
    constructor(root, storage, opts) {
        this.storage = storage;
        this.width = opts.width;
        this.height = opts.height;
        this.type = 'recording';
    }
    getWidth() {
        return this.width;
    }
    getHeight() {
        return this.height;
    }
    getViewportRoot() {}
    setBackgroundColor() {}
    clear() {}
    dispose() {}
    refresh() {
        const list = this.storage.getDisplayList(true);
        this.painted = list.map(el => {
            const painted = el.shouldBePainted(this.width, this.height, true, true);
            const rect = el.getPaintRect();
            el.__dirty = 0;
            return [el, painted, rect];
        });
    }
}

function rectArray(rect) {
    return rect && [rect.x, rect.y, rect.width, rect.height];
}

// In upstream, an element shares the points with its states. An animation of the points then changes them in the states, too.
// This is not intended and the port has no such references.
function withOwnPoints(owner, method, shapeOf) {
    const original = owner.prototype[method];
    owner.prototype[method] = function (...args) {
        original.apply(this, args);
        const shape = shapeOf(this);
        if (shape && shape.points) {
            shape.points = structuredClone(shape.points);
        }
    };
}
withOwnPoints(inside('Path'), '_innerSaveToNormal', el => el._normalState.shape);
withOwnPoints(inside('Path'), '_applyStateObj', el => el.shape);

/** The path of an element, as it is painted */
function pathData(el) {
    const proxy = el.getUpdatedPathProxy();
    return Array.from(proxy.data.slice(0, proxy.len()), value => Math.round(value * 1e8) / 1e8);
}

/** `withPaths`: also what is in the path of an element, while the shape does not say it */
function runScene(ops, withPaths) {
    const zrender = {
        group: inside('Group'), rect: inside('Rect'), circle: inside('Circle'), polyline: inside('Polyline'),
        polygon: inside('Polygon'), sector: inside('Sector'), line: inside('Line'), text: inside('ZRText'),
        image: inside('ZRImage'), tspan: inside('TSpan')
    };
    inside('registerPainter')('recording', RecordingPainter);
    clock.now = 1000;
    const zr = inside('init')(null, {renderer: 'recording', ssr: true, width: 400, height: 300});
    const els = {};
    const names = new Map();
    let log = [];
    const listen = (target, name) => {
        for (const event of ['click', 'mousedown', 'mouseup', 'mousemove', 'mouseover', 'mouseout', 'dragstart', 'drag', 'dragend',
            'dragenter', 'dragleave', 'drop', 'globalout']) {
            target.on(event, e => {
                log.push(`${name} ${event} ${names.get(e.target) || '-'} ${names.get(e.topTarget) || '-'}`);
            });
        }
    };
    listen(zr, 'zr');
    const animation = (cfg, id) => Object.assign({
        done: () => log.push(`${id} done`), aborted: () => log.push(`${id} aborted`)
    }, cfg);
    // `each` is the delay of the next path, `clone` how the paths are divided, and `style` that the styles are animated, too.
    const morphing = (morph, {each, clone, style, ...cfg}, id) => {
        const opts = animation(cfg, id);
        if (each) {
            opts.individualDelay = (index, count) => (count - index) * each;
        }
        if (clone) {
            opts.dividePath = ({path, count}) => Array.from({length: count}, () => inside('clonePath')(path));
        }
        const {fromIndividuals, toIndividuals, count} = morph(opts);
        const list = els => els.map(el => names.get(el) || '-');
        log.push(`${id} ${count} ${list(fromIndividuals)} ${list(toIndividuals)}`);
        if (style) {
            toIndividuals.forEach((to, index) => to.animateFrom({style: fromIndividuals[index].style}, cfg));
        }
    };
    const run = {
        new(id, type, props) {
            els[id] = type === 'path' ? inside('createFromString')(props.d, structuredClone(props))
                : new zrender[type](structuredClone(props));
            names.set(els[id], id);
            listen(els[id], id);
        },
        add: (parent, id) => (parent ? els[parent] : zr).add(els[id]),
        remove: (parent, id) => (parent ? els[parent] : zr).remove(els[id]),
        attr: (id, props) => els[id].attr(structuredClone(props)),
        textContent: (id, text) => els[id].setTextContent(els[text]),
        removeTextContent: id => els[id].removeTextContent(),
        textGuide: (id, line) => els[id].setTextGuideLine(els[line]),
        clipPath: (id, path) => els[id].setClipPath(els[path]),
        state: (id, name, state) => {
            els[id].states[name] = structuredClone(state);
        },
        stateTransition: (id, cfg) => {
            els[id].stateTransition = cfg;
        },
        useState: (id, name, keep, noAnimation) => {
            els[id].useState(name, keep, noAnimation);
        },
        useStates: (id, states, noAnimation) => els[id].useStates(states, noAnimation),
        removeState: (id, name) => els[id].removeState(name),
        clearStates: (id, noAnimation) => els[id].clearStates(noAnimation),
        animateTo: (id, target, cfg) => els[id].animateTo(structuredClone(target), animation(cfg, id)),
        animateFrom: (id, target, cfg) => els[id].animateFrom(structuredClone(target), animation(cfg, id)),
        stopAnimation: (id, forward) => els[id].stopAnimation(null, forward),
        morph: (from, to, cfg) => inside('morphPath')(els[from], els[to], animation(cfg, to)),
        combine: (from, to, cfg) =>
            morphing(opts => inside('combineMorph')(from.map(id => els[id]), els[to], opts), cfg, to),
        separate: (from, to, cfg) =>
            morphing(opts => inside('separateMorph')(els[from], to.map(id => els[id]), opts), cfg, from),
        background: color => zr.setBackgroundColor(color),
        mouse: (name, x, y) => zr.handler.dispatch(name, {zrX: x, zrY: y, preventDefault() {}, stopPropagation() {}})
    };
    const result = [];
    for (const [op, ...args] of ops) {
        if (op !== 'frame') {
            run[op](...args);
            continue;
        }
        clock.now += args[0];
        zr.animation.update();
        zr.refreshImmediately(true);
        const list = zr.painter.painted.map(([el, painted, paintRect]) => {
            const defaults = Object.getPrototypeOf(Object.prototype.hasOwnProperty.call(el, 'style') ? el.style : {});
            const style = {};
            for (const key of STYLE_KEYS) {
                if (el.style[key] != null && el.style[key] !== defaults[key]) {
                    style[key] = el.style[key];
                }
                else if (el.style[key] == null && defaults[key] != null) {
                    style[key] = null;
                }
            }
            const shape = el.shape && Object.fromEntries(Object.entries(el.shape).filter(([k, v]) => v != null));
            return {
                ...(withPaths && {path: pathData(el)}),
                name: names.get(el) || '', type: el.type, painted, z: [el.zlevel, el.z, el.z2],
                transform: el.transform && Array.from(el.transform), style, shape,
                rect: rectArray(el.getBoundingRect()), paintRect: rectArray(paintRect), clips: (el.__clipPaths || []).length
            };
        });
        const groups = {};
        for (const id of Object.keys(els)) {
            if (els[id].isGroup) {
                groups[id] = rectArray(els[id].getBoundingRect());
            }
        }
        // A copy, because animations write into the arrays.
        result.push(structuredClone({list, groups, log, states: Object.fromEntries(Object.keys(els).map(id => [id, els[id].currentStates]))}));
        log = [];
    }
    zr.animation.stop();
    return {ops, frames: result};
}

function scenes() {
    const rect = (x, y, width, height) => ({x, y, width, height});
    const written = [
        // Nested transforms, order of painting, clip paths
        [
            ['new', 'g', 'group', {x: 10, y: 20, rotation: 0.3}],
            ['new', 'g2', 'group', {scaleX: 2, originX: 5, originY: 5}],
            ['new', 'a', 'rect', {shape: rect(0, 0, 50, 40), style: {fill: 'red', stroke: '#000', lineWidth: 4}, z: 1}],
            ['new', 'b', 'circle', {shape: {cx: 30, cy: 30, r: 20}, z2: -1, style: {shadowBlur: 5, shadowOffsetX: 3}}],
            ['new', 'c', 'polyline', {shape: {points: [[0, 0], [10, 20], [30, 5]]}}],
            ['new', 'clip', 'rect', {shape: rect(0, 0, 45, 200)}],
            ['new', 'clip2', 'circle', {shape: {cx: 0, cy: 0, r: 100}}],
            ['add', null, 'g'], ['add', 'g', 'g2'], ['add', 'g2', 'a'], ['add', 'g', 'b'], ['add', 'g2', 'c'],
            ['frame', 0], ['clipPath', 'g', 'clip'], ['clipPath', 'clip', 'clip2'], ['frame', 16],
            ['attr', 'a', {ignore: true}], ['frame', 16], ['attr', 'g', {ignoreClip: true, x: 50}], ['frame', 16],
            ['remove', 'g', 'b'], ['add', 'g2', 'b'], ['frame', 16], ['remove', null, 'g'], ['frame', 16]
        ],
        // Mouse: hover, bubbling, silent, clip, drag and drop
        [
            ['new', 'g', 'group', {x: 100, y: 100}],
            ['new', 'a', 'rect', {shape: rect(0, 0, 50, 50), cursor: 'move'}],
            ['new', 'b', 'circle', {shape: {cx: 50, cy: 25, r: 20}, z: 2}],
            ['new', 's', 'rect', {shape: rect(0, 0, 10, 50), silent: true, z: 5}],
            ['new', 'd', 'rect', {shape: rect(200, 200, 30, 30), draggable: true, z: 9}],
            ['new', 'h', 'rect', {shape: rect(300, 0, 60, 30), draggable: 'horizontal'}],
            ['new', 'line', 'line', {shape: {x1: 0, y1: 150, x2: 100, y2: 150}, style: {lineWidth: 1}}],
            ['add', null, 'g'], ['add', 'g', 'a'], ['add', 'g', 'b'], ['add', 'g', 's'], ['add', null, 'd'], ['add', null, 'h'],
            ['add', null, 'line'], ['frame', 0],
            ['mouse', 'mousemove', 5, 5], ['mouse', 'mousemove', 120, 110], ['mouse', 'mousemove', 145, 125],
            ['mouse', 'mousemove', 105, 110], ['mouse', 'mousemove', 30, 152], ['mouse', 'mousemove', 30, 154], ['frame', 0],
            ['mouse', 'mousedown', 120, 110], ['mouse', 'mouseup', 121, 110], ['mouse', 'click', 121, 110],
            ['mouse', 'mousedown', 120, 110], ['mouse', 'mouseup', 145, 125], ['mouse', 'click', 145, 125], ['frame', 0],
            ['mouse', 'mousedown', 210, 210], ['mouse', 'mousemove', 160, 140], ['mouse', 'mousemove', 145, 125],
            ['mouse', 'mousemove', 450, 140], ['mouse', 'mousemove', 130, 110], ['mouse', 'mouseup', 130, 110], ['frame', 0],
            ['mouse', 'mousedown', 310, 10], ['mouse', 'mousemove', 340, 60], ['mouse', 'mouseup', 340, 60], ['frame', 0],
            ['remove', 'g', 'a'], ['frame', 0], ['mouse', 'mousemove', 122, 112], ['mouse', 'mouseout', 122, 112], ['frame', 0]
        ],
        // Text: plain, rich, overflow, background
        ...[
            {text: 'hello\nwörld 中文', x: 10, y: 10},
            {text: 'hello', align: 'center', verticalAlign: 'middle', fontSize: 20, fontWeight: 'bold', fill: '#fff', stroke: 'red'},
            {text: 'hello', align: 'right', verticalAlign: 'bottom', padding: [2, 5], backgroundColor: '#eee', borderColor: '#333',
                borderWidth: 1, borderRadius: 3, shadowBlur: 4},
            {text: 12.5, lineHeight: 30, padding: [1, 2, 3], textShadowBlur: 3, textShadowColor: 'blue'},
            {text: 'The quick brown fox jumps over the lazy dog', width: 100, overflow: 'break'},
            {text: 'The quick brown fox jumps over the lazy dog', width: 30, overflow: 'breakAll', height: 40, lineOverflow: 'truncate'},
            {text: 'The quick brown fox\njumps over the lazy dog', width: 90, overflow: 'truncate', ellipsis: '..'},
            {text: 'The quick brown fox', width: 12, overflow: 'truncate', truncateMinChar: 1},
            {text: '超长的中文文本需要换行，也包含 English words', width: 80, overflow: 'break', align: 'center'},
            {text: '{a|Title}\n{b|sub}normal{c|}', rich: {a: {fontSize: 20, fill: 'red', align: 'center'},
                b: {padding: 4, backgroundColor: '#ccc', width: 60}, c: {height: 20, backgroundColor: 'blue', width: '50%'}}},
            {text: '{l|left}{c|mid}{r|right}', width: 200, padding: 3, borderColor: 'red', borderWidth: 2,
                rich: {l: {align: 'left'}, c: {verticalAlign: 'top', lineHeight: 40}, r: {align: 'right', stroke: 'blue', lineWidth: 1}}},
            {text: 'one {a|two three} four five six', width: 60, overflow: 'break', rich: {a: {fontSize: 16, padding: [0, 3]}}},
            {text: 'one {a|two three} four five six', width: 60, overflow: 'truncate', rich: {a: {fontSize: 16}}},
            {text: '{a|1}\n{a|2}\n{a|3}', height: 30, lineOverflow: 'truncate', rich: {a: {fontSize: 12}}},
            {text: 'broken {a|b and {b|c}', rich: {b: {fill: 'red'}}},
            {text: '', backgroundColor: 'red'}, {text: null}, {text: 'x\n\ny', backgroundColor: 'red', width: 50, height: 60}
        ].map(style => [
            ['new', 't', 'text', {x: 5, style}], ['add', null, 't'], ['frame', 0], ['attr', 't', {style: {fill: 'green'}}], ['frame', 16]
        ]),
        // A text on an element
        ...['inside', 'top', 'left', 'right', 'bottom', 'insideTopLeft', 'insideRight', 'insideBottom', ['30%', 5]].flatMap((position, i) =>
            [{}, {rotation: 0.5, origin: 'center', distance: 9}, {offset: [3, 4], local: true, insideFill: 'pink', insideStroke: 'blue'},
                {autoOverflowArea: true, inside: true, layoutRect: rect(1, 2, 30, 10)}].map((more, k) => [
                ['background', ['#fff', '#222', 'rgba(200,0,0,0.5)', null][(i + k) % 4]],
                ['new', 'r', 'rect', {x: 30, y: 40, scaleX: 1.5, shape: rect(0, 0, 80, 30), style: {fill: ['#5470c6', '#fff', 'none'][i % 3]}}],
                ['new', 't', 'text', {style: Object.assign({text: 'label text'}, k === 3 ? {overflow: 'break'} : {})}],
                ['new', 'l', 'polyline', {shape: {points: [[0, 0], [5, 5]]}}],
                ['add', null, 'r'], ['attr', 'r', {textConfig: Object.assign({position}, more)}], ['textContent', 'r', 't'],
                ['textGuide', 'r', 'l'], ['frame', 0], ['attr', 'r', {x: 60, style: {fill: '#111'}}], ['frame', 16],
                ['mouse', 'mousemove', 100, 50], ['removeTextContent', 'r'], ['frame', 16]
            ])
        )
    ];

    // States and animations in random order
    const pick = list => list[Math.floor(random(0, list.length - 1e-6))];
    const color = () => pick(['red', '#00f', 'rgba(0,255,0,0.5)', 'none', '#123456']);
    const some = (all, probability) => Object.fromEntries(Object.entries(all).filter(() => random(0, 1) < probability));
    const round = (min, max) => Math.round(random(min, max));
    const style = p => some({fill: color(), stroke: color(), lineWidth: round(1, 9), opacity: round(1, 9) / 10, shadowBlur: round(0, 9)}, p);
    const props = (id, p) => Object.assign(
        some({x: round(0, 99), y: round(0, 99), scaleX: round(1, 3), rotation: round(0, 3)}, p),
        some({style: style(0.5)}, 0.7),
        some({shape: id === 'r' ? some(rect(round(0, 99), round(0, 99), round(1, 99), round(1, 99)), 0.5)
            // Always three points: upstream cannot add animations of lists that are not equally long.
            : id === 'p' ? {points: Array.from({length: 3}, () => [round(0, 99), round(0, 99)])}
            : some({cx: round(0, 99), r: round(1, 50)}, 0.6)}, 0.6)
    );
    const state = id => Object.assign(props(id, 0.4), some({z2: round(0, 9), ignore: random(0, 1) < 0.3, invisible: random(0, 1) < 0.3,
        textConfig: some({position: pick(['top', 'inside']), offset: [round(0, 9), 0]}, 0.6)}, 0.3));
    const states = ['emphasis', 'blur', 'select'];
    const cfg = () => Object.assign(some({
        delay: round(0, 100), easing: pick(['cubicOut', 'linear', 'elasticOut']), setToFinal: true, additive: true, force: true
    }, 0.3), {duration: round(50, 300)});
    for (let i = 0; i < (process.env.SCENES || 150); i++) {
        const ids = ['r', 'c', 'p'];
        const ops = [
            ['new', 'r', 'rect', Object.assign({name: 'r'}, props('r', 0.7))], ['new', 'c', 'circle', props('c', 0.7)],
            ['new', 'p', 'polygon', Object.assign({shape: {points: [[0, 0], [20, 5], [9, 40]]}}, props('p', 0.7))],
            ['new', 't', 'text', {style: Object.assign({text: 'abc'}, style(0.3))}], ['textContent', 'r', 't'],
            ...ids.map(id => ['add', null, id])
        ];
        for (const id of ids) {
            states.forEach(name => ops.push(['state', id, name, state(id)]));
            if (random(0, 1) < 0.5) {
                ops.push(['stateTransition', id, {duration: round(50, 300), easing: pick(['cubicOut', 'linear'])}]);
            }
        }
        states.forEach(name => ops.push(['state', 't', name, name === 'select' ? {} : {style: style(0.5)}]));
        for (let step = 0; step < 14; step++) {
            const id = pick(ids);
            ops.push(pick([
                () => ['useState', id, pick(states), random(0, 1) < 0.5, random(0, 1) < 0.2],
                () => ['useStates', id, states.filter(() => random(0, 1) < 0.5), random(0, 1) < 0.2],
                () => ['removeState', id, pick(states)],
                () => ['clearStates', id, random(0, 1) < 0.2],
                () => ['animateTo', id, props(id, 0.4), cfg()],
                () => ['animateTo', id, props(id, 0.4), cfg()],
                () => ['animateFrom', id, props(id, 0.4), cfg()],
                () => ['stopAnimation', id, random(0, 1) < 0.5],
                () => ['attr', id, props(id, 0.3)],
                () => ['mouse', pick(['mousemove', 'mousedown', 'mouseup', 'click']), round(0, 200), round(0, 200)]
            ])());
            if (random(0, 1) < 0.6) {
                ops.push(['frame', round(0, 120)]);
            }
        }
        ops.push(['frame', 500], ['frame', 500]);
        written.push(ops);
    }
    const results = written.map(ops => {
        try {
            return runScene(ops);
        }
        catch (error) {
            // Upstream fails with some random combinations. There is nothing to compare with then.
            return null;
        }
    });
    console.log(results.length + ' scenes, ' + results.filter(r => !r).length + ' of them fail in upstream');
    return results.filter(Boolean);
}

/**
 * Whether a result stays the same when the last bit of a trigonometric function is another one, as it is on another
 * processor. When a curve can start at several points that are equally near, or an area is almost zero, this bit decides
 * how a path is morphed.
 */
function isStable(result, compute) {
    const names = ['sin', 'cos', 'tan', 'atan2'];
    const original = names.map(name => Math[name]);
    const same = (a, b) => typeof a === 'number' && typeof b === 'number'
        ? Math.abs(a - b) <= 1e-6 * Math.max(1, Math.abs(a)) || Object.is(a, b)
        // (The rect to paint has whole numbers.)
        : a && b && typeof a === 'object' ? Object.keys({...a, ...b}).every(key => key === 'paintRect' || same(a[key], b[key]))
        : a === b;
    try {
        return [() => 1, () => -1, ...Array(6).fill(() => random(-1, 1))].every(sign => {
            names.forEach((name, i) => {
                Math[name] = (...args) => {
                    const value = original[i](...args);
                    return Math.abs(value) === 1 ? value : value * (1 + Math.sign(sign()) * 2 ** -52);
                };
            });
            return same(result, compute());
        });
    }
    finally {
        names.forEach((name, i) => {
            Math[name] = original[i];
        });
    }
}

/** Paths that become other paths, in random order: one to one, many to one, one to many, and again while they still move */
function morphScenes() {
    const pick = list => list[Math.floor(random(0, list.length - 1e-6))];
    const round = (min, max) => Math.round(random(min, max));
    const maybe = (probability, value) => (random(0, 1) < probability ? value() : {});
    const shapes = {
        rect: () => ({x: round(0, 200), y: round(0, 200), width: round(-20, 99), height: round(1, 99), ...maybe(0.2, () => ({r: 5}))}),
        circle: () => ({cx: round(0, 200), cy: round(0, 200), r: round(1, 50)}),
        sector: () => ({cx: round(0, 200), cy: round(0, 200), r0: round(0, 20), r: round(30, 60), startAngle: round(-3, 0),
            endAngle: round(1, 3), clockwise: random(0, 1) < 0.8}),
        polygon: () => ({points: Array.from({length: round(3, 6)}, () => [round(0, 200), round(0, 200)]), ...maybe(0.2, () => ({smooth: 0.5}))}),
        polyline: () => ({points: Array.from({length: round(2, 5)}, () => [round(0, 200), round(0, 200)])}),
        line: () => ({x1: round(0, 200), y1: round(0, 200), x2: round(0, 200), y2: round(0, 200)})
    };
    const strings = [
        'M0 0H50V30H0ZM60 0h20v40h-20zM10 60l30 10l-20 20z', 'M10 10C20 20 40 20 50 10Q70 40 50 60T10 90z', 'M0 0A30 20 0 1 1 40 40L10 60',
        'M0,0L100,0L100,100L0,100ZM20,20L20,80L80,80L80,20Z', 'M0 0', 'M0 0L10 0M20 0L30 0'
    ];
    const add = (ops, id, parent) => {
        const type = pick([...Object.keys(shapes), 'rect', 'path']);
        const props = {
            z: round(0, 3), z2: round(0, 3),
            style: {fill: pick(['red', '#00f', 'none', 'rgba(0,255,0,0.5)']), ...maybe(0.5, () => ({stroke: '#123', lineWidth: round(1, 5)})),
                ...maybe(0.3, () => ({opacity: 0.6})), ...maybe(0.1, () => ({decal: '#111'}))},
            ...maybe(0.4, () => ({x: round(0, 99), y: round(0, 99)})), ...maybe(0.2, () => ({rotation: round(-3, 3), scaleX: round(1, 3)})),
            ...(type === 'path' ? {d: pick(strings)} : {shape: shapes[type]()})
        };
        ops.push(['new', id, type, props], ['add', parent, id]);
    };
    const cfg = () => ({
        duration: round(50, 200), ...maybe(0.3, () => ({delay: round(0, 60)})), ...maybe(0.5, () => ({easing: 'cubicOut'})),
        ...maybe(0.6, () => ({setToFinal: true}))
    });
    const many = () => ({...cfg(), ...maybe(0.4, () => ({each: round(5, 30)})), ...maybe(0.3, () => ({clone: true})), ...maybe(0.5, () => ({style: true}))});
    const scenes = [];
    for (let i = 0; i < (process.env.SCENES || 320); i++) {
        const ops = [['new', 'g', 'group', {x: round(0, 30), ...maybe(0.5, () => ({rotation: 0.2, scaleY: 1.5}))}], ['add', null, 'g']];
        let count = 0;
        let present = [];
        const create = number => Array.from({length: number}, () => {
            add(ops, 'p' + count, random(0, 1) < 0.5 ? 'g' : null);
            return 'p' + count++;
        });
        present = create(round(1, 4));
        ops.push(['frame', 0]);
        for (let step = 0; step < 3; step++) {
            const old = present;
            const single = random(0, 1) < 0.5 || old.length === 1;
            // Together with some that keep their place, which are left or reached for the second time
            present = create(single ? round(2, 5) : 1);
            if (old.length === 1 && random(0, 1) < 0.4) {
                present.length = 1;
                ops.push(['morph', old[0], present[0], cfg()]);
            }
            else if (single) {
                const from = pick(old);
                ops.push(['separate', from, present, many()]);
            }
            else {
                ops.push(['combine', old, present[0], many()]);
            }
            old.forEach(id => ops.push(['remove', ops.find(op => op[0] === 'add' && op[2] === id)[1], id]));
            const id = pick(present);
            if (random(0, 1) < 0.2) {
                ops.push(pick([
                    () => ['attr', id, {style: {fill: 'yellow'}, x: 5}], () => ['stopAnimation', id, true], () => ['stopAnimation', id, false],
                    () => ['animateTo', id, {x: 50, style: {lineWidth: 9}}, cfg()], () => ['clipPath', id, old[0]]
                ])());
            }
            ops.push(['frame', 0], ['mouse', 'mousemove', round(0, 200), round(0, 200)], ['frame', round(10, 90)]);
            random(0, 1) < 0.4 && ops.push(['frame', 300]);
        }
        ops.push(['frame', 60], ['frame', 500]);
        scenes.push(ops);
    }
    let failed = 0;
    let unstable = 0;
    const results = scenes.map(ops => {
        try {
            const result = runScene(ops, true);
            if (isStable(result, () => runScene(ops, true))) {
                return result;
            }
            unstable++;
            return null;
        }
        catch (error) {
            // Upstream cannot divide a path without an area, for example.
            failed++;
            return process.env.ERRORS ? console.log(error.message, JSON.stringify(ops)) : null;
        }
    });
    console.log(`${results.length} scenes with morphing, ${failed} of them fail in upstream, ${unstable} depend on the processor`);
    return results.filter(Boolean);
}

/** In double precision, unlike upstream */
function inDoubles(compute) {
    const PathProxy = inside('PathProxy');
    const {toStatic} = PathProxy.prototype;
    PathProxy.prototype.toStatic = function () {};
    const result = compute();
    PathProxy.prototype.toStatic = toStatic;
    return result;
}

/** Path strings, transformed paths, oriented rects and the less common shapes. */
function geometry() {
    const PathProxy = inside('PathProxy');
    const n = (min, max) => Math.round(random(min, max) * 100) / 100;
    const list = (length, min, max) => Array.from({length}, () => n(min, max));
    const matrix = () => {
        const [sx, sy, r, x, y] = [n(0.2, 3), n(0.2, 3), n(-3, 3), n(-50, 50), n(-50, 50)];
        return [sx * Math.cos(r), sx * Math.sin(r), -sy * Math.sin(r), sy * Math.cos(r), x, y];
    };

    const counts = {m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0};
    const strings = [
        '', 'abc', 'M10', 'M-10-10l.5.9-.5E1,54', 'M 0 0 L 10 10 20 20 z m 5 5 5 5Z', 'M1e-2,2e1T3 4 5 6zt1 2',
        'M432.45,595.444c0,2.177-4.661,6.82-11.305,6.82c-6.475,0-11.306-4.567-11.306-6.82s4.852-6.812,11.306-6.812z'
    ];
    for (let i = 0; i < 80; i++) {
        let string = 'M' + list(2, -50, 50).join(' ');
        for (let k = 0; k < 6; k++) {
            const name = 'mlhvcsqtaz'[Math.floor(random(0, 10))];
            let numbers = list(counts[name] * (random(0, 1) < 0.2 ? 2 : 1), -50, 50);
            if (name === 'a') {
                numbers = numbers.map((v, i) => i % 7 < 2 ? Math.abs(v) + 1 : i % 7 === 3 || i % 7 === 4 ? +(v > 0) : v);
            }
            string += (random(0, 1) < 0.5 ? name : name.toUpperCase()) + numbers.join(random(0, 1) < 0.5 ? ',' : ' ');
        }
        strings.push(string);
    }
    const paths = strings.map(string => {
        const proxy = inside('createPathProxyFromString')(string);
        const data = () => proxy.data.slice(0, proxy.len()).map(Number);
        const original = data();
        const m = matrix();
        inside('transformPath')(proxy, m);
        return [string, original, m, data()];
    });

    const rects = Array.from({length: 300}, () => {
        const make = () => [n(-30, 30), n(-30, 30), n(0, 60), n(0, 60)];
        const [a, b] = [[make(), matrix()], [make(), random(0, 1) < 0.5 ? null : matrix()]];
        a[1][4] /= 5;
        const opt = {};
        random(0, 1) < 0.5 && (opt.direction = n(-3, 3));
        random(0, 1) < 0.3 && (opt.bidirectional = false);
        random(0, 1) < 0.3 && (opt.touchThreshold = n(0, 5));
        const obb = ([rect, m]) =>
            new (inside('OrientedBoundingRect'))(new (inside('BoundingRect'))(...rect), m);
        const mtv = {x: 1, y: 2};
        // Upstream keeps `bidirectional` of the last call that has a direction. The port does not.
        obb(a).intersect(obb(a), {}, {direction: 0});
        return [a, b, opt, obb(a).intersect(obb(b), null, opt), obb(a).intersect(obb(b), mtv, opt), [mtv.x, mtv.y]];
    });

    const shapes = [
        ['Droplet', {cx: 10, cy: 20, width: 30, height: 40}], ['Heart', {cx: 10, cy: 20, width: 30, height: 40}],
        ['Isogon', {x: 10, y: 20, r: 30, n: 5}], ['Isogon', {x: 10, y: 20, r: 30, n: 1}],
        ['Rose', {cx: 10, cy: 20, r: [30, 10], k: 4, n: 1}], ['Star', {cx: 10, cy: 20, r: 30, n: 5}],
        ['Star', {cx: 10, cy: 20, r: 30, n: 3}], ['Star', {cx: 10, cy: 20, r: 30, r0: 12, n: 7}],
        ['Trochoid', {cx: 10, cy: 20, r: 30, r0: 10, d: 12}], ['Trochoid', {cx: 1, cy: 2, r: 50, r0: 30, d: 5, location: 'in'}]
    ].map(([name, shape]) => {
        const el = new (inside(name))({shape});
        const proxy = new PathProxy();
        el.buildPath(proxy, el.shape);
        return [el.type, shape, Array.from(proxy.data.slice(0, proxy.len()))];
    });
    return {paths, rects, shapes};
}

/** Paths as curves and polygons, and the parts into which a shape is divided. The scenes with morphing have the rest. */
function morph() {
    const n = (min, max) => Math.round(random(min, max) * 100) / 100;
    const counts = {m: 2, l: 2, c: 6, q: 4, a: 7, z: 0};
    const curves = Array.from({length: 60}, (_, i) => {
        let string = i % 7 ? 'M' + [n(-50, 50), n(-50, 50)] : '';
        for (let k = 0; k < 5; k++) {
            const name = 'mlcqaz'[Math.floor(random(0, 6))];
            let numbers = Array.from({length: counts[name]}, () => n(-50, 50));
            if (name === 'a') {
                numbers = numbers.map((v, i) => i < 2 ? Math.abs(v) + 1 : i === 3 || i === 4 ? +(v > 0) : v);
            }
            string += name + numbers.join(',');
        }
        // (upstream cannot close a path that has not begun.)
        string = string.replace(/^z+/, '');
        const proxy = inside('createPathProxyFromString')(string);
        const scale = pick([1, 0.3, 4]);
        return [string, inside('pathToBezierCurves')(proxy), scale, inside('pathToPolygons')(proxy, scale)];
    });
    function pick(list) {
        return list[Math.floor(random(0, list.length - 1e-6))];
    }
    const shapes = [
        ['rect', {x: 1, y: 2, width: 100, height: 30}], ['rect', {x: 1, y: 2, width: -10, height: 90, r: 4}], ['rect', {x: 1, y: 2, width: 0, height: 9}],
        ['rect', {x: 1, y: 2, width: 0, height: 0}], ['sector', {cx: 5, cy: 6, r0: 10, r: 50, startAngle: 1, endAngle: 6, clockwise: true}],
        ['sector', {cx: 5, cy: 6, r0: 0, r: 50, startAngle: 3, endAngle: 2.5, clockwise: false, cornerRadius: 5}],
        ['circle', {cx: 5, cy: 6, r: 50}], ['polygon', {points: [[0, 0], [100, 10], [80, 60], [-10, 90], [30, 40]]}],
        ['polygon', {points: [[0, 0], [10, 90]]}], ['polyline', {points: [[0, 0], [50, 0], [50, 50]]}], ['line', {x1: 1, y1: 2, x2: 30, y2: 5}],
        ['ellipse', {cx: 5, cy: 6, rx: 40, ry: 20}],
        ['path', 'M0 0H50V30H0ZM60 0h20v40h-20zM10 60l30 10l-20 20z'], ['path', 'M0 0h10v10h-10zM20 0h20v20zM50 0L60 0'], ['path', '']
    ];
    const classes = {rect: 'Rect', sector: 'Sector', circle: 'Circle', polygon: 'Polygon', polyline: 'Polyline', line: 'Line', ellipse: 'Ellipse'};
    const divided = [];
    for (const [type, shape] of shapes) {
        for (const count of [1, 2, 3, 5, 12]) {
            const props = {style: {fill: 'red', stroke: 'blue'}, z: 1, z2: 2, zlevel: 3, x: 50, scaleX: 2, scaleY: 3};
            const el = type === 'path' ? inside('createFromString')(shape, props) : new (inside(classes[type]))({shape, ...props});
            try {
                const parts = inside('split')(el, count).map(part =>
                    [part.type, part.shape, part.style.fill, part.style.stroke, part.z, part.z2, part.zlevel, part.x, pathData(part)]);
                divided.push([type, shape, count, parts]);
            }
            catch (error) {
                // Divided until the stack is full, or without points
            }
        }
    }
    return {curves, divided};
}

// ---------------------------------------------------------------------------
// SVG

function svg() {
    const xml = [
        '<svg/>', '<svg></svg>', '<SVG a="1"><b/></SVG>',
        '<?xml version="1.0" encoding="UTF-8"?>\n<!-- a > < comment -->\n<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" '
            + '"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">\n<svg xmlns="http://www.w3.org/2000/svg"\n\t a = \'x "y" z\' >\n</svg>\n',
        '<!DOCTYPE svg [\n<!-- not " a > quote -->\n<!ENTITY ns_svg "http://www.w3.org/2000/svg">\n\t<!ENTITY  two\n\'&ns_svg;#2&#x21;\'>'
            + '\n<!ENTITY two "again">\n<!ENTITY far SYSTEM "far.xml">\n<!ELEMENT svg (#PCDATA)>\n]>\n<svg xmlns="&ns_svg;" a="&two;">&two; &ns_svg;</svg>',
        '<svg a="&lt;&gt;&amp;&quot;&apos; &#65;&#x4e2D;&#128512;">&lt;b&gt; &amp;amp; 中文 &#x1F600;</svg>',
        '<svg a="1\t2\n3\r\n4\r5&#10;6">1\t2\n3\r\n4\r5&#13;6</svg>',
        '<svg>one<!-- c -->two<![CDATA[<three> & ]]>four<?pi some "data" > ?>five<g>six</g>seven</svg>',
        '<svg><a:b x:y="1" xlink:href="#c" data-1.2="d"/><c   /><d e=""></d ></svg>',
        '<svg><g><g><g/></g>\n<g>  </g></g></svg>'
    ];
    const dom = node => node.nodeType === 1
        ? [node.nodeName, Object.entries(node.attributes),
            // The port leaves out the others.
            node.childNodes.filter(child => child.nodeType === 1 || child.nodeType === 3).map(dom)]
        : node.textContent;

    const shapes = `
        <rect x="1" y="2" width="30" height="40.5" rx="4"/><rect width="1e1" height="20px"/><circle cx="10" cy="-5" r="3"/>
        <ellipse cx="1" cy="2" rx="3" ry="4"/><line x1="1" y1="2" x2="3" y2="4"/><line x2="3" stroke="red" fill="none"/>
        <polygon points="0,0 10,0 10-10.5,5"/><polygon/><polyline points=" 1 2,3 4 .5.5 "/>
        <path d="M10 10h5v5l-5 5z"/><path d="M1.1,1.1 A 3 4 10 0 1 7.7 8.8 C 1 2 3 4 5 6 S 7 8 9 10"/><path/>
        <image x="1" y="2" width="30" height="40" xlink:href="a.png" href="b.png"/><image href="b.png" width="3px"/><image/>
        <Rect x="5"/><foo><rect/></foo><a><rect/></a>`;
    const documents = [
        ['<svg width="200" height="100"/>'], ['<svg viewBox="0 0 10 20"/>'], ['<svg width="50%" height="" viewBox="none"/>'],
        ['<svg width="200" height="100" viewBox="10 20 50 50"><rect width="5" height="5"/></svg>'],
        ['<svg width="200" height="100" viewBox="10,20,50,50"><rect width="5"/></svg>', {ignoreViewBox: true}],
        ['<svg viewBox="-10-20 50 50"><rect width="5"/></svg>', {width: 300, height: 400, ignoreRootClip: true}],
        ['<svg height="100"><rect width="5"/></svg>', {width: 300}],
        ['<svg>' + shapes + '</svg>'],
        [`<svg style="fill:blue;stroke : red ;opacity:0.5" fill="green" stroke-width="7">
            <rect/><rect fill="none" stroke="none"/><rect style="fill: ; stroke:;stroke-width:3px;foo:bar" stroke="lime"/>
            <g fill="yellow" opacity=".25" stroke-dasharray="3,4 5"><circle/><g style="fill:#123;visibility:hidden"><circle/>
                <circle visibility="visible" stroke-dasharray=""/></g><path d="M0 0" display="none"/></g>
            <g visibility="collapse" display="none"><rect display="inline" visibility="visible"/></g>
            <line stroke-linecap="round" stroke-linejoin="bevel" stroke-miterlimit="5" stroke-dashoffset="2"
                fill-opacity="0.1" stroke-opacity="20%" opacity="x"/>
            <rect style="fill" /><rect style="a b:c fill:red:blue;;stroke::x"/></svg>`],
        [`<svg>
            ${['translate(10,20)', 'translate(10)', 'scale(2)', 'scale(2 -3)', 'rotate(30)', 'rotate(30 10,20)', 'skewX(20)', 'skewY(-10)',
                'matrix(1 .5 -0.5 1 10 20)', 'translate(1e1-5) rotate(45),scale(.5)', 'scale(2)translate(10 5)skewX(5)', 'none', '',
                'translate (3)', 'translate(3', 'scale()', 'matrix(1,2,3)', 'foo(1) translate(1,\n2)', 'translate(1px)'
            ].map(transform => `<g transform="${transform}"><rect transform="${transform}" width="1" height="2"/></g>`).join('\n')}</svg>`],
        [`<svg><text x="10" y="20">Hello</text><text x="1" y="2" dx="3" dy="4" font-size="20" font-family="Arial" text-anchor="middle">
                a <tspan>b</tspan> c<tspan x="50" dy="5" font-weight="bold">d &amp; e</tspan><tspan y="7" style="font-style:italic;font-size:6px"
                >small</tspan></text>
            <text alignment-baseline="central">1<tspan alignment-baseline="hanging" text-anchor="end">2</tspan></text>
            ${['auto', 'baseline', 'before-edge', 'text-before-edge', 'after-edge', 'text-after-edge', 'mathematical', 'middle'].map(value =>
                `<text style="alignment-baseline:${value}">${value}</text>`).join('')}
            <tspan x="3">outside</tspan><g>no text</g><text><g fill="red">in a group</g><rect/></text>
            <text font-family="serif"/><text font-weight="700">1<!-- 2 -->3<![CDATA[4]]></text><text font-size="0">0</text></svg>`],
        [`<svg><rect fill="url(#a)" stroke="url( #b )"/><rect style="fill:url(#missing);stroke:url(#c) red"/>
            <defs><linearGradient id="a" x1="0%" y1="1.9" x2="100%" y2="0">
                <stop offset="5%" stop-color="gold"/><stop offset="95%" style="stop-color:red" stop-color="blue" stop-opacity="0.5"/>
                <stop stop-opacity=".25"/><stop offset=".5" stop-color="rgba(1,2,3,0)" stop-opacity="1"/><stop offset="1" stop-color="foo" stop-opacity="1"/>
                <a:midPointStop offset="0"/></linearGradient>
                <radialGradient id="b" cx="50" cy="-60" r="7.5" gradientUnits="userSpaceOnUse"/><rect id="r"/><g><rect/></g></defs>
            <linearGradient id="c"/><linearGradient/><radialGradient id="a2" fx="1"/>
            <pattern id="p"><rect/></pattern><circle fill="url(#p)" stroke="url(#a2)"/><g stroke="url(#a)"><circle/><line/></g></svg>`],
        [`<svg><g name="one"><rect/><rect name="two"/><g><path name=""/><g name="three"><circle/></g></g><text>t<tspan name="four">u</tspan>v</text></g>
            <switch><foreignObject/><g name="five"><g/></g></switch><defs name="six"><rect name="seven"/></defs><rect name="八"/></svg>`]
    ];
    const tree = el => {
        const type = el.isGroup ? 'group' : el.type;
        const style = {};
        for (const key of [...STYLE_KEYS, 'fontSize', 'fontFamily', 'fontWeight', 'fontStyle', 'lineCap', 'lineJoin', 'miterLimit']) {
            style[key] = el.style ? el.style[key] : undefined;
        }
        const node = {
            type, style, transform: Array.from(el.getLocalTransform()), silent: el.silent, ignore: el.ignore, invisible: !!el.invisible,
            clip: el.getClipPath() ? rectArray(el.getClipPath().shape) : null
        };
        if (el.isGroup) {
            node.children = el.children().map(tree);
        }
        else if (el.path || el.shape) {
            const proxy = el.getUpdatedPathProxy(true);
            node.path = Array.from(proxy.data.slice(0, proxy.len()));
        }
        return node;
    };
    const parsed = documents.map(([text, opt]) => {
        const result = inside('parseSVG')(text, opt);
        return {
            text, opt, root: tree(result.root), width: result.width, height: result.height, viewBoxRect: rectArray(result.viewBoxRect),
            viewBoxTransform: result.viewBoxTransform,
            named: result.named.map(item => [item.name, item.svgNodeTagLower, item.el.isGroup ? 'group' : item.el.type, result.named.indexOf(item.namedFrom)])
        };
    });

    // `clonePath` of each path of the first document that has transforms
    const clones = [false, true].map(toLocal => {
        const paths = [];
        const root = inside('parseSVG')('<svg><g transform="translate(5,6)rotate(10)"><path d="M1 2L3 4" fill="red" transform="scale(2 3)"/>'
            + '<path d="M0 0H9" stroke="blue"/></g><path d="M1 1V9"/></svg>').root;
        root.traverse(el => {
            if (!el.isGroup) {
                el.attr({z: 3, z2: 4, zlevel: 5});
                const clone = inside('clonePath')(el, {toLocal});
                paths.push([tree(clone), clone.z, clone.z2, clone.zlevel]);
            }
        });
        return paths;
    });
    return {xml: xml.map(text => [text, dom(inside('parseXML')(text))]), parsed, clones};
}

fs.writeFileSync(path.join(OUT, 'scenes.json'), plain(scenes()).map(s => JSON.stringify(s)).join('\n') + '\n');
write('core', {easing: easing(), color: color(), transform: transform(), animator: animator()});
write('svg', svg());
write('geometry', inDoubles(geometry));
fs.writeFileSync(path.join(OUT, 'morphScenes.json'), plain(morphScenes()).map(s => JSON.stringify(s)).join('\n') + '\n');
fs.writeFileSync(path.join(OUT, 'morph.json'), JSON.stringify(plain(inDoubles(morph))) + '\n');
// A scene that has failed can have left a timer.
process.exit();
