option = {
  series: [
    {
      type: 'sankey',
      bottom: 20,
      label: { show: true },
      left: 20,
      right: 60,
      top: 20,
      data: [{ name: 'src' }, { name: 'mid' }, { name: 'end' }],
      links: [{ value: 8, source: 'src', target: 'mid' }, { value: 5, source: 'mid', target: 'end' }]
    }
  ]
};
