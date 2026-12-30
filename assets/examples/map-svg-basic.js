echarts.registerMap('toySVG', { svg: "<svg width=\"200\" height=\"120\" viewBox=\"0 0 200 120\">\n  <rect name=\"alpha\" x=\"10\" y=\"10\" width=\"60\" height=\"90\" fill=\"#4e79a7\"/>\n  <circle name=\"beta\" cx=\"120\" cy=\"55\" r=\"40\" fill=\"#e15759\"/>\n  <path name=\"gamma\" d=\"M150 100 L190 100 L170 20 Z\" fill=\"#59a14f\"/>\n</svg>" });

option = {
  geo: {
    bottom: 20,
    emphasis: {
      itemStyle: { borderColor: '#111', borderWidth: 2 }
    },
    label: { show: true },
    left: 20,
    map: 'toySVG',
    right: 20,
    roam: true,
    top: 20
  }
};
