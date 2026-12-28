// ScriptPrelude.swift — what the page of the official editor has and JavaScriptCore has not. Hand-written.
//
// `native` holds the functions of `ExampleScript`. echarts.js is evaluated before this: it is only used for its
// helpers (`echarts.graphic`, `echarts.format`, `echarts.util`, …). Nothing of it lays out or draws a chart.

let scriptPreludeJS = #"""
(function (global, native) {
  'use strict';
  global.window = global.self = global;

  // Console
  function show(value) {
    if (typeof value === 'string') { return value; }
    if (value instanceof Error) { return String(value); }
    try {
      var json = JSON.stringify(value);
      return json === undefined ? String(value) : json;
    }
    catch (e) { return String(value); }
  }
  function logger(level) {
    return function () { native.log(level, Array.prototype.map.call(arguments, show).join(' ')); };
  }
  global.console = {
    log: logger('log'), info: logger('log'), debug: logger('log'), warn: logger('warn'), error: logger('error')
  };

  // Timers
  function timer(repeats) {
    return function (fn, ms) {
      var args = Array.prototype.slice.call(arguments, 2);
      return native.setTimer(function () { fn.apply(global, args); }, +ms || 0, repeats);
    };
  }
  global.setTimeout = timer(false);
  global.setInterval = timer(true);
  global.clearTimeout = global.clearInterval = function (id) { native.clearTimer(id); };
  global.requestAnimationFrame = function (fn) {
    return native.setTimer(function () { fn(global.performance.now()); }, 16, false);
  };
  global.cancelAnimationFrame = global.clearTimeout;
  var start = Date.now();
  global.performance = { now: function () { return Date.now() - start; } };
  global.structuredClone = function (value) { return global.echarts.util.clone(value); };
  global.atob = function (text) { return native.atob(String(text)); };

  // DOM: the container of the chart, images and a 2D canvas.
  var resizeListeners = [];
  global.addEventListener = function (type, fn) { if (type === 'resize') { resizeListeners.push(fn); } };
  global.removeEventListener = function (type, fn) {
    resizeListeners = resizeListeners.filter(function (item) { return item !== fn; });
  };
  Object.defineProperty(global, 'innerWidth', { get: native.getWidth });
  Object.defineProperty(global, 'innerHeight', { get: native.getHeight });
  global.devicePixelRatio = 2;
  global.navigator = { userAgent: 'EChartsKit' };

  // `echarts.util.clone` leaves DOM nodes alone, which it knows by these two.
  function asNode(object) {
    Object.defineProperty(object, 'nodeType', { value: 1 });
    Object.defineProperty(object, 'ownerDocument', { value: global.document });
  }
  global.Image = function HTMLImageElement() {
    var self = this;
    asNode(this);
    var src = '';
    Object.defineProperty(this, 'src', {
      enumerable: true,
      get: function () { return src; },
      set: function (value) {
        src = String(value);
        global.setTimeout(function () { if (self.onload) { self.onload(); } }, 0);
      }
    });
  };
  global.HTMLImageElement = global.Image;
  global.HTMLCanvasElement = function HTMLCanvasElement() {
    asNode(this);
    this.width = 300;
    this.height = 150;
    // Every call and assignment, for the native canvas that draws them when the option is converted.
    var ops = this.ops = [];
    var context = { canvas: this };
    ['save', 'restore', 'translate', 'rotate', 'scale', 'beginPath', 'closePath', 'moveTo', 'lineTo', 'arc', 'rect',
      'quadraticCurveTo', 'bezierCurveTo', 'fill', 'stroke', 'fillRect', 'strokeRect', 'clearRect', 'fillText',
      'strokeText', 'clip'
    ].forEach(function (name) {
      context[name] = function () { ops.push([name].concat(Array.prototype.slice.call(arguments))); };
    });
    var state = {};
    ['fillStyle', 'strokeStyle', 'lineWidth', 'lineCap', 'lineJoin', 'globalAlpha', 'font', 'textAlign',
      'textBaseline'
    ].forEach(function (name) {
      Object.defineProperty(context, name, {
        get: function () { return state[name]; },
        set: function (value) { state[name] = value; ops.push(['set', name, value]); }
      });
    });
    context.measureText = function (text) { return { width: native.measureText(String(text), state.font) }; };
    this.getContext = function () { return context; };
  };

  function container() {
    return {
      get clientWidth() { return native.getWidth(); },
      get clientHeight() { return native.getHeight(); },
      get offsetWidth() { return native.getWidth(); },
      get offsetHeight() { return native.getHeight(); },
      style: {}, addEventListener: function () {}, removeEventListener: function () {}
    };
  }
  global.document = {
    getElementById: container, querySelector: container, body: container(), documentElement: container(),
    addEventListener: function () {}, removeEventListener: function () {},
    createElement: function (name) {
      switch (String(name).toLowerCase()) {
        case 'canvas': return new global.HTMLCanvasElement();
        case 'img': return new global.Image();
        default: throw new Error('原生运行环境没有 DOM，不支持 document.createElement(\'' + name + '\')');
      }
    }
  };

  // Elements that an example adds itself, `myChart.getZr().add(new echarts.graphic.Rect(…))`: zrender asks its
  // host for a refresh after each change, and then the native twin gets the new state.
  var STATE = ['x', 'y', 'rotation', 'scaleX', 'scaleY', 'originX', 'originY', 'z', 'z2', 'zlevel', 'silent',
    'invisible', 'ignore', 'cursor'];
  function plain(source) {
    var result = {};
    for (var key in source) { if (typeof source[key] !== 'function') { result[key] = source[key]; } }
    return result;
  }
  function sync(el) {
    var state = {};
    STATE.forEach(function (key) { if (el[key] !== undefined) { state[key] = el[key]; } });
    if (el.shape) { state.shape = plain(el.shape); }
    if (el.style) { state.style = plain(el.style); }
    native.syncElement(el.__native, state);
  }

  // Old syntax such as `itemStyle: { normal: … }`: EChartsKit has no port of that preprocessor, so the one of
  // echarts.js runs before the option is converted. As there, the option of the example is not changed.
  function preprocess(option) {
    option = global.echarts.util.clone(option);
    var compat = global.echarts.__backwardCompat;
    if (compat && option && typeof option === 'object') {
      [option.baseOption || option]
        .concat(option.options || [], (option.media || []).map(function (media) { return media.option; }))
        .forEach(function (part) { if (part) { compat(part); } });
    }
    return option;
  }

  function makeChart() {
    var zr = {
      on: function (name, handler) { native.zrOn(name, handler); return zr; },
      off: function (name) { native.zrOff(name); return zr; },
      add: function (el) {
        el.__native = native.addElement(el.type);
        el.__zr = { refresh: function () { sync(el); }, refreshHover: function () {}, wakeUp: function () {} };
        sync(el);
      },
      remove: function (el) {
        if (el && el.__native) { native.removeElement(el.__native); el.__native = el.__zr = null; }
      },
      configLayer: function (zlevel, config) { native.configLayer(zlevel, config); },
      getWidth: native.getWidth, getHeight: native.getHeight,
      refresh: function () {}, flush: function () {}, wakeUp: function () {},
      setCursorStyle: function () {},
      storage: { getDisplayList: function () { return []; } }
    };
    var chart = {
      setOption: function (option, notMerge) {
        native.setOption(preprocess(option), notMerge && typeof notMerge === 'object' ? !!notMerge.notMerge : !!notMerge);
      },
      getOption: native.getOption,
      on: function (name, query, handler) {
        if (typeof query === 'function') { handler = query; query = undefined; }
        native.on(name, query, function (params) { return handler.call(chart, params); });
        return chart;
      },
      off: function (name) { native.off(name); return chart; },
      dispatchAction: function (payload) { native.dispatchAction(payload); },
      convertToPixel: native.convertToPixel, convertFromPixel: native.convertFromPixel,
      containPixel: native.containPixel, appendData: native.appendData,
      getWidth: native.getWidth, getHeight: native.getHeight,
      getDom: container, getZr: function () { return zr; }, getDevicePixelRatio: function () { return 2; },
      resize: function () {}, clear: native.clear, dispose: function () {}, isDisposed: function () { return false; },
      showLoading: function () {}, hideLoading: function () {}
    };
    return chart;
  }

  var ec = global.echarts;
  ec.registerMap = function (name, map, specialAreas) { native.registerMap(name, map, specialAreas); };
  ec.registerTransform = function (transform) { native.registerTransform(transform); };
  ec.registerTheme = function (name, theme) { native.registerTheme(name, theme); };
  ec.setPlatformAPI({
    measureText: function (text, font) { return { width: native.measureText(String(text), font) }; }
  });

  /// The editor's contract, as in echarts-examples: the code is the body of a function that has `myChart`, `app`
  /// and `option`. An example that only assigns `option` gets it applied.
  global.__run = function (program, isStatic) {
    global.__snapshot = isStatic;
    resizeListeners = [];
    var chart = makeChart();
    ec.init = ec.getInstanceByDom = function () { return chart; };
    var app = {};
    var option = program(chart, app);
    if (!native.isApplied() && option && typeof option === 'object') { chart.setOption(option); }
  };
  global.__resized = function () { resizeListeners.forEach(function (fn) { fn(); }); };
})
"""#
