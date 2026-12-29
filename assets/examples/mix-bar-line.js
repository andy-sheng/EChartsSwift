option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', data: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'bar', name: 'volume', data: [20, 32, 25, 38, 30, 42] },
    { type: 'line', name: 'trend', data: [22, 28, 27, 34, 31, 39] }
  ]
};
