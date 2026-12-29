option = {
  grid: { height: 200, left: 50, top: 20, width: 300 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'line',
      markArea: {
        itemStyle: { color: 'rgba(255, 173, 177, 0.4)' },
        data: [[{ yAxis: 20 }, { yAxis: 35 }]]
      },
      data: [10, 40, 25, 15, 30]
    }
  ]
};
