//! The heat map of a geo is an image with computed pixels.
#![allow(non_snake_case)]

use echarts::chart::heatmap::{ColorFuncs, HeatmapLayer};
use echarts::visual::VisualMapping::{ColorMapper, VisualMapping, VisualMappingOption};
use jsvalue::Value;

fn colors(from: &'static str, to: &'static str) -> ColorMapper {
    let visual: Vec<Value> = vec![from.into(), to.into()];
    VisualMapping::new(VisualMappingOption {
        type_: "color".into(),
        mappingMethod: "linear".into(),
        dataExtent: [0.0, 10.0],
        visual: visual.into(),
        ..VisualMappingOption::default()
    })
    .getColorMapper()
}

/// The pixels of points with a value from 0 to 10
fn update(layer: &HeatmapLayer, data: &[[f64; 3]], inRange: [f64; 2]) -> impl Fn(usize, usize) -> [u8; 4] {
    let colorFuncs = ColorFuncs { inRange: colors("#0000ff", "#ff0000"), outOfRange: colors("#00ff00", "#00ff00") };
    let isInRange = |value: f64| inRange[0] <= value && value <= inRange[1];
    let image = layer.update(data, 200.7, 100.2, |value| value / 10.0, &colorFuncs, isInRange);
    assert_eq!((image.width, image.height, image.pixels.len()), (200, 100, 200 * 100));
    move |x, y| image.pixels[y * 200 + x].to_be_bytes()
}

#[test]
fn a_point_fades_from_its_center() {
    let layer = HeatmapLayer { pointSize: 10.0, blurSize: 15.0, ..HeatmapLayer::default() };
    let at = update(&layer, &[[60.0, 50.0, 10.0]], [0.0, 1.0]);
    let row: Vec<u8> = (60..=85).map(|x| at(x, 50)[0]).collect();
    assert!(row.windows(2).all(|pair| pair[0] >= pair[1]), "{row:?}");
    assert!(row[0] > 120, "{row:?}");
    // Nothing outside of the brush, whose size is `pointSize + blurSize`
    assert_eq!((at(85, 50), at(150, 20)), ([0; 4], [0; 4]));
    // The same in all directions
    assert_eq!([at(40, 50), at(79, 50), at(59, 30), at(59, 69)], [at(40, 50); 4]);
    // The color follows the opacity.
    let [_, red, _, blue] = at(60, 50);
    assert!(red > 120 && blue < 135 && at(75, 50)[3] > blue);
}

#[test]
fn points_add_up_and_have_the_opacities_of_the_series() {
    let layer = HeatmapLayer { pointSize: 10.0, blurSize: 0.0, minOpacity: 0.25, maxOpacity: 0.75 };
    let at = update(&layer, &[[60.0, 50.0, 2.0], [70.0, 50.0, 2.0], [150.0, 50.0, 10.0]], [0.0, 0.3]);
    // 0.2, and 0.2 over 0.2 = 0.36, which is out of range
    let opacity = |alpha: f64| ((alpha * 255.0_f64).round() / 256.0 * 0.5 + 0.25) * 256.0;
    assert_eq!(at(55, 50)[0], opacity(0.2).round() as u8);
    assert_eq!(at(65, 50)[..], [opacity(0.36).round() as u8, 0, 255, 0]);
    assert_eq!(at(150, 50)[..], [opacity(1.0).round() as u8, 0, 255, 0]);
    assert_eq!(at(0, 0), [0; 4]);
}

#[test]
fn a_wrong_opacity_is_the_one_before() {
    let layer = HeatmapLayer { pointSize: 10.0, blurSize: 0.0, ..HeatmapLayer::default() };
    let data = [[20.0, 50.0, 5.0], [60.0, 50.0, f64::NAN], [100.0, 50.0, 11.0], [f64::NAN, 50.0, 1.0]];
    let at = update(&layer, &data, [0.0, 1.0]);
    assert!(at(20, 50)[0] > 100);
    assert_eq!((at(60, 50), at(100, 50)), (at(20, 50), at(20, 50)));
}
