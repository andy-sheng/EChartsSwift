option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'bar', name: 'p', stack: 'x', data: [8, 12, 10, 14, 9] },
    { type: 'bar', name: 'q', stack: 'x', data: [6, 5, 9, 4, 7] }
  ]
};
