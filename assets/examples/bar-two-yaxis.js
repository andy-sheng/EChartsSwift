option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', data: ['Jan', 'Feb', 'Mar', 'Apr', 'May'] },
  yAxis: [{ type: 'value', name: 'vol' }, { type: 'value', name: 'rate' }],
  series: [
    { type: 'bar', name: 'vol', data: [20, 35, 28, 42, 30] },
    { type: 'line', name: 'rate', yAxisIndex: 1, data: [1.2, 2.1, 1.8, 2.6, 2] }
  ]
};
