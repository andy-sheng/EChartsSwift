option = {
  grid: { height: 250, left: 40, top: 20, width: 400 },
  xAxis: { type: 'value', max: 100, min: 0 },
  yAxis: { type: 'value', max: 100, min: 0 },
  series: [
    {
      type: 'lines',
      coordinateSystem: 'cartesian2d',
      data: [
        { coords: [[10, 10], [80, 40]] },
        { coords: [[20, 60], [70, 90]] },
        { coords: [[15, 85], [90, 20]] }
      ]
    }
  ]
};
