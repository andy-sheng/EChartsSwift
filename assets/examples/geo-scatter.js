echarts.registerMap('toy', { features: [{ geometry: { coordinates: [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]], type: "Polygon" }, properties: { name: "West" }, type: "Feature" }, { geometry: { coordinates: [[[10, 0], [20, 0], [20, 10], [10, 10], [10, 0]]], type: "Polygon" }, properties: { name: "Central" }, type: "Feature" }, { geometry: { coordinates: [[[20, 0], [30, 0], [30, 10], [20, 10], [20, 0]]], type: "Polygon" }, properties: { name: "East" }, type: "Feature" }], type: "FeatureCollection" });

option = {
  geo: { map: 'toy', roam: false },
  series: [
    {
      type: 'scatter',
      coordinateSystem: 'geo',
      symbolSize: 12,
      data: [[10, 20], [30, 15], [20, 35]]
    }
  ]
};
