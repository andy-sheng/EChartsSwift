// Ported from echarts/src/coord/geo/GeoSVGResource.ts — keep in sync with upstream

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use jsvalue::Str;
use zrender::core::{platform, BoundingRect};
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Group, Path};
use zrender::tool::parse_svg::{
    makeViewBoxTransform, parseSVG, SVGParserOption, SVGParserResult, SVGParserResultNamedItem,
};
use zrender::El;

use super::geoTypes::{GeoSVGGraphicRoot, GeoSource};
use super::Region;

pub struct GeoSVGGraphicRecord {
    pub root: El,
    pub boundingRect: BoundingRect,
    pub named: Vec<Rc<SVGParserResultNamedItem>>,
}

/// "region available" means that: enable users to set attribute `name="xxx"` on those tags
/// to make it be a region.
/// 1. region styles and its label styles can be defined in echarts opton:
/// ```js
/// geo: {
///     regions: [{
///         name: 'xxx',
///         itemStyle: { ... },
///         label: { ... }
///     }, {
///         ...
///     },
///     ...]
/// };
/// ```
/// 2. name can be duplicated in different SVG tag. All of the tags with the same name share
///    a region option. For exampel if there are two <path> representing two lung lobes. They have
///    no common parents but both of them need to display label "lung" inside.
const REGION_AVAILABLE_SVG_TAG_MAP: [&str; 10] = [
    "rect", "circle", "line", "ellipse", "polygon", "polyline", "path",
    // <text> <tspan> are also enabled because some SVG might paint text itself,
    // but still need to trigger events or tooltip.
    "text", "tspan",
    // <g> is also enabled because this case: if multiple tags share one name
    // and need label displayed, every tags will display the name, which is not
    // expected. So we can put them into a <g name="xxx">. Thereby only one label
    // displayed and located based on the bounding rect of the <g>.
    "g",
];

pub struct GeoSVGResource {
    /// (Upstream keeps the parsed XML, which is only the smaller part of the work.)
    _svg: Str,

    _loaded: OnceCell<GeoSource>,
    _boundingRect: Cell<Option<BoundingRect>>,

    /// All used graphics. key: hostKey, value: root
    _usedGraphicMap: RefCell<HashMap<Str, Rc<GeoSVGGraphicRecord>>>,
    /// All unused graphics.
    _freedGraphics: RefCell<Vec<Rc<GeoSVGGraphicRecord>>>,
}

impl GeoSVGResource {
    pub fn new(_mapName: Str, svg: Str) -> GeoSVGResource {
        // Although convert XML to zrender element is also time consiming,
        // if we do it here, the clone of zrender elements has to be
        // required. So we do it once for each geo instance, util real
        // performance issues call for optimizing it.
        GeoSVGResource {
            _svg: svg,
            _loaded: OnceCell::new(),
            _boundingRect: Cell::new(None),
            _usedGraphicMap: RefCell::default(),
            _freedGraphics: RefCell::default(),
        }
    }

    pub fn load(&self /* , nameMap: NameMap */) -> GeoSource {
        // In the "load" stage, graphic need to be built to
        // get boundingRect for geo coordinate system.

        // Create the return data structure only when first graphic created.
        // Because they will be used in geo coordinate system update stage,
        // and `regions` will be mounted at `geo` coordinate system,
        // in which there is no "view" info, so that it should better not to
        // make references to graphic elements.
        let load = || {
            let firstGraphic = Rc::new(self._buildGraphic());

            self._freedGraphics.borrow_mut().push(firstGraphic.clone());

            // PENDING: `nameMap` will not be supported until some real requirement come.
            // if (nameMap) {
            //     named = applyNameMap(named, nameMap);
            // }

            let (regions, regionsMap) = createRegions(&firstGraphic.named);
            GeoSource { boundingRect: firstGraphic.boundingRect, regions: Rc::new(regions), regionsMap: Rc::new(regionsMap) }
        };
        self._loaded.get_or_init(load).clone()
    }

