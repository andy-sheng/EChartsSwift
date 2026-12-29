option = {
  visualMap: { bottom: 0, left: 'center', max: 8, min: 0, orient: 'horizontal' },
  grid: { height: 220, left: 40, top: 20, width: 300 },
  xAxis: { type: 'category', data: ['x0', 'x1', 'x2', 'x3', 'x4'] },
  yAxis: { type: 'category', data: ['y0', 'y1', 'y2', 'y3', 'y4'] },
  series: [
    {
      type: 'heatmap',
      data: [
        [0, 0, 0],
        [0, 1, 3],
        [0, 2, 6],
        [0, 3, 0],
        [0, 4, 3],
        [1, 0, 2],
        [1, 1, 5],
        [1, 2, 8],
        [1, 3, 2],
        [1, 4, 5],
        [2, 0, 4],
        [2, 1, 7],
        [2, 2, 1],
        [2, 3, 4],
        [2, 4, 7],
        [3, 0, 6],
        [3, 1, 0],
        [3, 2, 3],
        [3, 3, 6],
        [3, 4, 0],
        [4, 0, 8],
        [4, 1, 2],
        [4, 2, 5],
        [4, 3, 8],
        [4, 4, 2]
      ]
    }
  ]
};
