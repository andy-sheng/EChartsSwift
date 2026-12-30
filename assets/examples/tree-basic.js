option = {
  series: [
    {
      type: 'tree',
      bottom: '10%',
      left: '10%',
      orient: 'LR',
      right: '10%',
      symbolSize: 8,
      top: '10%',
      data: [
        {
          name: 'root',
          children: [
            { name: 'A', children: [{ name: 'A1' }, { name: 'A2' }] },
            { name: 'B', children: [{ name: 'B1' }, { name: 'B2' }, { name: 'B3' }] }
          ]
        }
      ]
    }
  ]
};
