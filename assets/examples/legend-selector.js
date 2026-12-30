option = {
  legend: { selector: [{ type: 'all' }, { type: 'inverse' }], top: 10, data: ['Alpha', 'Beta'] },
  grid: { bottom: 30, left: 50, right: 30, top: 60 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'line', name: 'Alpha', data: [120, 200, 150, 80, 170] },
    { type: 'line', name: 'Beta', data: [60, 90, 130, 210, 100] }
  ]
};
