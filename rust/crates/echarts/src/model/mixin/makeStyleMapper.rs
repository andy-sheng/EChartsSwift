// Ported from echarts/src/model/mixin/makeStyleMapper.ts — keep in sync with upstream
// TODO Parse shadow style
// TODO Only shallow path support

use jsvalue::Object;

use crate::model::Model;

/// (name in the style, name in the option)
pub type StyleKeyMap = &'static [(&'static str, &'static str)];

/// (model, excludes, includes)
pub type StyleMapper = fn(&Model, &[&str], Option<&[&str]>) -> Object;

pub fn makeStyleMapper(
    properties: StyleKeyMap,
    model: &Model,
    excludes: &[&str],
    includes: Option<&[&str]>,
    ignoreParent: bool,
) -> Object {
    let mut style = Object::new();
    for (styleName, propName) in properties {
        if excludes.contains(propName) || includes.is_some_and(|includes| !includes.contains(propName)) {
            continue;
        }
        let val = model.getShallowIgnoreParent(propName, ignoreParent);
        if !val.is_nullish() {
            style.set(*styleName, val);
        }
    }
    // TODO Text or image?
    style
}