    fn _buildGraphic(&self) -> GeoSVGGraphicRecord {
        let option = SVGParserOption { ignoreViewBox: true, ignoreRootClip: true, ..Default::default() };
        let result = parseSVG(&self._svg, &option);
        let result = result.unwrap_or_else(|| {
            // (Upstream throws.)
            platform::log("Invalid svg format");
            SVGParserResult {
                root: Group::new(),
                width: None,
                height: None,
                viewBoxRect: None,
                viewBoxTransform: None,
                named: Vec::new(),
            }
        });
        let rootFromParse = result.root;

        // Note: we keep the covenant that the root has no transform. So always add an extra root.
        let root = Group::new();
        root.add(&rootFromParse);
        GeoSVGGraphicRoot::mark(&root);

        // [THE_RULE_OF_VIEWPORT_AND_VIEWBOX]
        //
        // Consider: `<svg width="..." height="..." viewBox="...">`
        // - the `width/height` we call it `svgWidth/svgHeight` for short.
        // - `(0, 0, svgWidth, svgHeight)` defines the viewport of the SVG, or say,
        //   "viewport boundingRect", or `boundingRect` for short.
        // - `viewBox` defines the transform from the real content ot the viewport.
        //   `viewBox` has the same unit as the content of SVG.
        //   If `viewBox` exists, a transform is defined, so the unit of `svgWidth/svgHeight` become
        //   different from the content of SVG. Otherwise, they are the same.
        //
        // If both `svgWidth/svgHeight/viewBox` are specified in a SVG file, the transform rule will be:
        // 0. `boundingRect` is `(0, 0, svgWidth, svgHeight)`. Set it to Geo['_rect'] (View['_rect']).
        // 1. Make a transform from `viewBox` to `boundingRect`.
        //    Note: only support `preserveAspectRatio 'xMidYMid'` here. That is, this transform will preserve
        //    the aspect ratio.
        // 2. Make a transform from boundingRect to Geo['_viewRect'] (View['_viewRect'])
        //    (`Geo`/`View` will do this job).
        //    Note: this transform might not preserve aspect radio, which depending on how users specify
        //    viewRect in echarts option (e.g., `geo.left/top/width/height` will not preserve aspect ratio,
        //    but `geo.layoutCenter/layoutSize` will preserve aspect ratio).
        //
        // If `svgWidth/svgHeight` not specified, we use `viewBox` as the `boundingRect` to make the SVG
        // layout look good.
        //
        // If neither `svgWidth/svgHeight` nor `viewBox` are not specified, we calculate the boundingRect
        // of the SVG content and use them to make SVG layout look good.

        let viewBoxRect = result.viewBoxRect;

        let boundingRect = self._boundingRect.get().unwrap_or_else(|| {
            let mut x = result.width.map(|svgWidth| (0.0, svgWidth)).or(viewBoxRect.map(|rect| (rect.x, rect.width)));
            let mut y = result.height.map(|svgHeight| (0.0, svgHeight)).or(viewBoxRect.map(|rect| (rect.y, rect.height)));

            // If both viewBox and svgWidth/svgHeight not specified,
            // we have to determine how to layout those element to make them look good.
            if x.is_none() || y.is_none() {
                let calculatedBoundingRect = rootFromParse.getBoundingRect();
                x = x.or(Some((calculatedBoundingRect.x, calculatedBoundingRect.width)));
                y = y.or(Some((calculatedBoundingRect.y, calculatedBoundingRect.height)));
            }
            let ((x, width), (y, height)) = (x.unwrap_or_default(), y.unwrap_or_default());
            BoundingRect::new(x, y, width, height)
        });
        self._boundingRect.set(Some(boundingRect));

        if let Some(viewBoxRect) = viewBoxRect {
            let viewBoxTransform = makeViewBoxTransform(&viewBoxRect, &boundingRect);
            // Only support `preserveAspectRatio 'xMidYMid'`
            let mut tf = rootFromParse.tfMut();
            tf.scaleX = viewBoxTransform.scale;
            tf.scaleY = viewBoxTransform.scale;
            tf.x = viewBoxTransform.x;
            tf.y = viewBoxTransform.y;
        }

        // SVG needs to clip based on `viewBox`. And some SVG files really rely on this feature.
        // They do not strictly confine all of the content inside a display rect, but deliberately
        // use a `viewBox` to define a displayable rect.
        // PENDING:
        // The drawback of the `setClipPath` here is: the region label (genereted by echarts) near the
        // edge might also be clipped, because region labels are put as `textContent` of the SVG path.
        let BoundingRect { x, y, width, height } = boundingRect;
        root.setClipPath(&Path::new(RectShape { x, y, width, height, ..Default::default() }));

        let isRegionAvailable = |item: &Rc<SVGParserResultNamedItem>| {
            REGION_AVAILABLE_SVG_TAG_MAP.contains(&item.svgNodeTagLower)
        };
        let named: Vec<_> = result.named.into_iter().filter(isRegionAvailable).collect();
        named.iter().for_each(|namedItem| setSilent(&namedItem.el));

        GeoSVGGraphicRecord { root, boundingRect, named }
    }

