option = {
  grid: { height: 240, left: 50, top: 20, width: 450 },
  xAxis: { type: 'category', data: ['g0', 'g1', 'g2', 'g3', 'g4', 'g5', 'g6'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'boxplot',
      data: [
        [20, 30, 40, 50, 62],
        [29, 39, 49, 59, 71],
        [38, 48, 58, 68, 80],
        [27, 37, 47, 57, 69],
        [36, 46, 56, 66, 78],
        [25, 35, 45, 55, 67],
        [34, 44, 54, 64, 76]
      ]
    }
  ]
};
