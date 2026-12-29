option = {
  grid: { height: 240, left: 50, top: 20, width: 400 },
  xAxis: {
    type: 'category',
    data: [
      't0', 't1', 't2', 't3', 't4', 't5', 't6', 't7', 't8', 't9', 't10', 't11', 't12', 't13', 't14',
      't15', 't16', 't17', 't18', 't19', 't20', 't21', 't22', 't23'
    ]
  },
  yAxis: { type: 'value' },
  dataZoom: [{ type: 'inside', end: 70, start: 20 }],
  series: [
    {
      type: 'line',
      data: [10, 27, 44, 21, 38, 15, 32, 9, 26, 43, 20, 37, 14, 31, 8, 25, 42, 19, 36, 13, 30, 7, 24, 41]
    }
  ]
};
