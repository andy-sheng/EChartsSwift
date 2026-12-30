// The same random numbers each time
var seed = 1;
function random() {
  return (seed = seed * 48271 % 2147483647) / 2147483647;
}
function gauss() {
  return Math.sqrt(-2 * Math.log(random())) * Math.cos(2 * Math.PI * random());
}
// Two clusters
var data = [];
for (var i = 0; i < 4000; i++) {
  data.push(i < 2000 ? [30 + gauss() * 8, 30 + gauss() * 8] : [70 + gauss() * 10, 65 + gauss() * 10]);
}

option = {
  grid: { bottom: 30, left: 40, right: 20, top: 20 },
  xAxis: { type: 'value', max: 100, min: 0 },
  yAxis: { type: 'value', max: 100, min: 0 },
  series: [{
    type: 'scatter',
    large: true,
    largeThreshold: 100,
    symbolSize: 5,
    itemStyle: { color: '#5470c6', opacity: 0.6 },
    data: data
  }]
};
