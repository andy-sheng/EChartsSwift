option = {
  series: [
    {
      type: 'chord',
      center: ['50%', '50%'],
      padAngle: 3,
      radius: ['60%', '70%'],
      data: [{ name: 'a' }, { name: 'b' }, { name: 'c' }, { name: 'd' }],
      links: [
        { value: 5, source: 'a', target: 'b' },
        { value: 3, source: 'a', target: 'c' },
        { value: 4, source: 'b', target: 'c' },
        { value: 2, source: 'b', target: 'd' },
        { value: 6, source: 'c', target: 'd' }
      ]
    }
  ]
};
