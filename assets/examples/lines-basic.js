option = {
  grid: { bottom: 30, left: 40, right: 20, top: 20 },
  xAxis: { type: 'value', max: 20, min: 0 },
  yAxis: { type: 'value', max: 20, min: 0 },
  series: [
    {
      type: 'lines',
      coordinateSystem: 'cartesian2d',
      lineStyle: { opacity: 1, width: 2 },
      data: [
        { coords: [[2, 2], [8, 12]] },
        { coords: [[8, 12], [14, 6]] },
        { coords: [[14, 6], [18, 16]] },
        {
          coords: [[2, 16], [18, 16]],
          lineStyle: { curveness: 0.3 }
        }
      ]
    }
  ]
};
