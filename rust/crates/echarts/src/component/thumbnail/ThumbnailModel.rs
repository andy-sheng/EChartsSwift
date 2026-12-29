// Ported from echarts/src/component/thumbnail/ThumbnailModel.ts — keep in sync with upstream
//!
//! [NOTE]: thumbnail is implemented as a component, rather than internal data strucutrue,
//!  due to the possibility of serveing geo and related series with a single thumbnail,
//!  and enable to apply some common layout feature, such as matrix coord sys.

// TODO: currently only graph supports thumbnail.
// May need some refactor if serving new components in future.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use jsvalue::Value;
use zrender::core::platform;

use super::thumbnail_bridge_impl::ThumbnailBridgeImpl;
use crate::component::helper::thumbnailBridge::injectThumbnailBridge;
use crate::model::{
    registerClass, ComponentClass, ComponentHooks, ComponentModel, ComponentQuery, GlobalModel, LayoutMode, SeriesModel,
};
use crate::util::model::QueryReferringOpt;

pub const COMPONENT_TYPE_THUMBNAIL: &str = "thumbnail";

/// upstream: the members of `ThumbnailModel`
#[derive(Default)]
struct ThumbnailModelMembers {
    // Never remove after created.
    _birdge: RefCell<Option<Rc<ThumbnailBridgeImpl>>>,

    /// `baseMapProvider` of upstream, once it has been looked for
    // May extend.
    _target: RefCell<Option<Option<Weak<SeriesModel>>>>,
}

struct ThumbnailModel;

impl ComponentHooks for ThumbnailModel {
    fn init(&self, this: &Rc<ComponentModel>, ecModel: &Rc<GlobalModel>) {
        this.preventAutoZ.set(true);
        this.superInit(ecModel);
    }

    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        _updateBridge(this);
    }
}

fn _updateBridge(this: &Rc<ComponentModel>) {
    let members = this.inner::<ThumbnailModelMembers>();
    let bridge =
        members._birdge.borrow_mut().get_or_insert_with(|| Rc::new(ThumbnailBridgeImpl::new(this))).clone();

    // Clear all, in case of option changed.
    members._target.replace(None);
    this.ecModel().eachSeries(|series, _| injectThumbnailBridge(series, None));

    if shouldShow(this) {
        // If a component is targeted by more than one thumbnails, simply only the last one works.
        if let Some(baseMapProvider) = getTarget(this) {
            injectThumbnailBridge(&baseMapProvider, Some(bridge));
        }
    }
}

pub fn shouldShow(this: &ComponentModel) -> bool {
    this.getShallow("show").truthy()
}

/// upstream: `getTarget().baseMapProvider`
pub fn getTarget(this: &ComponentModel) -> Option<Rc<SeriesModel>> {
    let members = this.inner::<ThumbnailModelMembers>();
    if let Some(target) = &*members._target.borrow() {
        return target.as_ref()?.upgrade();
    }

    // Find by `seriesId`/`seriesIndex`.
    let opt = QueryReferringOpt { useDefault: false, enableAll: false, enableNone: false };
    let mut series = this.getReferringComponents("series", opt).models.into_iter().next();
    if let Some(found) = &series {
        if found.subType != "graph" {
            platform::log(&format!("series.{} is not supported in thumbnail.", found.subType));
            series = None;
        }
    } else {
        // If no xxxId and xxxIndex specified, find the first series.graph. If other components,
        // such as geo, is supported in future, the default stretagy may be extended.
        let condition =
            ComponentQuery { mainType: "series".into(), subType: Some("graph".into()), ..ComponentQuery::default() };
        series = this.ecModel().queryComponents(&condition).into_iter().next();
    }

    members._target.replace(Some(series.as_ref().map(Rc::downgrade)));

    series
}

pub fn register() {
    registerClass(ComponentClass {
        type_: COMPONENT_TYPE_THUMBNAIL.into(),
        // All the supported components should be added here.
        dependencies: &["series", "geo"],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/thumbnail.json"),
        hooks: || Box::new(ThumbnailModel),
    });
}
