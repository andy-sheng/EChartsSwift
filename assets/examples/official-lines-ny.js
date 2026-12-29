echarts.registerMap('world', {{geo/world.json}});

// The 32 upstream chunks (ROOT_PATH + '/data/asset/data/links-ny/links_ny_<idx>.bin'), inlined as
// base64 — the identical ArrayBuffers the XHRs returned. Everything below is the example, verbatim.
var LINKS_NY_CHUNKS = [
  '{{base64:data/links-ny/links_ny_0.bin}}',
  '{{base64:data/links-ny/links_ny_1.bin}}',
  '{{base64:data/links-ny/links_ny_2.bin}}',
  '{{base64:data/links-ny/links_ny_3.bin}}',
  '{{base64:data/links-ny/links_ny_4.bin}}',
  '{{base64:data/links-ny/links_ny_5.bin}}',
  '{{base64:data/links-ny/links_ny_6.bin}}',
  '{{base64:data/links-ny/links_ny_7.bin}}',
  '{{base64:data/links-ny/links_ny_8.bin}}',
  '{{base64:data/links-ny/links_ny_9.bin}}',
  '{{base64:data/links-ny/links_ny_10.bin}}',
  '{{base64:data/links-ny/links_ny_11.bin}}',
  '{{base64:data/links-ny/links_ny_12.bin}}',
  '{{base64:data/links-ny/links_ny_13.bin}}',
  '{{base64:data/links-ny/links_ny_14.bin}}',
  '{{base64:data/links-ny/links_ny_15.bin}}',
  '{{base64:data/links-ny/links_ny_16.bin}}',
  '{{base64:data/links-ny/links_ny_17.bin}}',
  '{{base64:data/links-ny/links_ny_18.bin}}',
  '{{base64:data/links-ny/links_ny_19.bin}}',
  '{{base64:data/links-ny/links_ny_20.bin}}',
  '{{base64:data/links-ny/links_ny_21.bin}}',
  '{{base64:data/links-ny/links_ny_22.bin}}',
  '{{base64:data/links-ny/links_ny_23.bin}}',
  '{{base64:data/links-ny/links_ny_24.bin}}',
  '{{base64:data/links-ny/links_ny_25.bin}}',
  '{{base64:data/links-ny/links_ny_26.bin}}',
  '{{base64:data/links-ny/links_ny_27.bin}}',
  '{{base64:data/links-ny/links_ny_28.bin}}',
  '{{base64:data/links-ny/links_ny_29.bin}}',
  '{{base64:data/links-ny/links_ny_30.bin}}',
  '{{base64:data/links-ny/links_ny_31.bin}}'
];

var CHUNK_COUNT = 32;

var dataCount = 0;

function fetchData(idx) {
  if (idx >= CHUNK_COUNT) {
    return;
  }
  // Upstream: an XMLHttpRequest for `dataURL` with responseType 'arraybuffer'. Inlined instead — the
  // decoded bytes ARE `this.response`, so the callback body below is unchanged.
  var bin = atob(LINKS_NY_CHUNKS[idx]);
  var bytes = new Uint8Array(bin.length);
  for (var b = 0; b < bin.length; b++) {
    bytes[b] = bin.charCodeAt(b);
  }

  var rawData = new Float32Array(bytes.buffer);
  var data = new Float64Array(rawData.length - 2);
  var offsetX = rawData[0];
  var offsetY = rawData[1];
  var off = 0;
  var addedDataCount = 0;
  for (var i = 2; i < rawData.length; ) {
    var count = rawData[i++];
    data[off++] = count;
    for (var k = 0; k < count; k++) {
      var x = rawData[i++] + offsetX;
      var y = rawData[i++] + offsetY;
      data[off++] = x;
      data[off++] = y;

      addedDataCount++;
    }
  }

  myChart.appendData({
    seriesIndex: 0,
    data: data
  });

  dataCount += addedDataCount;

  if (idx + 1 < CHUNK_COUNT) {
    if (window.__captureDemoAfter) {
      // The interaction oracle advances the official async chunk chain on a logical clock. Do not
      // replace global setTimeout: ECharts' own scheduler still needs its internal timers.
      window.__capturedDemoAfters.push(function () { fetchData(idx + 1); });
    }
    else {
      fetchData(idx + 1);
    }
  }
}

option = {
  progressive: 20000,
  backgroundColor: '#111',
  geo: {
    center: [-74.04327099998152, 40.86737600240287],
    zoom: 360,
    map: 'world',
    roam: true,
    silent: true,
    itemStyle: {
      color: 'transparent',
      borderColor: 'rgba(255,255,255,0.1)',
      borderWidth: 1
    }
  },
  series: [
    {
      type: 'lines',

      coordinateSystem: 'geo',

      blendMode: 'lighter',

      dimensions: ['value'],

      data: new Float64Array(),
      polyline: true,
      large: true,

      lineStyle: {
        color: 'orange',
        width: 0.5,
        opacity: 0.3
      }
    }
  ]
};

// Upstream's chunks arrived asynchronously, i.e. AFTER the editor had applied `option`; our decode is
// synchronous, so apply it here — appendData needs the series to exist already.
myChart.setOption(option);

if (window.__captureDemoAfter) {
  // Keep the first chunk on the same explicit logical clock as Native. The interaction scenario
  // advances it before the baseline, then advances the remaining queued chunks one at a time.
  window.__capturedDemoAfters.push(function () { fetchData(0); });
}
else {
  fetchData(0);
}

// The default snapshot delay is intentionally short for ordinary charts, but this example paints
// 624k polylines progressively. Hold the reference capture until ZRender has stopped producing paint
// frames for a short quiet window; walking the heavyweight display list while it is rendering puts
// enough memory pressure on WebKit to terminate the content process.
if (__snapshot) {
  window.__echartsSnapshotReady = false;
  var lastStreetPaint = Date.now();
  myChart.getZr().on('rendered', function () {
    lastStreetPaint = Date.now();
  });
  setTimeout(function waitForStreetPaintToSettle() {
    if (Date.now() - lastStreetPaint < 500) {
      setTimeout(waitForStreetPaintToSettle, 100);
      return;
    }
    window.__echartsSnapshotReady = true;
  }, 500);
}
