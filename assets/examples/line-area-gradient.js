option = {
  grid: { height: 240, left: 50, top: 20, width: 380 },
  xAxis: { type: 'category', boundaryGap: false, data: ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'line',
      areaStyle: {},
      smooth: true,
      data: [10, 22, 18, 35, 28, 42, 30, 48]
    }
  ]
};
