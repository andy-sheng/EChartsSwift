option = {
  baseOption: {
    title: { text: 'Timeline', left: 'center' },
    grid: { height: 260, left: 55, top: 60, width: 400 },
    xAxis: { type: 'category', data: ['A', 'B', 'C', 'D'] },
    yAxis: { type: 'value' },
    timeline: {
      autoPlay: false,
      axisType: 'time',
      bottom: 0,
      currentIndex: 1,
      left: '10%',
      right: '10%',
      data: ['2010-01-01', '2011-01-01', '2012-01-01']
    },
    series: [{ type: 'bar', data: [10, 20, 30, 40] }]
  },
  options: [
    {
      title: { text: 'Year 2010' },
      series: [{ type: 'bar', data: [10, 20, 30, 40] }]
    },
    {
      title: { text: 'Year 2011' },
      series: [{ type: 'bar', data: [40, 30, 20, 10] }]
    },
    {
      title: { text: 'Year 2012' },
      series: [{ type: 'bar', data: [25, 35, 15, 45] }]
    }
  ]
};
