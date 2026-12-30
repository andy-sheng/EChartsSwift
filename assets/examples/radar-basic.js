option = {
  radar: {
    center: ['50%', '55%'],
    indicator: [
      { name: 'Sales', max: 6500 },
      { name: 'Administration', max: 16000 },
      { name: 'Information Technology', max: 30000 },
      { name: 'Customer Support', max: 38000 },
      { name: 'Development', max: 52000 }
    ],
    radius: '65%'
  },
  series: [
    {
      type: 'radar',
      data: [
        {
          name: 'Allocated Budget',
          value: [4200, 3000, 20000, 35000, 50000],
          areaStyle: { opacity: 0.3 }
        },
        {
          name: 'Actual Spending',
          value: [5000, 14000, 28000, 26000, 42000],
          areaStyle: { opacity: 0.3 }
        }
      ]
    }
  ]
};
