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

function runScene(ops) {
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
    const run = {
        new(id, type, props) {
            els[id] = new zrender[type](structuredClone(props));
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

/** Path strings, transformed paths, oriented rects and the less common shapes. */
function geometry() {
    // In double precision, unlike upstream.
    const PathProxy = inside('PathProxy');
    PathProxy.prototype.toStatic = function () {};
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

fs.writeFileSync(path.join(OUT, 'scenes.json'), plain(scenes()).map(s => JSON.stringify(s)).join('\n') + '\n');
write('core', {easing: easing(), color: color(), transform: transform(), animator: animator()});
write('geometry', geometry());
// A scene that has failed can have left a timer.
process.exit();
