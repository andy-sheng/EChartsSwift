// A signal with a sharp peak in the middle, which has to survive the sampling.
var data = [];
for (var i = 0; i < 10000; i++) {
  data.push([i, Math.sin(i * 0.01) * 40 + Math.cos(i * 0.043) * 18 + (i === 5000 ? 260 : 0)]);
}

option = {
  grid: { bottom: 30, left: 50, right: 20, top: 20 },
  xAxis: { type: 'value', max: 10000, min: 0 },
  yAxis: { type: 'value' },
  series: [{ type: 'line', sampling: 'lttb', showSymbol: false, data: data }]
};
