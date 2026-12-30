// Ported from echarts/src/model/OptionManager.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Object, Value};

use super::GlobalModel;
use crate::core::Api;

/// (option, isNew)
pub type OptionPreprocessor = Rc<dyn Fn(&mut Value, bool)>;

#[derive(Clone, Default)]
struct ParsedRawOption {
    baseOption: Value,
    timelineOptions: Vec<Value>,
    mediaDefault: Option<Value>,
    mediaList: Vec<Value>,
}

/// TERM EXPLANATIONS:
/// See `ECOption` and `ECUnitOption` in `src/util/types.ts`.
#[derive(Default)]
pub struct OptionManager {
    _timelineOptions: Vec<Value>,

    _mediaList: Vec<Value>,

    _mediaDefault: Option<Value>,

    /// -1, means default. (`None` here)
    /// empty means no media.
    _currentMediaIndices: Vec<Option<usize>>,

    _optionBackup: Option<ParsedRawOption>,

    _newBaseOption: Value,
}

// timeline.notMerge is not supported in ec3. Firstly there is rearly
// case that notMerge is needed. Secondly supporting 'notMerge' requires
// rawOption cloned and backuped when timeline changed, which does no
// good to performance. What's more, that both timeline and setOption
// method supply 'notMerge' brings complex and some problems.
// Consider this case:
// (step1) chart.setOption({timeline: {notMerge: false}, ...}, false);
// (step2) chart.setOption({timeline: {notMerge: true}, ...}, false);

impl OptionManager {
    pub fn setOption(&mut self, rawOption: Value, optionPreprocessorFuncs: &[OptionPreprocessor]) {
        // FIXME
        // If some property is set in timeline options or media option but
        // not set in baseOption, a warning should be given.

        let newParsedOption = parseRawOption(rawOption, optionPreprocessorFuncs, self._optionBackup.is_none());
        self._newBaseOption = newParsedOption.baseOption.clone();

        // For setOption at second time (using merge mode);
        match &mut self._optionBackup {
            Some(optionBackup) => {
                // FIXME
                // the restore merge solution is essentially incorrect.
                // the mapping can not be 100% consistent with ecModel, which probably brings
                // potential bug!

                // For simplicity, timeline options and media options do not support merge,
                // that is, if you `setOption` twice and both has timeline options, the latter
                // timeline options will not be merged to the former, but just substitute them.
                if !newParsedOption.timelineOptions.is_empty() {
                    optionBackup.timelineOptions = newParsedOption.timelineOptions;
                }
                if !newParsedOption.mediaList.is_empty() {
                    optionBackup.mediaList = newParsedOption.mediaList;
                }
                if newParsedOption.mediaDefault.is_some() {
                    optionBackup.mediaDefault = newParsedOption.mediaDefault;
                }
            }
            None => self._optionBackup = Some(newParsedOption),
        }
    }

    pub fn mountOption(&mut self, isRecreate: bool) -> Value {
        let optionBackup = self._optionBackup.clone().unwrap_or_default();

        self._timelineOptions = optionBackup.timelineOptions;
        self._mediaList = optionBackup.mediaList;
        self._mediaDefault = optionBackup.mediaDefault;
        self._currentMediaIndices = Vec::new();

        // this._optionBackup.baseOption, which is created at the first `setOption`
        // called, and is merged into every new option by inner method `mergeToBackupOption`
        // each time `setOption` called, can be only used in `isRecreate`, because
        // its reliability is under suspicion. In other cases option merge is
        // performed by `model.mergeOption`.
        if isRecreate { optionBackup.baseOption } else { self._newBaseOption.clone() }
    }

    pub fn getTimelineOption(&self, ecModel: &GlobalModel) -> Option<Value> {
        if self._timelineOptions.is_empty() {
            return None;
        }
        // getTimelineOption can only be called after ecModel inited,
        // so we can get currentIndex from timelineModel.
        let timelineModel = ecModel.getComponent("timeline", None)?;
        let currentIndex = timelineModel.option().get("currentIndex").as_f64()?;
        self._timelineOptions.get(currentIndex as usize).cloned()
    }

    pub fn getMediaOption(&mut self, api: &Api) -> Vec<Value> {
        // No media defined.
        if self._mediaList.is_empty() && self._mediaDefault.is_none() {
            return Vec::new();
        }

        // Multi media may be applied, the latter defined media has higher priority.
        let applied = |(i, media): (usize, &Value)| {
            applyMediaQuery(media.get("query"), api.getWidth(), api.getHeight()).then_some(Some(i))
        };
        let mut indices: Vec<Option<usize>> = self._mediaList.iter().enumerate().filter_map(applied).collect();

        // FIXME
        // Whether mediaDefault should force users to provide? Otherwise
        // the change by media query can not be recorvered.
        if indices.is_empty() && self._mediaDefault.is_some() {
            indices = vec![None];
        }

        let result = if indices != self._currentMediaIndices {
            let option = |index: &Option<usize>| match index {
                None => self._mediaDefault.as_ref().map(|media| media.get("option").clone()),
                Some(index) => Some(self._mediaList[*index].get("option").clone()),
            };
            indices.iter().filter_map(option).collect()
        } else {
            // Otherwise return nothing.
            Vec::new()
        };

        self._currentMediaIndices = indices;
        result
    }
}

