echarts.registerMap('toy', { features: [{ geometry: { coordinates: [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]], type: "Polygon" }, properties: { name: "West" }, type: "Feature" }, { geometry: { coordinates: [[[10, 0], [20, 0], [20, 10], [10, 10], [10, 0]]], type: "Polygon" }, properties: { name: "Central" }, type: "Feature" }, { geometry: { coordinates: [[[20, 0], [30, 0], [30, 10], [20, 10], [20, 0]]], type: "Polygon" }, properties: { name: "East" }, type: "Feature" }], type: "FeatureCollection" });

option = {
  geo: {
    bottom: 40,
    itemStyle: { areaColor: '#e0e6ef', borderColor: '#333', borderWidth: 1 },
    label: { show: true },
    left: 40,
    map: 'toy',
    right: 40,
    top: 40
  }
};
