// Ported from echarts/src/core/locale.ts — keep in sync with upstream

use jsvalue::{parse, Object, Value};
use std::cell::RefCell;
use std::collections::HashMap;

// default import ZH and EN lang. The files are generated from i18n/langEN.ts and i18n/langZH.ts.
const LANG_EN: &str = include_str!("i18n/langEN.json");
const LANG_ZH: &str = include_str!("i18n/langZH.json");

pub const LOCALE_ZH: &str = "ZH";
const LOCALE_EN: &str = "EN";
const DEFAULT_LOCALE: &str = LOCALE_EN;

/// upstream takes the language of the browser. A host passes the locale it wants to `init`.
pub const SYSTEM_LANG: &str = DEFAULT_LOCALE;

thread_local!(static localeStorage: RefCell<HashMap<String, Value>> = RefCell::default());

pub fn registerLocale(locale: &str, localeObj: Value) {
    localeStorage.with(|storage| storage.borrow_mut().insert(locale.to_uppercase(), localeObj));
}

/// The locale with this name, which has to be in upper case.
///
/// upstream: `getLocaleModel`, which wraps it in a `Model`
pub fn getLocale(lang: &str) -> Option<Value> {
    let registered = localeStorage.with(|storage| storage.borrow().get(lang).cloned());
    registered.or_else(|| {
        let source = match lang {
            LOCALE_EN => LANG_EN,
            LOCALE_ZH => LANG_ZH,
            _ => return None,
        };
        let locale = parse(source).ok()?;
        registerLocale(lang, locale.clone());
        Some(locale)
    })
}

/// upstream: `getDefaultLocaleModel`
pub fn getDefaultLocale() -> Value {
    getLocale(DEFAULT_LOCALE).unwrap_or_default()
}

/// `locale`: the name of a locale, or an object with the texts that differ from the default ones.
pub fn createLocaleObject(locale: &Value) -> Value {
    let own = match locale.as_str() {
        Some(name) => getLocale(&name.to_uppercase()).unwrap_or_else(|| Object::new().into()),
        None => locale.clone(),
    };
    if locale.is(LOCALE_ZH) || locale.is(LOCALE_EN) { own } else { own.merge(&getDefaultLocale(), false) }
}
