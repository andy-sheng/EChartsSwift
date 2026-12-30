option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', data: ['Q1', 'Q2', 'Q3', 'Q4'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'bar', name: 'A', data: [12, 18, 14, 22] },
    { type: 'bar', name: 'B', data: [9, 15, 20, 11] },
    { type: 'bar', name: 'C', data: [6, 8, 13, 17] }
  ]
};
