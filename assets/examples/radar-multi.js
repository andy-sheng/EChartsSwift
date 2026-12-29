option = {
  legend: { top: 4 },
  radar: {
    indicator: [
      { name: 'Sales', max: 100 },
      { name: 'Admin', max: 100 },
      { name: 'Tech', max: 100 },
      { name: 'Support', max: 100 },
      { name: 'Dev', max: 100 },
      { name: 'Market', max: 100 }
    ]
  },
  series: [
    {
      type: 'radar',
      data: [
        { name: 'A', value: [80, 70, 60, 85, 90, 72] },
        { name: 'B', value: [60, 82, 74, 63, 55, 88] },
        { name: 'C', value: [45, 50, 92, 70, 66, 58] }
      ]
    }
  ]
};
