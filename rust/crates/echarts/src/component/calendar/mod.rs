// Ported from echarts/src/component/calendar/install.ts — keep in sync with upstream

#[path = "CalendarView.rs"]
mod calendar_view;

use crate::coord::calendar::{Calendar, CalendarModelHooks, CALENDAR_DIMENSIONS, CALENDAR_DIMENSION_TYPES};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::model::{registerClass, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn install() {
    registerClass(ComponentClass {
        type_: "calendar".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/calendar.json"),
        hooks: || Box::new(CalendarModelHooks),
    });
    registerComponentView("calendar", || Box::new(calendar_view::CalendarView));
    CoordinateSystemManager::register(
        "calendar",
        CoordinateSystemCreator {
            create: Calendar::create,
            dimensions: &CALENDAR_DIMENSIONS,
            dimensionTypes: &CALENDAR_DIMENSION_TYPES,
        },
    );
}
