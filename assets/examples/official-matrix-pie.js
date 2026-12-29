const xCnt = 9;
const yCnt = 6;
// Upstream fills each slice with Math.round(Math.random() * 10) + 10; the identical deterministic
// 54x2 array the native pane uses is inlined here instead, so the two panes are diffable.
const pieValues = [[13,18],[11,16],[14,16],[14,17],[13,12],[17,19],[18,20],[13,18],[11,11],[15,19],[14,11],[15,19],[16,11],[15,10],[17,18],[15,16],[16,15],[14,18],[18,15],[15,15],[13,11],[19,16],[19,18],[16,11],[15,19],[14,11],[19,19],[12,14],[12,11],[17,13],[10,10],[15,15],[12,17],[12,19],[19,16],[10,19],[12,20],[15,10],[17,19],[17,16],[15,19],[15,12],[18,13],[13,12],[11,19],[19,16],[14,12],[11,11],[14,17],[20,13],[11,13],[20,10],[17,17],[14,15]];
const series = [];
for (let i = 0; i < xCnt; ++i) {
  for (let j = 0; j < yCnt; ++j) {
    series.push({
      type: 'pie',
      coordinateSystem: 'matrix',
      center: [`Grade ${i + 1}`, `Class ${j + 1}`],
      radius: 18,
      data: [
        {
          value: pieValues[i * yCnt + j][0],
          name: 'Male'
        },
        {
          value: pieValues[i * yCnt + j][1],
          name: 'Female'
        }
      ],
      label: {
        show: false
      },
      emphasis: {
        label: {
          show: false
        }
      }
    });
  }
}

option = {
  legend: {
    show: true,
    bottom: 40
  },
  matrix: {
    x: {
      data: [
        {
          value: 'Primary School',
          children: Array.from({ length: 5 }, (_, i) => {
            return `Grade ${i + 1}`;
          })
        },
        {
          value: 'High School',
          children: Array.from({ length: 4 }, (_, i) => {
            return `Grade ${i + 6}`;
          })
        }
      ]
    },
    y: {
      data: Array.from({ length: 6 }, (_, i) => {
        return `Class ${i + 1}`;
      })
    },
    top: 80,
    bottom: 80
  },
  series,
  tooltip: {
    show: true
  }
};
