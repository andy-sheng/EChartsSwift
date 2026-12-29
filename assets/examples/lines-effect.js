option = {
  grid: { bottom: 30, left: 40, right: 20, top: 20 },
  xAxis: { type: 'value', max: 20, min: 0 },
  yAxis: { type: 'value', max: 20, min: 0 },
  series: [
    {
      type: 'lines',
      coordinateSystem: 'cartesian2d',
      effect: { show: true, color: '#ff7043', period: 4, symbol: 'circle', symbolSize: 8, trailLength: 0.6 },
      lineStyle: { color: '#409eff', opacity: 0.6, width: 2 },
      zlevel: 1,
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
