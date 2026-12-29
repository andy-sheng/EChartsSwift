// This example requires ECharts v5.4.0 or later

const cellSize = [80, 80];
const pieRadius = 30;

// Upstream builds these with getVirtualData() (Math.floor(Math.random() * 10000) per day) and
// Math.round(Math.random() * 24) per pie slice; the identical deterministic arrays the native pane
// uses are inlined here instead, so the two panes are diffable.
const scatterData = [["2017-02-01",3867],["2017-02-02",2326],["2017-02-03",504],["2017-02-04",5],["2017-02-05",2196],["2017-02-06",5092],["2017-02-07",2330],["2017-02-08",3166],["2017-02-09",1906],["2017-02-10",7210],["2017-02-11",4907],["2017-02-12",3764],["2017-02-13",6433],["2017-02-14",250],["2017-02-15",7319],["2017-02-16",4784],["2017-02-17",1914],["2017-02-18",2594],["2017-02-19",3290],["2017-02-20",2834],["2017-02-21",4426],["2017-02-22",6468],["2017-02-23",4068],["2017-02-24",6187],["2017-02-25",5661],["2017-02-26",1147],["2017-02-27",4745],["2017-02-28",496]];
const pieValues = [[13,7,7],[7,15,19],[9,20,17],[11,17,10],[18,5,20],[6,19,9],[13,19,2],[9,13,12],[2,3,21],[11,7,1],[13,12,7],[15,13,4],[9,21,6],[18,5,2],[3,19,18],[14,9,6],[16,10,5],[9,16,15],[4,2,15],[8,4,9],[4,9,3],[3,5,19],[21,19,20],[6,18,9],[15,6,1],[22,20,8],[0,15,17],[20,19,18]];

const pieSeries = scatterData.map(function (item, index) {
  return {
    type: 'pie',
    id: 'pie-' + index,
    center: item[0],
    radius: pieRadius,
    coordinateSystem: 'calendar',
    label: {
      formatter: '{c}',
      position: 'inside'
    },
    data: [
      { name: 'Work', value: pieValues[index][0] },
      { name: 'Entertainment', value: pieValues[index][1] },
      { name: 'Sleep', value: pieValues[index][2] }
    ]
  };
});

option = {
  tooltip: {},
  legend: {
    data: ['Work', 'Entertainment', 'Sleep'],
    bottom: 20
  },
  calendar: {
    top: 'middle',
    left: 'center',
    orient: 'vertical',
    cellSize: cellSize,
    yearLabel: {
      show: false,
      fontSize: 30
    },
    dayLabel: {
      margin: 20,
      firstDay: 1,
      nameMap: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
    },
    monthLabel: {
      show: false
    },
    range: ['2017-02']
  },
  series: [
    {
      id: 'label',
      type: 'scatter',
      coordinateSystem: 'calendar',
      symbolSize: 0,
      label: {
        show: true,
        formatter: function (params) {
          return echarts.time.format(params.value[0], '{dd}', false);
        },
        offset: [-cellSize[0] / 2 + 10, -cellSize[1] / 2 + 10],
        fontSize: 14
      },
      data: scatterData
    },
    ...pieSeries
  ]
};
