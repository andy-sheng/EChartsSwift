option = {
  series: [
    {
      type: 'graph',
      layout: 'none',
      symbolSize: 18,
      data: [
        { name: 'n00', x: 80, y: 60 },
        { name: 'n01', x: 200, y: 60 },
        { name: 'n02', x: 320, y: 60 },
        { name: 'n10', x: 80, y: 180 },
        { name: 'n11', x: 200, y: 180 },
        { name: 'n12', x: 320, y: 180 },
        { name: 'n20', x: 80, y: 300 },
        { name: 'n21', x: 200, y: 300 },
        { name: 'n22', x: 320, y: 300 }
      ],
      links: [
        { source: 'n00', target: 'n01' },
        { source: 'n00', target: 'n10' },
        { source: 'n01', target: 'n02' },
        { source: 'n01', target: 'n11' },
        { source: 'n02', target: 'n12' },
        { source: 'n10', target: 'n11' },
        { source: 'n10', target: 'n20' },
        { source: 'n11', target: 'n12' },
        { source: 'n11', target: 'n21' },
        { source: 'n12', target: 'n22' },
        { source: 'n20', target: 'n21' },
        { source: 'n21', target: 'n22' }
      ]
    }
  ]
};
