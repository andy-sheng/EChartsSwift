option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'bar', name: 'A', stack: 'total', data: [10, 22, 28, 13, 27] },
    { type: 'bar', name: 'B', stack: 'total', data: [15, 18, 9, 24, 12] }
  ]
};
