option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', name: 'day', data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'] },
  yAxis: { type: 'value', name: 'count' },
  series: [
    { type: 'bar', name: 'in', data: [12, 18, 15, 22, 19] },
    { type: 'bar', name: 'out', data: [9, 14, 11, 17, 13] }
  ]
};
