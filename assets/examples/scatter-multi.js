option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 380 },
  xAxis: { type: 'value' },
  yAxis: { type: 'value' },
  series: [
    { type: 'scatter', name: 'p', data: [[10, 8.04], [8, 6.95], [13, 7.58], [9, 8.81], [11, 8.33]] },
    {
      type: 'scatter',
      name: 'q',
      data: [[10, 7.46], [8, 6.77], [13, 12.74], [9, 7.11], [11, 7.81]]
    }
  ]
};
