option = {
  toolbox: {
    feature: {
      dataZoom: {},
      magicType: { type: ['line', 'bar', 'stack'] },
      restore: {},
      saveAsImage: {}
    }
  },
  grid: { height: 220, left: 50, top: 40, width: 380 },
  xAxis: { type: 'category', data: ['A', 'B', 'C', 'D', 'E', 'F'] },
  yAxis: { type: 'value' },
  series: [{ type: 'bar', data: [12, 20, 15, 28, 18, 24] }]
};
