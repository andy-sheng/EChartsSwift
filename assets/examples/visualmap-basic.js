option = {
  visualMap: {
    type: 'continuous',
    calculable: true,
    dimension: 1,
    inRange: { color: ['#50a3ba', '#eac736', '#d94e5d'] },
    max: 100,
    min: 0
  },
  grid: { bottom: 30, left: 40, right: 20, top: 20 },
  xAxis: { type: 'value' },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'scatter',
      symbolSize: 16,
      data: [[10, 5], [20, 22], [30, 40], [40, 55], [50, 70], [60, 85], [70, 95], [80, 100]]
    }
  ]
};
