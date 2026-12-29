option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E', 'F', 'G'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'line', name: 'hi', smooth: true, data: [20, 32, 28, 40, 35, 48, 42] },
    { type: 'line', name: 'lo', smooth: true, data: [10, 15, 12, 20, 17, 24, 21] }
  ]
};
