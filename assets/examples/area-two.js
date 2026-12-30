option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', boundaryGap: false, data: ['A', 'B', 'C', 'D', 'E', 'F', 'G'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'line',
      name: 'hi',
      areaStyle: {},
      data: [30, 42, 35, 50, 45, 60, 55]
    },
    {
      type: 'line',
      name: 'lo',
      areaStyle: {},
      data: [12, 18, 15, 22, 19, 26, 24]
    }
  ]
};
