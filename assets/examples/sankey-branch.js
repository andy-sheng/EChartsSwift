option = {
  series: [
    {
      type: 'sankey',
      bottom: 20,
      left: 20,
      right: 40,
      top: 20,
      data: [{ name: 'root' }, { name: 't1' }, { name: 't2' }, { name: 't3' }],
      links: [
        { value: 4, source: 'root', target: 't1' },
        { value: 6, source: 'root', target: 't2' },
        { value: 3, source: 'root', target: 't3' }
      ]
    }
  ]
};
