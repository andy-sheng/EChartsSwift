var startTime = 1700000000000;
var categories = ['categoryA', 'categoryB', 'categoryC'];

// Data pre-generated from the upstream Math.random() generator (see the file header) and inlined so
// both panes — and successive snapshots — show the SAME chart.
var data = [
  { name: 'Nodes', value: [0, 1700000000000, 1700000001508, 1508], itemStyle: { normal: { color: '#75d874' } } },
  { name: 'JS Heap', value: [0, 1700000002810, 1700000008169, 5359], itemStyle: { normal: { color: '#7b9ce1' } } },
  { name: 'JS Heap', value: [0, 1700000008900, 1700000013974, 5074], itemStyle: { normal: { color: '#7b9ce1' } } },
  { name: 'Nodes', value: [0, 1700000014049, 1700000014748, 699], itemStyle: { normal: { color: '#75d874' } } },
  { name: 'Nodes', value: [0, 1700000014929, 1700000023198, 8269], itemStyle: { normal: { color: '#75d874' } } },
  { name: 'Documents', value: [0, 1700000023446, 1700000029720, 6274], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'Listeners', value: [0, 1700000031615, 1700000035582, 3967], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'JS Heap', value: [0, 1700000037535, 1700000046120, 8585], itemStyle: { normal: { color: '#7b9ce1' } } },
  { name: 'Documents', value: [0, 1700000046699, 1700000047877, 1178], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'GPU Memory', value: [0, 1700000048494, 1700000050301, 1807], itemStyle: { normal: { color: '#dc77dc' } } },
  { name: 'Listeners', value: [1, 1700000000000, 1700000003724, 3724], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'JS Heap', value: [1, 1700000004819, 1700000005415, 596], itemStyle: { normal: { color: '#7b9ce1' } } },
  { name: 'Listeners', value: [1, 1700000005827, 1700000010103, 4276], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'Listeners', value: [1, 1700000010731, 1700000015263, 4532], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'GPU Memory', value: [1, 1700000015863, 1700000022853, 6990], itemStyle: { normal: { color: '#dc77dc' } } },
  { name: 'Listeners', value: [1, 1700000023341, 1700000028593, 5252], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'GPU Memory', value: [1, 1700000030343, 1700000033222, 2879], itemStyle: { normal: { color: '#dc77dc' } } },
  { name: 'Documents', value: [1, 1700000035182, 1700000039363, 4181], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'Documents', value: [1, 1700000040877, 1700000045767, 4890], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'Listeners', value: [1, 1700000045845, 1700000053491, 7646], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'GPU Memory', value: [2, 1700000000000, 1700000003137, 3137], itemStyle: { normal: { color: '#dc77dc' } } },
  { name: 'Listeners', value: [2, 1700000004528, 1700000010327, 5799], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'GPU Memory', value: [2, 1700000011239, 1700000020686, 9447], itemStyle: { normal: { color: '#dc77dc' } } },
  { name: 'Listeners', value: [2, 1700000021634, 1700000022241, 607], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'Listeners', value: [2, 1700000023644, 1700000033575, 9931], itemStyle: { normal: { color: '#e0bc78' } } },
  { name: 'Documents', value: [2, 1700000035219, 1700000039077, 3858], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'JS Heap', value: [2, 1700000040414, 1700000045031, 4617], itemStyle: { normal: { color: '#7b9ce1' } } },
  { name: 'Documents', value: [2, 1700000045367, 1700000045957, 590], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'Documents', value: [2, 1700000047493, 1700000049969, 2476], itemStyle: { normal: { color: '#bd6d6c' } } },
  { name: 'GPU Memory', value: [2, 1700000050751, 1700000051557, 806], itemStyle: { normal: { color: '#dc77dc' } } }
];

function renderItem(params, api) {
  var categoryIndex = api.value(0);
  var start = api.coord([api.value(1), categoryIndex]);
  var end = api.coord([api.value(2), categoryIndex]);
  var height = api.size([0, 1])[1] * 0.6;

  var rectShape = echarts.graphic.clipRectByRect(
    {
      x: start[0],
      y: start[1] - height / 2,
      width: end[0] - start[0],
      height: height
    },
    {
      x: params.coordSys.x,
      y: params.coordSys.y,
      width: params.coordSys.width,
      height: params.coordSys.height
    }
  );

  return (
    rectShape && {
      type: 'rect',
      transition: ['shape'],
      shape: rectShape,
      style: api.style()
    }
  );
}

option = {
  tooltip: {
    formatter: function (params) {
      return params.marker + params.name + ': ' + params.value[3] + ' ms';
    }
  },
  title: {
    text: 'Profile',
    left: 'center'
  },
  dataZoom: [
    {
      type: 'slider',
      filterMode: 'weakFilter',
      showDataShadow: false,
      top: 400,
      labelFormatter: ''
    },
    {
      type: 'inside',
      filterMode: 'weakFilter'
    }
  ],
  grid: {
    height: 300
  },
  xAxis: {
    min: startTime,
    scale: true,
    axisLabel: {
      formatter: function (val) {
        return Math.max(0, val - startTime) + ' ms';
      }
    }
  },
  yAxis: {
    data: categories
  },
  series: [
    {
      type: 'custom',
      renderItem: renderItem,
      itemStyle: {
        opacity: 0.8
      },
      encode: {
        x: [1, 2],
        y: 0
      },
      data: data
    }
  ]
};