    /// Consider:
    /// (1) One graphic element can not be shared by different `geoView` running simultaneously.
    ///     Notice, also need to consider multiple echarts instances share a `mapRecord`.
    /// (2) Converting SVG to graphic elements is time consuming.
    /// (3) In the current architecture, `load` should be called frequently to get boundingRect,
    ///     and it is called without view info.
    ///
    /// So we maintain graphic elements in this module, and enables `view` to use/return these
    /// graphics from/to the pool with it's uid.
    pub fn useGraphic(&self, hostKey: &Str /* , nameMap: NameMap */) -> Rc<GeoSVGGraphicRecord> {
        if let Some(svgGraphic) = self._usedGraphicMap.borrow().get(hostKey) {
            return svgGraphic.clone();
        }

        let freed = self._freedGraphics.borrow_mut().pop();
        // use the first boundingRect to avoid duplicated boundingRect calculation.
        let svgGraphic = freed.unwrap_or_else(|| Rc::new(self._buildGraphic()));

        self._usedGraphicMap.borrow_mut().insert(hostKey.clone(), svgGraphic.clone());

        // PENDING: `nameMap` will not be supported until some real requirement come.
        // `nameMap` can only be obtained from echarts option.
        // The original `named` must not be modified.
        // if (nameMap) {
        //     svgGraphic = extend({}, svgGraphic);
        //     svgGraphic.named = applyNameMap(svgGraphic.named, nameMap);
        // }

        svgGraphic
    }

    pub fn freeGraphic(&self, hostKey: &str) {
        if let Some(svgGraphic) = self._usedGraphicMap.borrow_mut().remove(hostKey) {
            self._freedGraphics.borrow_mut().push(svgGraphic);
        }
    }
}

fn setSilent(el: &El) {
    // Only named element has silent: false, other elements should
    // act as background and has no user interaction.
    el.silent.set(false);
    // text|tspan will be converted to group.
    if el.isGroup() {
        el.traverse(&mut |child| {
            child.silent.set(false);
            false
        });
    }
}

type RegionsMap = HashMap<Str, Rc<Region>>;

fn createRegions(named: &[Rc<SVGParserResultNamedItem>]) -> (Vec<Rc<Region>>, RegionsMap) {
    let mut regions = Vec::new();
    let mut regionsMap = RegionsMap::new();

    // Create resions only for the first graphic.
    for namedItem in named {
        // Region has feature to calculate center for tooltip or other features.
        // If there is a <g name="xxx">, the center should be the center of the
        // bounding rect of the g.
        if namedItem.namedFrom.is_some() {
            continue;
        }

        let region = Rc::new(Region::geoSVG(namedItem.name.clone(), namedItem.el.clone()));
        // PENDING: if `nameMap` supported, this region can not be mounted on
        // `this`, but can only be created each time `load()` called.
        regions.push(region.clone());
        // PENDING: if multiple tag named with the same name, only one will be
        // found by `_regionsMap`. `_regionsMap` is used to find a coordinate
        // by name. We use `region.getCenter()` as the coordinate.
        regionsMap.insert(namedItem.name.clone(), region);
    }

    (regions, regionsMap)
}

// PENDING: `nameMap` will not be supported until some real requirement come.
// /**
//  * Use the alias in geoNameMap.
//  * The input `named` must not be modified.
//  */
// function applyNameMap(
//     named: GeoSVGGraphicRecord['named'],
//     nameMap: NameMap
// ): GeoSVGGraphicRecord['named'] {
//     const result = [] as GeoSVGGraphicRecord['named'];
//     for (let i = 0; i < named.length; i++) {
//         let regionGraphic = named[i];
//         const name = regionGraphic.name;
//         if (nameMap && nameMap.hasOwnProperty(name)) {
//             regionGraphic = extend({}, regionGraphic);
//             regionGraphic.name = name;
//         }
//         result.push(regionGraphic);
//     }
//     return result;
// }
