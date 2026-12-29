// Ported from echarts/src/component/axis/installBreak.ts — keep in sync with upstream

use super::axisAction::registerAxisBreakActions;
use super::axisBreakHelperImpl::installAxisBreakHelper;
use crate::scale::breakImpl::installScaleBreakHelper;

pub fn installAxisBreak() {
    registerAxisBreakActions();

    installScaleBreakHelper();
    installAxisBreakHelper();
}
