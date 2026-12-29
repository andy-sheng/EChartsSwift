// Ported from echarts/src/animation/morphTransitionHelper.ts — keep in sync with upstream

use std::rc::Rc;

use jsvalue::{Func, Value};
use zrender::tool::morphPath::{
    combineMorph, isCombineMorphing, morphPath, separateMorph, CombineConfig, DividePath, DividePathParams,
    MorphIndividuals,
};
use zrender::tool::path::clonePath;
use zrender::{El, ElementAnimateConfig};

use super::basicTransition::{getAnimationConfig, AnimationConfig, AnimationType};
use crate::model::SeriesModel;
use crate::util::types::getECElement;

type DescendentPaths = Vec<El>;

/// upstream: `DescendentPaths | DescendentPaths[]`
pub enum MorphPaths {
    Single(DescendentPaths),
    Multiple(Vec<DescendentPaths>),
}

impl MorphPaths {
    fn isEmpty(&self) -> bool {
        match self {
            MorphPaths::Single(paths) => paths.is_empty(),
            MorphPaths::Multiple(paths) => paths.is_empty(),
        }
    }
}

#[derive(Clone)]
struct MorphingBatch {
    one: El,
    many: Vec<El>,
}

fn prepareMorphBatches(one: &[El], many: &[DescendentPaths]) -> Vec<MorphingBatch> {
    let mut batches: Vec<MorphingBatch> =
        one.iter().map(|one| MorphingBatch { one: one.clone(), many: Vec::new() }).collect();
    let batchCount = batches.len();

    for paths in many {
        for (k, path) in paths.iter().enumerate() {
            batches[k % batchCount].many.push(path.clone());
        }
    }

    let mut off = 0;
    // If one has more paths than each one of many. average them.
    for i in (0..batchCount).rev() {
        if batches[i].many.is_empty() {
            let moveFrom = batches[off].many.clone();
            if moveFrom.len() <= 1 { // Not enough
                // Start from the first one.
                if off > 0 {
                    off = 0;
                } else {
                    return batches;
                }
            }
            let mid = moveFrom.len().div_ceil(2);
            batches[i].many = moveFrom[mid..].to_vec();
            batches[off].many = moveFrom[..mid].to_vec();

            off += 1;
        }
    }

    batches
}

/// upstream: `pathDividers`
fn pathDivider(divideShape: &Value) -> Option<DividePath> {
    match divideShape.as_str() {
        Some("clone") => Some(Rc::new(|params: &DividePathParams| {
            // Fitting the alpha
            let approxOpacity = 1.0 - (1.0 - params.path.styleNumber("opacity")).powf(1.0 / params.count as f64);
            (0..params.count)
                .map(|_| {
                    let cloned = clonePath(params.path, false);
                    cloned.setStyleValue("opacity", approxOpacity);
                    cloned
                })
                .collect()
        })),
        // Use the default divider
        _ => None,
    }
}

/// It gets the individual paths that are left and reached, the paths that they are a part of, and the animation.
pub type AnimateOtherProps<'a> = &'a dyn Fn(&El, &El, Option<&El>, Option<&El>, &ElementAnimateConfig);

/// What `morphOneBatch` uses of the variables of `applyMorphAnimation`
struct MorphAnimation<'a> {
    divideShape: &'a Value,
    animationDelay: Option<Func>,
    animationCfg: ElementAnimateConfig,
    animateOtherProps: AnimateOtherProps<'a>,
}

impl From<AnimationConfig> for ElementAnimateConfig {
    fn from(config: AnimationConfig) -> Self {
        ElementAnimateConfig {
            duration: Some(config.duration),
            delay: Some(config.delay),
            easing: config.easing,
            ..Default::default()
        }
    }
}

fn callAnimationDelay(animationDelay: &Func, index: usize, count: usize) -> Value {
    (animationDelay.0)(&[index.into(), count.into()])
}

