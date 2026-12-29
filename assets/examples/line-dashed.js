option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E', 'F'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'line', name: 'actual', data: [12, 18, 15, 22, 19, 26] },
    {
      type: 'line',
      name: 'target',
      lineStyle: { type: 'dashed' },
      data: [14, 16, 17, 20, 21, 24]
    }
  ]
};
