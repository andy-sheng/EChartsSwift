option = {
  series: [
    {
      type: 'tree',
      bottom: 20,
      layout: 'orthogonal',
      left: 20,
      orient: 'LR',
      right: 100,
      top: 20,
      data: [
        {
          name: 'r',
          children: [
            { name: 'a', children: [{ name: 'a1', children: [{ name: 'a1x' }] }, { name: 'a2' }] },
            { name: 'b', children: [{ name: 'b1' }] }
          ]
        }
      ]
    }
  ]
};
