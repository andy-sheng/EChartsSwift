// Ported from echarts/src/component/aria/install.ts — keep in sync with upstream

mod preprocessor;

use crate::core::{registerVisual, PRIORITY_VISUAL_ARIA};
use crate::extension::registerPreprocessor;
use crate::visual::aria::ariaVisualStageHandler;

pub fn install() {
    registerPreprocessor(preprocessor::ariaPreprocessor);
    registerVisual(PRIORITY_VISUAL_ARIA, ariaVisualStageHandler());
}
