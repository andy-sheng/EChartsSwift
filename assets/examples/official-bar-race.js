// DEVIATION: the official source fills `data` with 5 `Math.round(Math.random() * 200)` values. The identical
// pinned array the native pane starts from is inlined here instead, so frame 0 is diffable. Everything below
// — including `run()`, which keeps rolling fresh random values — is the official source.
const data = [117, 42, 178, 96, 151];
const deltas = [[83, 1270, 43, 155, 74], [120, 35, 1600, 89, 51], [61, 144, 72, 1320, 96], [930, 88, 117, 46, 181], [151, 73, 99, 165, 1110], [42, 191, 1280, 57, 136], [176, 1050, 38, 143, 64], [69, 121, 184, 970, 53]];
let step = 0;
const categories = ['A', 'B', 'C', 'D', 'E'];
function pairedData() {
  return data.map(function (value, index) { return [value, categories[index]]; });
}

option = {
  xAxis: {
    max: 'dataMax'
  },
  yAxis: {
    type: 'category',
    data: ['C', 'E', 'A', 'D', 'B'],
    inverse: true,
    animationDuration: 300,
    animationDurationUpdate: 300,
    max: 2 // only the largest 3 bars will be displayed
  },
  series: [
    {
      realtimeSort: true,
      name: 'X',
      type: 'bar',
      data: pairedData(),
      label: {
        show: true,
        position: 'right',
        valueAnimation: true
      }
    }
  ],
  legend: {
    show: true
  },
  animationDuration: 0,
  animationDurationUpdate: 3000,
  animationEasing: 'linear',
  animationEasingUpdate: 'linear'
};

function run() {
  for (var i = 0; i < data.length; ++i) {
    data[i] += deltas[step % deltas.length][i];
  }
  step++;
  myChart.setOption({
    series: [
      {
        type: 'bar',
        data: pairedData()
      }
    ]
  });
}

if (!__snapshot) {
  setTimeout(function () {
    run();
  }, 0);
  setInterval(function () {
    run();
  }, 3000);
}
