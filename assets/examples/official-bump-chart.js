const names = [
  'Orange',
  'Tomato',
  'Apple',
  'Sakana',
  'Banana',
  'Iwashi',
  'Snappy Fish',
  'Lemon',
  'Pasta'
];

const years = ['2001', '2002', '2003', '2004', '2005', '2006'];

// DEVIATION: the official example shuffles `[1..names.length]` with Math.random() once per year.
// Frozen to one fixed draw (each year is still a permutation of 1..9) so both panes render the
// same chart and stay diffable.
const rankings = {
  Orange: [3, 1, 2, 5, 4, 6],
  Tomato: [1, 4, 3, 2, 6, 5],
  Apple: [5, 2, 6, 4, 1, 3],
  Sakana: [9, 8, 7, 6, 5, 4],
  Banana: [2, 5, 1, 3, 7, 8],
  Iwashi: [7, 6, 9, 8, 3, 2],
  'Snappy Fish': [4, 3, 5, 1, 2, 7],
  Lemon: [8, 9, 4, 7, 9, 1],
  Pasta: [6, 7, 8, 9, 8, 9]
};

const generateRankingData = () => {
  const map = new Map();
  for (const name of names) {
    map.set(name, rankings[name]);
  }
  return map;
};

const generateSeriesList = () => {
  const seriesList = [];
  const rankingMap = generateRankingData();

  rankingMap.forEach((data, name) => {
    const series = {
      name,
      symbolSize: 20,
      type: 'line',
      smooth: true,
      emphasis: {
        focus: 'series'
      },
      endLabel: {
        show: true,
        formatter: '{a}',
        distance: 20
      },
      lineStyle: {
        width: 4
      },
      data
    };
    seriesList.push(series);
  });
  return seriesList;
};

option = {
  title: {
    text: 'Bump Chart (Ranking)'
  },
  tooltip: {
    trigger: 'item'
  },
  grid: {
    left: 30,
    right: 110,
    bottom: 30,
    containLabel: true
  },
  toolbox: {
    feature: {
      saveAsImage: {}
    }
  },
  xAxis: {
    type: 'category',
    splitLine: {
      show: true
    },
    axisLabel: {
      margin: 30,
      fontSize: 16
    },
    boundaryGap: false,
    data: years
  },
  yAxis: {
    type: 'value',
    axisLabel: {
      margin: 30,
      fontSize: 16,
      formatter: '#{value}'
    },
    inverse: true,
    interval: 1,
    min: 1,
    max: names.length
  },
  series: generateSeriesList()
};
