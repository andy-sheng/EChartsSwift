option = {
  series: [
    {
      type: 'sunburst',
      label: { show: true },
      radius: ['15%', '90%'],
      data: [
        { name: 'X', value: 10, children: [{ name: 'x1', value: 6 }, { name: 'x2', value: 4 }] },
        { name: 'Y', value: 8 }
      ]
    }
  ]
};
