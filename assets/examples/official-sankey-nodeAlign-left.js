var data = {{data/energy.json}}
;

myChart.showLoading();
myChart.hideLoading();

myChart.setOption(
  (option = {
    title: {
      text: 'Node Align Left'
    },
    tooltip: {
      trigger: 'item',
      triggerOn: 'mousemove'
    },
    series: [
      {
        type: 'sankey',
        emphasis: {
          focus: 'adjacency'
        },
        nodeAlign: 'left',
        data: data.nodes,
        links: data.links,
        lineStyle: {
          color: 'source',
          curveness: 0.5
        }
      }
    ]
  })
);
