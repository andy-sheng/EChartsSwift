option = {
  tooltip: { trigger: 'axis' },
  grid: { height: 230, left: 50, top: 20, width: 400 },
  xAxis: { type: 'category', data: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l'] },
  yAxis: { type: 'value' },
  dataZoom: [{ type: 'slider', end: 70, start: 10 }],
  series: [{ type: 'bar', data: [5, 9, 7, 12, 6, 14, 8, 11, 4, 10, 13, 7] }]
};
