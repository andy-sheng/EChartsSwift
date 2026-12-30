option = {
  grid: { height: 240, left: 50, top: 20, width: 400 },
  xAxis: { type: 'category', data: ['c1', 'c2', 'c3', 'c4', 'c5'] },
  yAxis: { type: 'value' },
  series: [
    {
      type: 'boxplot',
      data: [
        [20, 34, 46, 55, 70],
        [22, 40, 50, 62, 78],
        [15, 30, 42, 51, 66],
        [25, 38, 48, 60, 72],
        [18, 33, 44, 54, 69]
      ]
    }
  ]
};
