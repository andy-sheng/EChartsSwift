option = {
  parallel: { bottom: '12%', left: '8%', right: '12%', top: '12%' },
  parallelAxis: [
    { name: 'Price', dim: 0 },
    { name: 'Amount', dim: 1 },
    { name: 'Volume', dim: 2 },
    { name: 'Score', dim: 3 }
  ],
  series: [
    {
      type: 'parallel',
      lineStyle: { width: 2 },
      data: [[12, 230, 8, 90], [24, 140, 15, 60], [6, 320, 3, 75]]
    }
  ]
};
