option = {
  series: [
    {
      type: 'sankey',
      bottom: 20,
      left: 20,
      right: 40,
      top: 20,
      data: [{ name: 'a' }, { name: 'b' }, { name: 'c' }, { name: 'd' }, { name: 'e' }],
      links: [
        { value: 5, source: 'a', target: 'c' },
        { value: 3, source: 'b', target: 'c' },
        { value: 6, source: 'c', target: 'd' },
        { value: 2, source: 'c', target: 'e' }
      ]
    }
  ]
};
