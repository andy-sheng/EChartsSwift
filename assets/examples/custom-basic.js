option = {
  grid: { bottom: 30, left: 40, right: 20, top: 20 },
  xAxis: { type: 'value' },
  yAxis: { type: 'value' },
  series: [{
    type: 'custom',
    data: [[0, 5], [1, 8], [2, 4], [3, 9], [4, 6]],
    renderItem: function (params, api) {
      // The top of the bar is the data point, its base is at y = 0.
      var top = api.coord([api.value(0), api.value(1)]);
      var base = api.coord([api.value(0), 0]);
      // 60% of a unit of the x axis
      var width = api.size([1, 0])[0] * 0.6;
      return {
        type: 'rect',
        shape: { x: top[0] - width / 2, y: top[1], width: width, height: base[1] - top[1] },
        style: { fill: '#5470c6' }
      };
    }
  }]
};
