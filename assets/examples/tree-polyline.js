option = {
  series: [
    {
      type: 'tree',
      bottom: 20,
      edgeShape: 'polyline',
      layout: 'orthogonal',
      left: 20,
      orient: 'LR',
      right: 100,
      top: 20,
      data: [
        {
          name: 'root',
          children: [
            { name: 'A', children: [{ name: 'A1' }, { name: 'A2' }] },
            { name: 'B', children: [{ name: 'B1' }] }
          ]
        }
      ]
    }
  ]
};
