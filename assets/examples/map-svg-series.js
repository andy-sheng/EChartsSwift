echarts.registerMap('toySVGSeries', { svg: "<svg width=\"200\" height=\"120\" viewBox=\"0 0 200 120\">\n  <rect name=\"alpha\" x=\"10\" y=\"10\" width=\"60\" height=\"90\" fill=\"#4e79a7\"/>\n  <circle name=\"beta\" cx=\"120\" cy=\"55\" r=\"40\" fill=\"#e15759\"/>\n  <path name=\"gamma\" d=\"M150 100 L190 100 L170 20 Z\" fill=\"#59a14f\"/>\n</svg>" });

option = {
  visualMap: {
    type: 'continuous',
    calculable: true,
    inRange: { color: ['#e0f3f8', '#91bfdb', '#d94e5d'] },
    max: 100,
    min: 0
  },
  series: [
    {
      type: 'map',
      bottom: 40,
      label: { show: true },
      left: 40,
      map: 'toySVGSeries',
      right: 40,
      roam: true,
      top: 40,
      data: [{ name: 'alpha', value: 20 }, { name: 'beta', value: 60 }, { name: 'gamma', value: 95 }]
    }
  ]
};
