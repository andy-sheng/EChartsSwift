option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'value' },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'scatter',
      name: 'p',
      itemStyle: { color: '#61a0a8' },
      symbolSize: 12,
      data: [[10, 8], [15, 14], [8, 11]]
    },
    {
      type: 'scatter',
      name: 'q',
      itemStyle: { color: '#d48265' },
      symbolSize: 12,
      data: [[12, 18], [20, 7], [16, 15]]
    }
  ]
};
