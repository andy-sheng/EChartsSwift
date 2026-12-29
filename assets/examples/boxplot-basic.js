option = {
  grid: { height: 260, left: 50, top: 20, width: 440 },
  xAxis: { type: 'category', data: ['G1', 'G2', 'G3', 'G4', 'G5'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'boxplot',
      data: [
        [10, 22, 28, 35, 50],
        [15, 25, 33, 40, 55],
        [8, 18, 24, 30, 44],
        [20, 30, 38, 46, 60],
        [12, 20, 27, 36, 48]
      ]
    }
  ]
};
