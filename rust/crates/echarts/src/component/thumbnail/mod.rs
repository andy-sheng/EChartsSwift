// Ported from echarts/src/component/thumbnail/install.ts — keep in sync with upstream

#[path = "ThumbnailBridgeImpl.rs"]
mod thumbnail_bridge_impl;
#[path = "ThumbnailModel.rs"]
mod thumbnail_model;
#[path = "ThumbnailView.rs"]
mod thumbnail_view;

use crate::view::registerComponentView;

pub fn install() {
    thumbnail_model::register();
    registerComponentView(thumbnail_model::COMPONENT_TYPE_THUMBNAIL, || Box::new(thumbnail_view::ThumbnailView));
}
