#[path = "Single.rs"]
mod single;
pub mod prepareCustom;
pub mod singleAxisHelper;
pub mod singleCreator;

pub use single::{singleOf, Single, SINGLE_DIMENSIONS};

// Ported from echarts/src/coord/single/AxisModel.ts — keep in sync with upstream
// (The methods of the model are those of `axisModelCreator`.)

// PENDING: For historical reason,
//  in ec option:
//    It can only declare as `series:{coordinateSystem: "singleAxis", ...}`
//    rather than 'single'. Therefore every `.get('coordinateSystem')` must
//    match "singleAxis". (See `referHelper.ts`)
//    And the component name can only be `singleAxis: {...}`.
//  But the internal convention uses 'singe' as coordinate system name
//  and dimension name.
pub const COORD_SYS_TYPE_SINGLE: &str = "single";
pub const COORD_SYS_TYPE_SINGLE_AXIS_COMPATIBLE: &str = "singleAxis";
pub const COMPONENT_TYPE_SINGLE_AXIS: &str = "singleAxis";
