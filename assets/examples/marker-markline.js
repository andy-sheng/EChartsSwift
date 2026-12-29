option = {
  grid: { height: 200, left: 50, top: 20, width: 300 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'line',
      markLine: { data: [{ type: 'average', name: 'Avg' }, { name: 'Target', yAxis: 35 }] },
      data: [10, 40, 25, 15, 30]
    }
  ]
};
