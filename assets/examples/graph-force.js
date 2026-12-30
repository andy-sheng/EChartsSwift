option = {
  series: [
    {
      type: 'graph',
      bottom: '10%',
      force: { edgeLength: 60, gravity: 0.1, repulsion: 120 },
      layout: 'force',
      left: '10%',
      right: '10%',
      roam: false,
      symbolSize: 14,
      top: '10%',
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
      edges: [
        { source: 'n0', target: 'n1' },
        { source: 'n0', target: 'n2' },
        { source: 'n0', target: 'n3' },
        { source: 'n1', target: 'n4' },
        { source: 'n2', target: 'n5' },
        { source: 'n3', target: 'n6' },
        { source: 'n4', target: 'n7' },
        { source: 'n5', target: 'n7' },
        { source: 'n6', target: 'n7' }
      ]
    }
  ]
};
