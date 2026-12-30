echarts.registerMap('flight-seats', { svg: {{string:geo/flight-seats.svg}} });

const takenSeatNames = ['26E', '26D', '26C', '25D', '23C', '21A', '20F'];

option = {
  tooltip: {},
  geo: {
    map: 'flight-seats',
    roam: true,
    selectedMode: 'multiple',
    layoutCenter: ['50%', '50%'],
    layoutSize: '95%',
    tooltip: {
      show: true
    },
    itemStyle: {
      color: '#fff'
    },
    emphasis: {
      itemStyle: {
        color: undefined,
        borderColor: 'green',
        borderWidth: 2
      },
      label: {
        show: false
      }
    },
    select: {
      itemStyle: {
        color: 'green'
      },
      label: {
        show: false,
        textBorderColor: '#fff',
        textBorderWidth: 2
      }
    },
    regions: makeTakenRegions(takenSeatNames)
  }
};

function makeTakenRegions(takenSeatNames) {
  var regions = [];
  for (var i = 0; i < takenSeatNames.length; i++) {
    regions.push({
      name: takenSeatNames[i],
      silent: true,
      itemStyle: {
        color: '#bf0e08'
      },
      emphasis: {
        itemStyle: {
          borderColor: '#aaa',
          borderWidth: 1
        }
      },
      select: {
        itemStyle: {
          color: '#bf0e08'
        }
      }
    });
  }
  return regions;
}
