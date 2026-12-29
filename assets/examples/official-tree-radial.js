myChart.showLoading();

// The flare.json fetch, inlined (the asset's own bytes), bound to the same `data` the upstream
// callback receives. Everything below is that callback's body, verbatim.
var data = {{data/flare.json}}
;

myChart.hideLoading();

myChart.setOption(
  (option = {
    tooltip: {
      trigger: 'item',
      triggerOn: 'mousemove'
    },
    series: [
      {
        type: 'tree',

        data: [data],

        top: '18%',
        bottom: '14%',

        layout: 'radial',

        symbol: 'emptyCircle',

        symbolSize: 7,

        initialTreeDepth: 3,

        animationDurationUpdate: 750,

        emphasis: {
          focus: 'descendant'
        }
      }
    ]
  })
);
