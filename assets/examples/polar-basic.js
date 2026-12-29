option = {
  polar: { center: ['50%', '54%'], radius: '70%' },
  angleAxis: { type: 'value', startAngle: 0 },
  radiusAxis: { type: 'value' },
  series: [
    {
      type: 'scatter',
      coordinateSystem: 'polar',
      symbolSize: 10,
      data: [
        [1, 0],
        [2, 40],
        [3, 80],
        [4, 120],
        [5, 160],
        [6, 200],
        [7, 240],
        [8, 280],
        [9, 320],
        [10, 360]
      ]
    }
  ]
};
