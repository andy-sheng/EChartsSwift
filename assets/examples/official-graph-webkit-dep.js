var webkitDep = {{data/webkit-dep.json}};

myChart.showLoading();

myChart.showLoading();
myChart.hideLoading();

option = {
  legend: {
    data: ['HTMLElement', 'WebGL', 'SVG', 'CSS', 'Other']
  },
  series: [
    {
      type: 'graph',
      layout: 'force',
      animation: false,
      roam: true,
      roamTrigger: 'global',
      scaleLimit: {
        max: 8,
        min: 0.5
      },
      label: {
        position: 'right',
        formatter: '{b}'
      },
      draggable: true,
      data: webkitDep.nodes.map(function (node, idx) {
        node.id = idx;
        node.fixed = true;
        return node;
      }),
      categories: webkitDep.categories,
      force: {
        initLayout: 'circular',
        edgeLength: 5,
        repulsion: 20,
        gravity: 0.2
      },
      edges: webkitDep.links
    }
  ],
};

myChart.setOption(option);
