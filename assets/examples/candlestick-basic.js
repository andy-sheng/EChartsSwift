option = {
  grid: { height: 260, left: 50, top: 20, width: 440 },
  xAxis: { type: 'category', data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'] },
  yAxis: { type: 'value', scale: true },
  series: [
    {
      type: 'candlestick',
      data: [
        [20, 34, 18, 38],
        [34, 28, 25, 40],
        [28, 42, 26, 45],
        [42, 38, 35, 48],
        [38, 50, 36, 55],
        [50, 46, 44, 58]
      ]
    }
  ]
};
