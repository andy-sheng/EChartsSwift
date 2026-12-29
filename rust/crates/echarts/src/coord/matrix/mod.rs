#[path = "Matrix.rs"]
#[allow(clippy::module_inception)]
mod matrix;
#[path = "MatrixBodyCorner.rs"]
mod matrix_body_corner;
#[path = "MatrixDim.rs"]
mod matrix_dim;
#[path = "MatrixModel.rs"]
mod matrix_model;
pub mod matrixCoordHelper;
pub mod prepareCustom;

pub use matrix::{matrixOf, Matrix, MATRIX_DIMENSIONS, MATRIX_DIMENSION_TYPES};
pub use matrix_body_corner::{MatrixBodyCorner, MatrixBodyCornerCell, MatrixBodyOrCornerKind};
pub use matrix_dim::{MatrixDim, MatrixDimPair, MatrixDimensionCell, MatrixDimensionLevelInfo, MatrixXYLocatorRange};
pub use matrix_model::{getBody, getCorner, getDimensionModel, getDims, MatrixModelHooks};
