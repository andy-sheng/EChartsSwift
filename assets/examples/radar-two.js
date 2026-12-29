option = {
  legend: { top: 4 },
  radar: {
    indicator: [
      { name: 'A', max: 100 },
      { name: 'B', max: 100 },
      { name: 'C', max: 100 },
      { name: 'D', max: 100 },
      { name: 'E', max: 100 },
      { name: 'F', max: 100 }
    ]
  },
  series: [
    {
      type: 'radar',
      data: [
        { name: 'budget', value: [72, 58, 80, 63, 90, 55] },
        { name: 'actual', value: [50, 74, 60, 82, 45, 70] }
      ]
    }
  ]
};
