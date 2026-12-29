// Ported from echarts/src/component/title/install.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{obj, Value};
use zrender::core::platform;
use zrender::graphic::shape::RectShape;
use zrender::graphic::{Path, ZRText};

use crate::core::Api;
use crate::label::labelStyle::{createTextStyle, TextCommonParams};
use crate::model::{registerClass, ComponentClass, ComponentHooks, ComponentModel, GlobalModel, LayoutMode};
use crate::util::innerStore::getECData;
use crate::util::layout::{getLayoutRect, getRefContainer};
use crate::view::{registerComponentView, View, ViewHooks};

struct TitleModelHooks;

impl ComponentHooks for TitleModelHooks {}

// View
struct TitleView;

impl ViewHooks for TitleView {
    fn render(
        &self, this: &Rc<View>, titleModel: &Rc<ComponentModel>, _ecModel: &Rc<GlobalModel>, api: &Api, _payload: &Value,
    ) {
        this.group.removeAll();

        if !titleModel.get("show").truthy() {
            return;
        }

        let group = &this.group;

        let textStyleModel = titleModel.getModel("textStyle");
        let subtextStyleModel = titleModel.getModel("subtextStyle");

        let mut textAlign = titleModel.get("textAlign");
        let mut textVerticalAlign = titleModel.get("textBaseline").or(titleModel.get("textVerticalAlign"));

        let common = TextCommonParams { disableBox: true, ..Default::default() };
        let specified = obj! { text: titleModel.get("text"), fill: textStyleModel.getTextColor(false) };
        let textEl = ZRText::new(createTextStyle(&textStyleModel, Some(&specified), &common, false, false));
        textEl.z2.set(10.0);

        let textRect = textEl.getBoundingRect();

        let subText = titleModel.get("subtext");
        let specified = obj! {
            text: subText.clone(),
            fill: subtextStyleModel.getTextColor(false),
            y: textRect.height + titleModel.get("itemGap").to_number(),
            verticalAlign: "top",
        };
        let subTextEl = ZRText::new(createTextStyle(&subtextStyleModel, Some(&specified), &common, false, false));
        subTextEl.z2.set(10.0);

        let triggerEvent = titleModel.getIgnoreParent("triggerEvent").truthy();

        for (el, link, target) in [(&textEl, "link", "target"), (&subTextEl, "sublink", "subtarget")] {
            let link = titleModel.get(link);
            el.silent.set(!link.truthy() && !triggerEvent);

            if link.truthy() {
                let (link, target) = (link.to_js_string(), format!("_{}", titleModel.get(target).to_js_string()));
                el.events.on("click", move |_| platform::openLink(&link, &target));
            }

            getECData(el).borrow_mut().eventData =
                triggerEvent.then(|| obj! { componentType: "title", componentIndex: titleModel.componentIndex });
        }

        group.add(&textEl);
        if subText.truthy() {
            group.add(&subTextEl);
        }
        // If no subText, but add subTextEl, there will be an empty line.

        let groupRect = group.getBoundingRect();
        let mut layoutOption = titleModel.getBoxLayoutParams();
        layoutOption.set("width", groupRect.width);
        layoutOption.set("height", groupRect.height);

        let mut layoutRect =
            getLayoutRect(&layoutOption, &getRefContainer(titleModel, api), &titleModel.get("padding"));
        // Adjust text align based on position
        if !textAlign.truthy() {
            // Align left if title is on the left. center and right is same
            textAlign = titleModel.get("left").or_falsy(titleModel.get("right"));
            if textAlign.is("middle") {
                textAlign = "center".into();
            }
            // Adjust layout by text align
            if textAlign.is("right") {
                layoutRect.rect.x += layoutRect.rect.width;
            } else if textAlign.is("center") {
                layoutRect.rect.x += layoutRect.rect.width / 2.0;
            }
        }
        if !textVerticalAlign.truthy() {
            textVerticalAlign = titleModel.get("top").or_falsy(titleModel.get("bottom"));
            if textVerticalAlign.is("center") {
                textVerticalAlign = "middle".into();
            }
            if textVerticalAlign.is("bottom") {
                layoutRect.rect.y += layoutRect.rect.height;
            } else if textVerticalAlign.is("middle") {
                layoutRect.rect.y += layoutRect.rect.height / 2.0;
            }

            textVerticalAlign = textVerticalAlign.or_falsy("top");
        }

        group.setPosition(layoutRect.x, layoutRect.y);
        group.markRedraw();
        let alignStyle = obj! { align: textAlign, verticalAlign: textVerticalAlign };
        textEl.setStyle(&alignStyle);
        subTextEl.setStyle(&alignStyle);

        // Render background
        // Get groupRect again because textAlign has been changed
        let groupRect = group.getBoundingRect();
        let padding = layoutRect.margin;
        let mut style = titleModel.getItemStyle(&["color", "opacity"], None);
        style.set("fill", titleModel.get("backgroundColor"));
        let rect = Path::new(RectShape {
            x: groupRect.x - padding[3],
            y: groupRect.y - padding[0],
            width: groupRect.width + padding[1] + padding[3],
            height: groupRect.height + padding[0] + padding[2],
            r: titleModel.get("borderRadius"),
        });
        rect.setStyle(&style);
        if let Some(path) = rect.asPath() {
            path.subPixelOptimize.set(true);
        }
        rect.silent.set(true);

        group.add(&rect);
    }
}

pub fn install() {
    registerClass(ComponentClass {
        type_: "title".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode { ignoreSize: [true, true] }),
        defaultOption: include_str!("../../defaults/title.json"),
        hooks: || Box::new(TitleModelHooks),
    });
    registerComponentView("title", || Box::new(TitleView));
}
