// Ported from echarts/src/component/matrix/install.ts — keep in sync with upstream

#[path = "MatrixView.rs"]
mod matrix_view;

use crate::coord::matrix::{Matrix, MatrixModelHooks, MATRIX_DIMENSIONS, MATRIX_DIMENSION_TYPES};
use crate::core::coordinateSystem::{CoordinateSystemCreator, CoordinateSystemManager};
use crate::model::{registerClass, ComponentClass, LayoutMode};
use crate::view::registerComponentView;

pub fn install() {
    registerClass(ComponentClass {
        type_: "matrix".into(),
        dependencies: &[],
        layoutMode: Some(LayoutMode::default()),
        defaultOption: include_str!("../../defaults/matrix.json"),
        hooks: || Box::new(MatrixModelHooks),
    });
    registerComponentView("matrix", || Box::new(matrix_view::MatrixView));
    CoordinateSystemManager::register(
        "matrix",
        CoordinateSystemCreator {
            create: Matrix::create,
            dimensions: &MATRIX_DIMENSIONS,
            dimensionTypes: &MATRIX_DIMENSION_TYPES,
        },
    );
}
