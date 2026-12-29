echarts.registerMap('toy', { features: [{ geometry: { coordinates: [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]], type: "Polygon" }, properties: { name: "West" }, type: "Feature" }, { geometry: { coordinates: [[[10, 0], [20, 0], [20, 10], [10, 10], [10, 0]]], type: "Polygon" }, properties: { name: "Central" }, type: "Feature" }, { geometry: { coordinates: [[[20, 0], [30, 0], [30, 10], [20, 10], [20, 0]]], type: "Polygon" }, properties: { name: "East" }, type: "Feature" }], type: "FeatureCollection" });

option = {
  visualMap: {
    type: 'continuous',
    calculable: true,
    inRange: { color: ['#e0f3f8', '#91bfdb', '#d94e5d'] },
    max: 100,
    min: 0
  },
  series: [
    {
      type: 'map',
      bottom: 40,
      label: { show: true },
      left: 40,
      map: 'toy',
      right: 40,
      top: 40,
      data: [{ name: 'West', value: 20 }, { name: 'Central', value: 60 }, { name: 'East', value: 95 }]
    }
  ]
};
