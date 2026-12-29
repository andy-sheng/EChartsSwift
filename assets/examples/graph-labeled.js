option = {
  series: [
    {
      type: 'graph',
      label: { show: true },
      layout: 'none',
      symbolSize: 26,
      data: [
        { name: 'alpha', x: 120, y: 120 },
        { name: 'beta', x: 260, y: 110 },
        { name: 'gamma', x: 190, y: 240 }
      ],
      links: [{ source: 'alpha', target: 'beta' }, { source: 'beta', target: 'gamma' }]
    }
  ]
};
