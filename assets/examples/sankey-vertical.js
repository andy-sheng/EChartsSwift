option = {
  series: [
    {
      type: 'sankey',
      bottom: 20,
      left: 20,
      orient: 'vertical',
      right: 20,
      top: 20,
      data: [{ name: 'a' }, { name: 'b' }, { name: 'c' }, { name: 'd' }],
      links: [
        { value: 6, source: 'a', target: 'b' },
        { value: 4, source: 'a', target: 'c' },
        { value: 3, source: 'b', target: 'd' },
        { value: 5, source: 'c', target: 'd' }
      ]
    }
  ]
};
