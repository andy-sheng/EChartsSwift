option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', boundaryGap: false, data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'line',
      name: 'a',
      areaStyle: {},
      stack: 'x',
      data: [10, 12, 14, 11, 13]
    },
    {
      type: 'line',
      name: 'b',
      areaStyle: {},
      stack: 'x',
      data: [8, 9, 7, 10, 6]
    },
    {
      type: 'line',
      name: 'c',
      areaStyle: {},
      stack: 'x',
      data: [5, 4, 6, 3, 7]
    }
  ]
};
