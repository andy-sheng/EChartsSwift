option = {
  series: [
    {
      type: 'treemap',
      height: 320,
      left: '5%',
      top: 20,
      width: '90%',
      data: [
        {
          name: 'nodeA',
          value: 10,
          children: [{ name: 'nodeA1', value: 4 }, { name: 'nodeA2', value: 6 }]
        },
        {
          name: 'nodeB',
          value: 20,
          children: [{ name: 'nodeB1', value: 5 }, { name: 'nodeB2', value: 8 }, { name: 'nodeB3', value: 7 }]
        },
        { name: 'nodeC', value: 12, children: [{ name: 'nodeC1', value: 12 }] }
      ]
    }
  ]
};
