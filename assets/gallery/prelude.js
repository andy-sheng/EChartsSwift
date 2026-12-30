// What the page of the official editor has and a JavaScript engine alone has not: the prelude of the scripts of the gallery
// apps, on JavaScriptCore (Sources/GalleryCore) and on QuickJS (android/gallery). Hand-written.
//
// `native` holds the functions of `ExampleScript`. echarts.js is evaluated before this: it is only used for its
// helpers (`echarts.graphic`, `echarts.format`, `echarts.util`, …). Nothing of it lays out or draws a chart.
(function (global, native) {
  'use strict';
  global.window = global.self = global;
  var random = Math.random;
  // Gives the same numbers each time, so that two pictures of an example can be compared. (As in page.html.)
  function seededRandom() {
    var seed = 20090331;
    return function () { return (seed = seed * 16807 % 2147483647) / 2147483647; };
  }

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
  // The page shows it below the chart.
  global.alert = function (message) { native.log('alert', String(message)); };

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
  Object.defineProperty(global, 'devicePixelRatio', { get: native.getDevicePixelRatio });
  global.navigator = { userAgent: 'ECharts' };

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

  // Elements that an example adds itself, `myChart.getZr().add(new echarts.graphic.Rect(…))`. The chart has no API for
  // them, so its component `graphic` draws them: zrender asks its host for a refresh after each change of an element, and
  // then the component gets the new state.
  var STATE = ['x', 'y', 'rotation', 'scaleX', 'scaleY', 'originX', 'originY', 'z', 'z2', 'zlevel', 'silent',
    'invisible', 'ignore', 'cursor'];
  var elementCount = 0;
  function plain(source) {
    var result = {};
    for (var key in source) { if (typeof source[key] !== 'function') { result[key] = source[key]; } }
    return result;
  }
  function draw(element) { native.setOption({ graphic: { elements: [element] } }, { lazyUpdate: true }); }
  function sync(el) {
    var state = { id: el.__id, type: el.type };
    STATE.forEach(function (key) { if (el[key] !== undefined) { state[key] = el[key]; } });
    if (el.shape) { state.shape = plain(el.shape); }
    if (el.style) { state.style = plain(el.style); }
    draw(state);
  }

  // `this` in the `onclick` of a button of the toolbox is the feature. The chart gives it as the last argument.
  function withThis(feature) {
    return Object.assign({}, feature, {
      onclick: function (ecModel, api, type, self) { return feature.onclick.call(self, ecModel, api, type); }
    });
  }

  // `this` in a handler of an element of `graphic`, such as `ondrag`, is the element. The chart gives it after the event.
  function withElement(graphic) {
    if (Array.isArray(graphic)) { return graphic.map(withElement); }
    if (!graphic || typeof graphic !== 'object') { return graphic; }
    graphic = Object.assign({}, graphic);
    Object.keys(graphic).forEach(function (key) {
      var value = graphic[key];
      if (key === 'elements' || key === 'children') { graphic[key] = withElement(value); }
      else if (key.slice(0, 2) === 'on' && typeof value === 'function') {
        graphic[key] = function (event, element) { return value.call(element, event); };
      }
    });
    return graphic;
  }

  // What the page puts over every option, such as `aria`. A series may have its own `animation`.
  var overrides = {};
  function override(option) {
    if (!option || typeof option !== 'object') { return option; }
    option = Object.assign({}, option, overrides);
    if (option.baseOption) { option.baseOption = override(option.baseOption); }
    if (overrides.animation === false && option.series) {
      option.series = ec.util.map([].concat(option.series), function (series) {
        return series && typeof series === 'object' ? Object.assign({}, series, { animation: false }) : series;
      });
    }
    if (option.graphic) { option.graphic = withElement(option.graphic); }
    var toolbox = Array.isArray(option.toolbox) ? option.toolbox[0] : option.toolbox;
    var features = toolbox && toolbox.feature && Object.assign({}, toolbox.feature);
    for (var name in features) {
      if (typeof features[name].onclick === 'function') { features[name] = withThis(features[name]); }
    }
    if (features) { option.toolbox = Object.assign({}, toolbox, { feature: features }); }
    return option;
  }

  function makeChart() {
    var zr = {
      on: function (name, handler) { native.zrOn(name, handler); return zr; },
      off: function (name) { native.zrOff(name); return zr; },
      add: function (el) {
        el.__id = '__zr' + ++elementCount;
        el.__zr = { refresh: function () { sync(el); }, refreshHover: function () {}, wakeUp: function () {} };
        sync(el);
      },
      remove: function (el) {
        if (el && el.__id) { draw({ id: el.__id, $action: 'remove' }); el.__id = el.__zr = null; }
      },
      // TODO: the chart has no API for it, and no example of the gallery needs it.
      configLayer: function () {},
      getWidth: native.getWidth, getHeight: native.getHeight,
      refresh: function () {}, flush: function () {}, wakeUp: function () {},
      setCursorStyle: function () {},
      storage: { getDisplayList: function () { return []; } }
    };
    var chart = {
      setOption: function (option, notMerge, lazyUpdate) {
        native.setOption(override(option), notMerge && typeof notMerge === 'object'
          ? notMerge : { notMerge: !!notMerge, lazyUpdate: !!lazyUpdate });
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
      convertToLayout: native.convertToLayout, containPixel: native.containPixel, appendData: native.appendData,
      getWidth: native.getWidth, getHeight: native.getHeight,
      getDom: container, getZr: function () { return zr; }, getDevicePixelRatio: native.getDevicePixelRatio,
      resize: function () {}, clear: native.clear, dispose: function () {}, isDisposed: function () { return false; },
      showLoading: function (name, cfg) {
        native.showLoading(typeof name === 'string' ? name : 'default', typeof name === 'string' ? cfg : name);
      },
      hideLoading: native.hideLoading
    };
    return chart;
  }

  var ec = global.echarts;
  ec.registerMap = function (name, map, specialAreas) {
    native.registerMap(name, specialAreas ? { geoJSON: map, specialAreas: specialAreas } : map);
  };
  ec.registerTransform = function (transform) { native.registerTransform(transform.type, transform.transform); };
  ec.registerTheme = function (name, theme) { native.registerTheme(name, theme); };
  ec.setPlatformAPI({
    measureText: function (text, font) { return { width: native.measureText(String(text), font) }; }
  });

  /// The editor's contract, as in echarts-examples: the code is the body of a function that has `myChart`, `app`
  /// and `option`. An example that only assigns `option` gets it applied.
  global.__run = function (program, isStatic, over) {
    global.__snapshot = isStatic;
    Math.random = isStatic ? seededRandom() : random;
    overrides = isStatic ? Object.assign({ animation: false }, over) : over;
    resizeListeners = [];
    var chart = makeChart();
    ec.init = ec.getInstanceByDom = function () { return chart; };
    var app = {};
    var option = program(chart, app);
    if (!native.isApplied() && option && typeof option === 'object') { chart.setOption(option); }
  };
  global.__resized = function () { resizeListeners.forEach(function (fn) { fn(); }); };
})
