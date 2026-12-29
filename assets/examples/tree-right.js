option = {
  series: [
    {
      type: 'tree',
      bottom: 20,
      layout: 'orthogonal',
      left: 20,
      orient: 'LR',
      right: 80,
      top: 20,
      data: [
        {
          name: 'root',
          children: [
            { name: 'X', children: [{ name: 'X1' }, { name: 'X2' }] },
            { name: 'Y', children: [{ name: 'Y1' }] }
          ]
        }
      ]
    }
  ]
};
