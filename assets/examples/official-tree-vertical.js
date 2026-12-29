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

        left: '2%',
        right: '2%',
        top: '8%',
        bottom: '20%',

        symbol: 'emptyCircle',

        orient: 'vertical',

        expandAndCollapse: true,

        label: {
          position: 'top',
          rotate: -90,
          verticalAlign: 'middle',
          align: 'right',
          fontSize: 9
        },

        leaves: {
          label: {
            position: 'bottom',
            rotate: -90,
            verticalAlign: 'middle',
            align: 'left'
          }
        },

        animationDurationUpdate: 750
      }
    ]
  })
);
