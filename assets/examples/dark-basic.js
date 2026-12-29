option = {
  grid: { height: 200, left: 50, top: 20, width: 300 },
  xAxis: {
    type: 'category',
    axisLabel: { color: 'rgba(203,203,206,1)' },
    axisLine: {
      lineStyle: { color: 'rgba(203,203,206,1)' }
    },
    data: ['A', 'B', 'C', 'D']
  },
  yAxis: {
    type: 'value',
    axisLabel: { color: 'rgba(203,203,206,1)' },
    splitLine: {
      lineStyle: { color: 'rgba(40,44,52,1)' }
    }
  },
  backgroundColor: 'rgba(4,8,16,1)',
  textStyle: { color: 'rgba(203,203,206,1)' },
  series: [{ type: 'bar', data: [10, 20, 30, 40] }]
};
