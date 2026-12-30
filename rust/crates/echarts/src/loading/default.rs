// Ported from echarts/src/loading/default.ts — keep in sync with upstream

use std::f64::consts::PI;
use std::rc::Rc;

use jsvalue::{obj, Object, Value};
use zrender::animation::AnimationEasing;
use zrender::graphic::shape::{ArcShape, RectShape};
use zrender::graphic::{Group, Path, ZRText};
use zrender::El;

use crate::core::Api;
use crate::visual::tokens;

/// upstream: a group with the additional method `resize`
#[derive(Clone)]
pub struct LoadingEffect {
    pub group: El,
    pub resize: Rc<dyn Fn()>,
}

/// It gets the second argument of `showLoading`.
pub type LoadingEffectCreator = fn(api: &Api, cfg: &Value) -> LoadingEffect;

/// `opts`: `{text, color, textColor, maskColor, zlevel, showSpinner, spinnerRadius, lineWidth, fontSize, fontWeight,
/// fontStyle, fontFamily}`
pub fn defaultLoading(api: &Api, opts: &Value) -> LoadingEffect {
    let mut opts = opts.as_object().cloned().unwrap_or_default();
    opts.defaults(&obj! {
        text: "loading",
        textColor: tokens::color::primary,
        fontSize: 12,
        fontWeight: "normal",
        fontStyle: "normal",
        fontFamily: "sans-serif",
        maskColor: "rgba(255,255,255,0.8)",
        showSpinner: true,
        color: tokens::color::theme[0],
        spinnerRadius: 10,
        lineWidth: 5,
        zlevel: 0,
    });
    let zlevel = opts.at("zlevel").to_number();
    let create = |el: El, style: Object, z: f64| {
        el.setStyle(&style);
        el.zlevel.set(zlevel);
        el.z.set(z);
        el
    };

    let group = Group::new();
    let mask = create(Path::new(RectShape::default()), obj! { fill: opts.at("maskColor").clone() }, 10000.0);
    group.add(&mask);

    let textStyle = obj! {
        text: opts.at("text").clone(),
        fill: opts.at("textColor").clone(),
        fontSize: opts.at("fontSize").clone(),
        fontWeight: opts.at("fontWeight").clone(),
        fontStyle: opts.at("fontStyle").clone(),
        fontFamily: opts.at("fontFamily").clone(),
    };
    let textContent = create(ZRText::new(Object::new()), textStyle, 10001.0);

    let labelRect = create(Path::new(RectShape::default()), obj! { fill: "none" }, 10001.0);
    labelRect.setTextContent(&textContent);
    labelRect.setTextConfig(&obj! { position: "right", distance: 10 });
    group.add(&labelRect);

    let showSpinner = opts.at("showSpinner").truthy();
    let spinnerRadius = opts.at("spinnerRadius").to_number();
    let arc = showSpinner.then(|| {
        let shape = ArcShape { startAngle: -PI / 2.0, endAngle: -PI / 2.0 + 0.1, r: spinnerRadius, ..Default::default() };
        let style = obj! { stroke: opts.at("color").clone(), lineCap: "round", lineWidth: opts.at("lineWidth").clone() };
        let arc = create(Path::new(shape), style, 10001.0);
        let easing = AnimationEasing::from("circularInOut");
        arc.animate("shape", true, false).when(1000.0, &obj! { endAngle: PI * 3.0 / 2.0 }, None).start(Some(&easing));
        arc.animate("shape", true, false)
            .when(1000.0, &obj! { startAngle: PI * 3.0 / 2.0 }, None)
            .delay(300.0)
            .start(Some(&easing));

        group.add(&arc);
        arc
    });

    // Inject resize
    let api = api.clone();
    let resize = Rc::new(move || {
        let textWidth = textContent.getBoundingRect().width;
        let r = if showSpinner { spinnerRadius } else { 0.0 };
        // cx = (containerWidth - arcDiameter - textDistance - textWidth) / 2
        // textDistance needs to be calculated when both animation and text exist
        let both = showSpinner && textWidth != 0.0;
        let cx = (api.getWidth() - r * 2.0 - if both { 10.0 } else { 0.0 } - textWidth) / 2.0
            - if both { 0.0 } else { 5.0 + textWidth / 2.0 }
            // only show the text
            + if showSpinner { 0.0 } else { textWidth / 2.0 }
            // only show the spinner
            + if textWidth != 0.0 { 0.0 } else { r };
        let cy = api.getHeight() / 2.0;
        if let Some(arc) = &arc {
            arc.setShape(&obj! { cx: cx, cy: cy });
        }
        labelRect.setShape(&obj! { x: cx - r, y: cy - r, width: r * 2.0, height: r * 2.0 });

        mask.setShape(&obj! { x: 0, y: 0, width: api.getWidth(), height: api.getHeight() });
    });
    resize();
    LoadingEffect { group, resize }
}
