option = {
  series: [
    {
      type: 'graph',
      circular: { rotateLabel: true },
      layout: 'circular',
      symbolSize: 22,
      data: [
        { name: 'n0' },
        { name: 'n1' },
        { name: 'n2' },
        { name: 'n3' },
        { name: 'n4' },
        { name: 'n5' },
        { name: 'n6' },
        { name: 'n7' }
      ],
      links: [
        { source: 'n0', target: 'n1' },
        { source: 'n1', target: 'n2' },
        { source: 'n2', target: 'n3' },
        { source: 'n3', target: 'n4' },
        { source: 'n4', target: 'n5' },
        { source: 'n5', target: 'n6' },
        { source: 'n6', target: 'n7' },
        { source: 'n7', target: 'n0' }
      ]
    }
  ]
};
