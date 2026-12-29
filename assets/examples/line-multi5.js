option = {
  legend: { top: 4 },
  grid: { height: 220, left: 50, top: 30, width: 420 },
  xAxis: { type: 'category', data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] },
  yAxis: { type: 'value' },
  series: [
    { type: 'line', name: 's1', data: [12, 14, 11, 17, 15, 19, 22] },
    { type: 'line', name: 's2', data: [8, 9, 13, 10, 14, 12, 16] },
    { type: 'line', name: 's3', data: [5, 7, 6, 9, 11, 8, 13] },
    { type: 'line', name: 's4', data: [18, 16, 20, 15, 19, 23, 21] },
    { type: 'line', name: 's5', data: [3, 5, 4, 7, 6, 9, 8] }
  ]
};
