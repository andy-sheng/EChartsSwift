option = {
  series: [
    {
      type: 'sankey',
      bottom: '5%',
      left: '5%',
      nodeGap: 8,
      nodeWidth: 20,
      right: '20%',
      top: '5%',
      data: [{ name: 'a' }, { name: 'b' }, { name: 'c' }, { name: 'd' }],
      links: [
        { value: 5, source: 'a', target: 'b' },
        { value: 3, source: 'a', target: 'c' },
        { value: 4, source: 'b', target: 'd' },
        { value: 2, source: 'c', target: 'd' }
      ]
    }
  ]
};
