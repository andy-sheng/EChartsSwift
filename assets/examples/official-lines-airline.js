echarts.registerMap('world', {{geo/world.json}});

var data = {{data/flights.json}};

function getAirportCoord(idx) {
  return [data.airports[idx][3], data.airports[idx][4]];
}
var routes = data.routes.map(function (airline) {
  return [getAirportCoord(airline[1]), getAirportCoord(airline[2])];
});

if (__snapshot) {
  window.__echartsSnapshotReady = false;
  setTimeout(function waitForAllRoutes() {
    // Do not force `updateDisplayList` while the incremental canvas is painting: rebuilding the
    // display list between progressive frames drops the retained additive layers from the snapshot.
    var displayList = myChart.getZr().storage.getDisplayList(false);
    var routeValueCount = 0;
    for (var i = 0; i < displayList.length; i++) {
      var segs = displayList[i] && displayList[i].shape && displayList[i].shape.segs;
      if (segs && typeof segs.length === 'number') {
        routeValueCount += segs.length;
      }
    }
    if (routeValueCount < routes.length * 4) {
      setTimeout(waitForAllRoutes, 100);
      return;
    }
    requestAnimationFrame(function () {
      requestAnimationFrame(function () {
        window.__echartsSnapshotReady = true;
      });
    });
  }, 0);
}

option = {
  title: {
    text: 'World Flights',
    left: 'center',
    textStyle: {
      color: '#eee'
    }
  },
  backgroundColor: '#003',
  tooltip: {
    formatter: function (param) {
      var route = data.routes[param.dataIndex];
      return data.airports[route[1]][1] + ' > ' + data.airports[route[2]][1];
    }
  },
  geo: {
    map: 'world',
    left: 0,
    right: 0,
    silent: true,
    roam: true,
    itemStyle: {
      borderColor: '#003',
      color: '#005'
    }
  },
  series: [
    {
      type: 'lines',
      coordinateSystem: 'geo',
      data: routes,
      large: true,
      largeThreshold: 100,
      lineStyle: {
        opacity: 0.05,
        width: 0.5,
        curveness: 0.3
      },
      blendMode: 'lighter'
    }
  ]
};
