option = {
  series: [
    {
      type: 'pie',
      label: { position: 'inner' },
      radius: [0, '30%'],
      data: [{ name: 'A', value: 40 }, { name: 'B', value: 60 }]
    },
    {
      type: 'pie',
      radius: ['45%', '70%'],
      data: [
        { name: 'A1', value: 20 },
        { name: 'A2', value: 20 },
        { name: 'B1', value: 30 },
        { name: 'B2', value: 30 }
      ]
    }
  ]
};
