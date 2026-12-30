option = {
  visualMap: {
    type: 'continuous',
    calculable: true,
    inRange: { color: ['#313695', '#74add1', '#fee090', '#f46d43', '#a50026'] },
    max: 10,
    min: 0
  },
  grid: { bottom: 40, left: 50, right: 20, top: 20 },
  xAxis: { type: 'category', data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri'] },
  yAxis: { type: 'category', data: ['AM', 'PM', 'Eve'] },
  series: [
    {
      type: 'heatmap',
      data: [
        [0, 0, 1],
        [1, 0, 3],
        [2, 0, 5],
        [3, 0, 7],
        [4, 0, 9],
        [0, 1, 2],
        [1, 1, 4],
        [2, 1, 6],
        [3, 1, 8],
        [4, 1, 10],
        [0, 2, 0],
        [1, 2, 2],
        [2, 2, 4],
        [3, 2, 6],
        [4, 2, 8]
      ]
    }
  ]
};