/// [RAW_OPTION_PATTERNS]
/// (Note: "series: []" represents all other props in `ECUnitOption`)
///
/// (1) No prop "baseOption" declared:
/// Root option is used as "baseOption" (except prop "options" and "media").
/// ```js
/// option = {
///     series: [],
///     timeline: {},
///     options: [],
///     media: {},
/// }
/// ```
///
/// (2) Prop "baseOption" declared:
/// If "baseOption" declared, `ECUnitOption` props can only be declared
/// inside "baseOption" except prop "timeline" (compat ec2).
/// ```js
/// option = {
///     baseOption: {
///         timeline: {},
///         series: [],
///     },
///     options: []
///     media: []
/// };
/// option = {
///     // ec3 compat ec2: allow (only) `timeline` declared
///     // outside baseOption. Keep this setting for compat.
///     timeline: {},
///     baseOption: {
///         series: [],
///     },
///     options: [],
///     media: []
/// };
/// ```
fn parseRawOption(rawOption: Value, optionPreprocessorFuncs: &[OptionPreprocessor], isNew: bool) -> ParsedRawOption {
    let mut mediaList = Vec::new();
    let mut mediaDefault = None;

    let declaredBaseOption = rawOption.get("baseOption").clone();
    // Compatible with ec2, [RAW_OPTION_PATTERNS] above.
    let timelineOnRoot = rawOption.get("timeline").clone();
    let timelineOptionsOnRoot = rawOption.get("options").clone();
    let mediaOnRoot = rawOption.get("media").clone();
    let hasMedia = mediaOnRoot.truthy();
    let hasTimeline =
        timelineOptionsOnRoot.truthy() || timelineOnRoot.truthy() || declaredBaseOption.get("timeline").truthy();

    let mut baseOption;
    if declaredBaseOption.truthy() {
        baseOption = declaredBaseOption;
        // For merge option.
        if !baseOption.get("timeline").truthy() {
            set(&mut baseOption, "timeline", timelineOnRoot);
        }
    }
    // For convenience, enable to use the root option as the `baseOption`:
    // `{ ...normalOptionProps, media: [{ ... }, { ... }] }`
    else {
        baseOption = rawOption;
        if hasTimeline || hasMedia {
            set(&mut baseOption, "options", Value::Null);
            set(&mut baseOption, "media", Value::Null);
        }
    }

    // Illegal media option if it is not an array. Must be like { media: [ {...}, {...} ] }
    for singleMedia in mediaOnRoot.as_array().unwrap_or(&[]) {
        if singleMedia.get("option").truthy() {
            if singleMedia.get("query").truthy() {
                mediaList.push(singleMedia.clone());
            } else if mediaDefault.is_none() {
                // Use the first media default.
                mediaDefault = Some(singleMedia.clone());
            }
        }
    }

    let doPreprocess = |option: &mut Value| optionPreprocessorFuncs.iter().for_each(|preProcess| preProcess(option, isNew));

    doPreprocess(&mut baseOption);
    let mut timelineOptions = timelineOptionsOnRoot.as_array().map(<[Value]>::to_vec).unwrap_or_default();
    timelineOptions.iter_mut().for_each(doPreprocess);
    for media in &mut mediaList {
        if let Some(option) = media.object_mut().and_then(|media| media.get_mut("option")) {
            doPreprocess(option);
        }
    }

    ParsedRawOption { baseOption, timelineOptions, mediaDefault, mediaList }
}

fn set(option: &mut Value, key: &'static str, value: Value) {
    if let Some(option) = option.object_mut() {
        option.set(key, value);
    }
}

/// @see <http://www.w3.org/TR/css3-mediaqueries/#media1>
/// Support: width, height, aspectRatio
/// Can use max or min as prefix.
fn applyMediaQuery(query: &Value, ecWidth: f64, ecHeight: f64) -> bool {
    query.as_object().into_iter().flat_map(Object::iter).all(|(attr, value)| {
        let (isMin, realAttr) = match (attr.strip_prefix("min"), attr.strip_prefix("max")) {
            (Some(attr), _) => (true, attr),
            (_, Some(attr)) => (false, attr),
            // Without a prefix it is ignored, as in upstream.
            _ => return true,
        };
        let real = match realAttr.to_lowercase().as_str() {
            "width" => ecWidth,
            "height" => ecHeight,
            "aspectratio" => ecWidth / ecHeight,
            "" => return true,
            _ => f64::NAN,
        };
        let expect = value.to_number();
        if isMin { real >= expect } else { real <= expect }
    })
}
