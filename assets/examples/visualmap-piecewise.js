option = {
  visualMap: {
    type: 'piecewise',
    bottom: 0,
    dimension: 1,
    left: 'center',
    max: 30,
    min: 0,
    orient: 'horizontal',
    splitNumber: 3
  },
  grid: { height: 220, left: 50, top: 20, width: 380 },
  xAxis: { type: 'value' },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'scatter',
      symbolSize: 14,
      data: [[5, 4], [10, 12], [15, 20], [20, 8], [25, 28], [8, 16]]
    }
  ]
};
