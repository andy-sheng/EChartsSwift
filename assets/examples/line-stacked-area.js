option = {
  title: { text: 'Stacked Area Chart' },
  tooltip: {
    axisPointer: {
      type: 'cross',
      label: { backgroundColor: '#6a7985' }
    },
    trigger: 'axis'
  },
  legend: { data: ['Email', 'Union Ads', 'Video Ads', 'Direct', 'Search Engine'] },
  toolbox: {
    feature: {
      saveAsImage: {}
    }
  },
  xAxis: [
    {
      type: 'category',
      boundaryGap: false,
      data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
    }
  ],
  yAxis: [{ type: 'value' }],
  series: [
    {
      type: 'line',
      name: 'Email',
      areaStyle: {},
      emphasis: { focus: 'series' },
      stack: 'Total',
      data: [120, 132, 101, 134, 90, 230, 210]
    },
    {
      type: 'line',
      name: 'Union Ads',
      areaStyle: {},
      emphasis: { focus: 'series' },
      stack: 'Total',
      data: [220, 182, 191, 234, 290, 330, 310]
    },
    {
      type: 'line',
      name: 'Video Ads',
      areaStyle: {},
      emphasis: { focus: 'series' },
      stack: 'Total',
      data: [150, 232, 201, 154, 190, 330, 410]
    },
    {
      type: 'line',
      name: 'Direct',
      areaStyle: {},
      emphasis: { focus: 'series' },
      stack: 'Total',
      data: [320, 332, 301, 334, 390, 330, 320]
    },
    {
      type: 'line',
      name: 'Search Engine',
      areaStyle: {},
      emphasis: { focus: 'series' },
      label: { show: true, position: 'top' },
      stack: 'Total',
      data: [820, 932, 901, 934, 1290, 1330, 1320]
    }
  ]
};
