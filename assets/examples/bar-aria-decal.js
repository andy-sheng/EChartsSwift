option = {
  grid: { height: 230, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  aria: {
    decal: { show: true }
  },
  series: [
    { type: 'bar', name: 'Alpha', data: [12, 20, 15, 28, 18] },
    { type: 'bar', name: 'Beta', data: [10, 14, 22, 16, 24] }
  ]
};
