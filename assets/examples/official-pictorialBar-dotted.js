// Generate data — upstream fills these three arrays from `Math.random() * 200` off `+new Date()`;
// the deterministic arrays the native pane plots are inlined verbatim instead (DEVIATION 1).
let category = ["2024-1-2","2024-1-3","2024-1-4","2024-1-5","2024-1-6","2024-1-7","2024-1-8","2024-1-9","2024-1-10","2024-1-11","2024-1-12","2024-1-13","2024-1-14","2024-1-15","2024-1-16","2024-1-17","2024-1-18","2024-1-19","2024-1-20","2024-1-21"];
let barData = [159.39, 0.37, 82.01, 40.82, 86.81, 136.75, 3.05, 86.01, 162.23, 44.07, 5.6, 148.4, 129.43, 111.99, 17.5, 145.32, 66.97, 141.64, 145.34, 168.01];
let lineData = [213.93, 105.46, 270.31, 178.4, 114.28, 294.36, 107.77, 282.53, 287.8, 114.03, 150.53, 207.38, 302.64, 277.71, 52.6, 340.06, 173.49, 184.55, 153.58, 346.65];

// option
option = {
  backgroundColor: '#0f375f',
  tooltip: {
    trigger: 'axis',
    axisPointer: {
      type: 'shadow'
    }
  },
  legend: {
    data: ['line', 'bar'],
    textStyle: {
      color: '#ccc'
    }
  },
  xAxis: {
    data: category,
    axisLine: {
      lineStyle: {
        color: '#ccc'
      }
    }
  },
  yAxis: {
    splitLine: { show: false },
    axisLine: {
      lineStyle: {
        color: '#ccc'
      }
    }
  },
  series: [
    {
      name: 'line',
      type: 'line',
      smooth: true,
      showAllSymbol: true,
      symbol: 'emptyCircle',
      symbolSize: 15,
      data: lineData
    },
    {
      name: 'bar',
      type: 'bar',
      barWidth: 10,
      itemStyle: {
        borderRadius: 5,
        color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
          { offset: 0, color: '#14c8d4' },
          { offset: 1, color: '#43eec6' }
        ])
      },
      data: barData
    },
    {
      name: 'line',
      type: 'bar',
      barGap: '-100%',
      barWidth: 10,
      itemStyle: {
        color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
          { offset: 0, color: 'rgba(20,200,212,0.5)' },
          { offset: 0.2, color: 'rgba(20,200,212,0.2)' },
          { offset: 1, color: 'rgba(20,200,212,0)' }
        ])
      },
      z: -12,
      data: lineData
    },
    {
      name: 'dotted',
      type: 'pictorialBar',
      symbol: 'rect',
      itemStyle: {
        color: '#0f375f'
      },
      symbolRepeat: true,
      symbolSize: [12, 4],
      symbolMargin: 1,
      z: -10,
      data: lineData
    }
  ]
};
