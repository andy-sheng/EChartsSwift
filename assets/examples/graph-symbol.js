option = {
  series: [
    {
      type: 'graph',
      layout: 'none',
      data: [
        { name: 'n0', x: 120, y: 120, symbolSize: 30 },
        { name: 'n1', x: 260, y: 110, symbolSize: 18 },
        { name: 'n2', x: 190, y: 240, symbolSize: 24 }
      ],
      links: [
        { source: 'n0', target: 'n1' },
        { source: 'n1', target: 'n2' },
        { source: 'n2', target: 'n0' }
      ]
    }
  ]
};
