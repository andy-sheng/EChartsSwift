option = {
  series: [
    {
      type: 'graph',
      bottom: '10%',
      layout: 'circular',
      left: '10%',
      right: '10%',
      roam: false,
      symbolSize: 12,
      top: '10%',
      data: [{ name: 'n0' }, { name: 'n1' }, { name: 'n2' }, { name: 'n3' }, { name: 'n4' }],
      edges: [
        { source: 'n0', target: 'n1' },
        { source: 'n1', target: 'n2' },
        { source: 'n2', target: 'n3' },
        { source: 'n3', target: 'n4' },
        { source: 'n4', target: 'n0' }
      ]
    }
  ]
};
