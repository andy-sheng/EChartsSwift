option = {
  grid: { height: 230, left: 50, top: 30, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'bar',
      itemStyle: {
        decal: {
          color: 'rgba(255, 255, 255, 0.9)',
          dashArrayX: [[8, 8], [0, 8, 8, 0]],
          dashArrayY: [6, 0],
          symbol: 'circle',
          symbolSize: 0.8
        }
      },
      data: [22, 20, 15, 28, 18]
    }
  ]
};
