option = {
  tooltip: { trigger: 'axis' },
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E', 'F'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'line', name: 'u', data: [12, 18, 15, 22, 19, 26] },
    { type: 'line', name: 'v', data: [8, 11, 14, 9, 16, 13] }
  ]
};
