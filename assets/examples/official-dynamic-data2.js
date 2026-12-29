// Upstream's `Math.random()` — replaced by a seeded LCG the Swift side reproduces bit for bit, so both
// panes walk the SAME line and stay diffable (see the file header). Nothing else about the walk changes.
var __seed = 19971003;
function rand() {
  __seed = (Math.imul(__seed, 1664525) + 1013904223) >>> 0;
  return __seed / 4294967296;
}

function randomData() {
  now = new Date(+now + oneDay);
  value = value + rand() * 21 - 10;
  return {
    name: now.toString(),
    value: [
      [now.getFullYear(), now.getMonth() + 1, now.getDate()].join('/'),
      Math.round(value)
    ]
  };
}

let data = [];
let now = new Date(1997, 9, 3);
let oneDay = 24 * 3600 * 1000;
let value = rand() * 1000;
for (var i = 0; i < 1000; i++) {
  data.push(randomData());
}

option = {
  title: {
    text: 'Dynamic Data & Time Axis'
  },
  tooltip: {
    trigger: 'axis',
    formatter: function (params) {
      params = params[0];
      var date = new Date(params.name);
      return (
        date.getDate() +
        '/' +
        (date.getMonth() + 1) +
        '/' +
        date.getFullYear() +
        ' : ' +
        params.value[1]
      );
    },
    axisPointer: {
      animation: false
    }
  },
  xAxis: {
    type: 'time',
    splitLine: {
      show: false
    }
  },
  yAxis: {
    type: 'value',
    boundaryGap: [0, '100%'],
    splitLine: {
      show: false
    }
  },
  series: [
    {
      name: 'Fake Data',
      type: 'line',
      showSymbol: false,
      data: data
    }
  ]
};

setInterval(function () {
  for (var i = 0; i < 5; i++) {
    data.shift();
    data.push(randomData());
  }

  myChart.setOption({
    series: [
      {
        data: data
      }
    ]
  });
}, 1000);