impl MorphAnimation<'_> {
    /// The animation of one of `count` paths
    fn individualAnimationCfg(&self, index: usize, count: usize) -> ElementAnimateConfig {
        let mut animationCfg = self.animationCfg.clone();
        if let Some(animationDelay) = &self.animationDelay {
            let delay = callAnimationDelay(animationDelay, index, count);
            if !delay.is_nullish() {
                animationCfg.delay = Some(delay.to_number());
            }
        }
        animationCfg
    }

    fn morphOneBatch(
        &self, batch: &MorphingBatch, fromIsMany: bool, animateIndex: usize, animateCount: usize, forceManyOne: bool,
    ) {
        let MorphingBatch { one: batchOne, many: batchMany } = batch;
        if batchMany.len() == 1 && !forceManyOne {
            // Is one to one
            let (batchFrom, batchTo) = if fromIsMany { (&batchMany[0], batchOne) } else { (batchOne, &batchMany[0]) };

            if isCombineMorphing(batchFrom) {
                // Keep doing combine animation.
                let batch = MorphingBatch { many: vec![batchFrom.clone()], one: batchTo.clone() };
                self.morphOneBatch(&batch, true, animateIndex, animateCount, true);
            } else {
                let individualAnimationCfg = self.individualAnimationCfg(animateIndex, animateCount);
                morphPath(batchFrom, batchTo, &individualAnimationCfg);
                let (from, to) = (batchFrom, batchTo);
                (self.animateOtherProps)(from, to, Some(from), Some(to), &individualAnimationCfg);
            }
        } else {
            let separateAnimationCfg = CombineConfig {
                animation: self.animationCfg.clone(),
                dividePath: pathDivider(self.divideShape),
                individualDelay: self.animationDelay.clone().map(|animationDelay| {
                    let delay = move |idx: usize, _: usize, _: &El, _: &El| {
                        callAnimationDelay(&animationDelay, idx + animateIndex, animateCount).to_number()
                    };
                    Rc::new(delay) as _
                }),
            };

            let MorphIndividuals { fromIndividuals, toIndividuals, .. } = if fromIsMany {
                combineMorph(batchMany, batchOne, &separateAnimationCfg)
            } else {
                separateMorph(batchOne, batchMany.clone(), &separateAnimationCfg)
            };

            let count = fromIndividuals.len();
            for (k, (from, to)) in fromIndividuals.iter().zip(&toIndividuals).enumerate() {
                let individualAnimationCfg = self.individualAnimationCfg(k, count);
                let (one, many) = (Some(batchOne), batchMany.get(k));
                let (rawFrom, rawTo) = if fromIsMany { (many, one) } else { (one, many) };
                (self.animateOtherProps)(from, to, rawFrom, rawTo, &individualAnimationCfg);
            }
        }
    }
}

/// `from` and `to` are not both `Multiple`.
pub fn applyMorphAnimation(
    from: &MorphPaths,
    to: &MorphPaths,
    divideShape: &Value,
    seriesModel: &Rc<SeriesModel>,
    dataIndex: usize,
    animateOtherProps: AnimateOtherProps,
) {
    if from.isEmpty() || to.isEmpty() {
        return;
    }

    let updateAnimationCfg =
        getAnimationConfig(AnimationType::Update, seriesModel, Some(dataIndex), None, || Value::Undefined);
    let Some(updateAnimationCfg) = updateAnimationCfg.filter(|config| config.duration > 0.0) else { return };
    let animationDelay = seriesModel.getModel("universalTransition").get("delay").as_func().cloned();

    // Need to setToFinal so the further calculation based on the style can be correct.
    // Like emphasis color.
    let animationCfg = ElementAnimateConfig { setToFinal: true, ..updateAnimationCfg.into() };

    let (fromIsMany, morphBatches) = match (from, to) {
        // manyToOne
        (MorphPaths::Multiple(many), MorphPaths::Single(one)) => (true, prepareMorphBatches(one, many)),
        // oneToMany
        (MorphPaths::Single(one), MorphPaths::Multiple(many)) => (false, prepareMorphBatches(one, many)),
        // Is one to one. If the path number not match. also needs do merge and separate morphing.
        (MorphPaths::Single(from), MorphPaths::Single(to)) => {
            let fromIsMany = from.len() > to.len();
            let (one, many) = if fromIsMany { (to, from) } else { (from, to) };
            (fromIsMany, prepareMorphBatches(one, std::slice::from_ref(many)))
        }
        (MorphPaths::Multiple(_), MorphPaths::Multiple(_)) => return,
    };

    let animation = MorphAnimation { divideShape, animationDelay, animationCfg, animateOtherProps };
    let animateCount = morphBatches.iter().map(|batch| batch.many.len()).sum();
    let mut animateIndex = 0;
    for batch in &morphBatches {
        animation.morphOneBatch(batch, fromIsMany, animateIndex, animateCount, false);
        animateIndex += batch.many.len();
    }
}

pub fn getPathList(element: &El) -> DescendentPaths {
    let mut pathList = Vec::new();

    element.traverse(&mut |el| {
        if el.asPath().is_some()
            && !getECElement(el).disableMorphing.get()
            && !el.invisible.get()
            && !el.ignore.get()
        {
            pathList.push(el.clone());
        }
        false
    });
    pathList
}
