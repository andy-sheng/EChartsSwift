option = {
  legend: { top: 4 },
  grid: { height: 220, left: 60, top: 30, width: 380 },
  xAxis: { type: 'value' },
  yAxis: { type: 'category', data: ['A', 'B', 'C', 'D'] },
  series: [
    { type: 'bar', name: 'x', stack: 's', data: [12, 18, 9, 15] },
    { type: 'bar', name: 'y', stack: 's', data: [8, 6, 11, 7] }
  ]
};
