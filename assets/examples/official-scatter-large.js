function genData(len, offset, seed) {
  const mask64 = (1n << 64n) - 1n;
  let state = seed;
  function random() {
    state = (state * 6364136223846793005n + 1442695040888963407n) & mask64;
    return Number(state >> 11n) / 9007199254740992;
  }
  let arr = [];

  for (let i = 0; i < len; i++) {
    let x = random() * 10;
    let y =
      +Math.sin(x) -
      x * (len % 2 ? 0.1 : -0.1) * random() +
      (offset || 0) / 10;
    arr.push([x, y]);
  }
  return arr;
}

const data1 = genData(2e4, 0, 0x9E3779B97F4A7C15n);
const data2 = genData(2e4, 10, 0xD1B54A32D192ED03n);

option = {
  title: {
    text:
      echarts.format.addCommas(data1.length + data2.length) + ' Points'
  },
  tooltip: {},
  toolbox: {
    left: 'center',
    feature: {
      dataZoom: {}
    }
  },
  legend: {
    orient: 'vertical',
    right: 10
  },
  xAxis: [{}],
  yAxis: [{}],
  dataZoom: [
    {
      type: 'inside'
    },
    {
      type: 'slider'
    }
  ],
  animation: false,
  series: [
    {
      name: 'A',
      type: 'scatter',
      data: data1,
      dimensions: ['x', 'y'],
      symbolSize: 3,
      itemStyle: {
        opacity: 0.4
      },
      progressive: 0,
      large: true
    },
    {
      name: 'B',
      type: 'scatter',
      data: data2,
      dimensions: ['x', 'y'],
      symbolSize: 3,
      itemStyle: {
        opacity: 0.4
      },
      progressive: 0,
      large: true
    }
  ]
};
