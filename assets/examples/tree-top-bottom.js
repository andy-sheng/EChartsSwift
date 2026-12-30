option = {
  series: [
    {
      type: 'tree',
      bottom: 40,
      layout: 'orthogonal',
      left: 20,
      orient: 'TB',
      right: 20,
      top: 20,
      data: [
        {
          name: 'root',
          children: [
            { name: 'A', children: [{ name: 'A1' }] },
            { name: 'B', children: [{ name: 'B1' }, { name: 'B2' }] }
          ]
        }
      ]
    }
  ]
};
