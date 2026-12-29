const grid = {
  left: 80,
  right: 50
};
// upstream: `myChart.getWidth() - grid.left - grid.right` (see DEVIATIONS in the Swift header).
const width = document.getElementById('main').clientWidth - grid.left - grid.right;
const data = [];
for (let day = 0; day < 7; ++day) {
  for (let i = 0; i < 1000; ++i) {
    const y = Math.tan(i) / 2 + 7;
    data.push([day, y, 0]);
  }
}
let jitterState = 0x2545F4914F6CDD1Dn;
const jitterMask = 0xFFFFFFFFFFFFFFFFn;
Math.random = function () {
  let x = jitterState;
  x ^= x >> 12n;
  x ^= (x << 25n) & jitterMask;
  x ^= x >> 27n;
  jitterState = x & jitterMask;
  const value = ((x * 0x2545F4914F6CDD1Dn) & jitterMask) >> 11n;
  return Number(value) / 9007199254740992;
};
option = {
  title: {
    text: 'Scatter with Jittering'
  },
  grid,
  xAxis: {
    type: 'category',
    jitter: (width / 7) * 0.8,
    data: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
  },
  yAxis: {
    type: 'value',
    max: 10,
    min: 0
  },
  series: [
    {
      name: 'Sleeping Hours',
      type: 'scatter',
      progressive: 0,
      data,
      colorBy: 'data',
      itemStyle: {
        opacity: 0.4
      }
    }
  ]
};
