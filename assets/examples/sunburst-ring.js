option = {
  series: [
    {
      type: 'sunburst',
      radius: ['20%', '95%'],
      data: [
        { name: 'G1', value: 12, children: [{ name: 'g1a', value: 5 }, { name: 'g1b', value: 7 }] },
        { name: 'G2', value: 10, children: [{ name: 'g2a', value: 6 }, { name: 'g2b', value: 4 }] },
        { name: 'G3', value: 6 }
      ]
    }
  ]
};
