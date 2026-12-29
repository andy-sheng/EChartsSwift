option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 400 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: [{ type: 'value' }, { type: 'value' }],
  series: [
    { type: 'line', name: 'a', data: [120, 132, 101, 134, 90] },
    { type: 'line', name: 'b', yAxisIndex: 1, data: [2.2, 4.9, 7, 2.3, 2.5] }
  ]
};
