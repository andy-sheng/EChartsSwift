// Ported from echarts/src/coord/matrix/MatrixModel.ts — keep in sync with upstream
//! (The description of the options is in upstream.)

use std::cell::RefCell;
use std::rc::Rc;

use jsvalue::{Object, Value};

use super::{MatrixBodyCorner, MatrixBodyOrCornerKind, MatrixDim, MatrixDimPair};
use crate::model::{ComponentHooks, ComponentModel, Model};

#[derive(Default)]
struct MatrixModelProps {
    created: RefCell<Option<Created>>,
}

struct Created {
    /// x, y. (upstream: `MatrixDimensionModel`, whose member `dim` is in `dims`)
    _dimModels: [Rc<ComponentModel>; 2],
    dims: Rc<MatrixDimPair>,

    _body: Rc<MatrixBodyCorner>,
    _corner: Rc<MatrixBodyCorner>,
}

pub struct MatrixModelHooks;

impl ComponentHooks for MatrixModelHooks {
    fn optionUpdated(&self, this: &Rc<ComponentModel>, _newCptOption: Option<&Value>, _isInit: bool) {
        // Simply re-create all to follow model changes.

        this.updateOption(|option| {
            for dim in ["x", "y"] {
                if let Some(dimOption) = option.get_mut(dim).and_then(Value::object_mut) {
                    dimOption.set("type", "category");
                }
            }
        });

        // Do not use matrixModel as the parent model, for preventing from cascade-fetching options to it.
        let _dimModels = ["x", "y"].map(|dim| {
            let mut option = this.getIgnoreParent(dim).as_object().cloned().unwrap_or_else(Object::new);
            option.set("type", "category");
            ComponentModel::newWithoutClass("matrix", "ec_matrix", option.into(), this)
        });

        let dims = Rc::new([MatrixDim::new("x", &_dimModels[0]), MatrixDim::new("y", &_dimModels[1])]);
        for (dimModel, dim) in _dimModels.iter().zip(&*dims) {
            // upstream: `MatrixDimensionModel['getOrdinalMeta']`
            dimModel.setOrdinalMeta(dim.getOrdinalMeta());
        }

        let create = |kind: MatrixBodyOrCornerKind| {
            let model = Model::new(this.getShallow(kind.name()), None, Rc::downgrade(&this.ecModel()));
            Rc::new(MatrixBodyCorner::new(kind, model, dims.clone()))
        };
        let _body = create(MatrixBodyOrCornerKind::Body);
        let _corner = create(MatrixBodyOrCornerKind::Corner);
        this.inner::<MatrixModelProps>().created.replace(Some(Created { _dimModels, dims, _body, _corner }));
    }
}

fn withCreated<T>(this: &ComponentModel, get: impl FnOnce(&Created) -> T) -> T {
    get(this.inner::<MatrixModelProps>().created.borrow().as_ref().expect("`optionUpdated` has been called"))
}

/// upstream: `MatrixModel['getDimensionModel']`
///
/// @param dimIdx 0: x, 1: y
pub fn getDimensionModel(this: &ComponentModel, dimIdx: usize) -> Rc<ComponentModel> {
    withCreated(this, |created| created._dimModels[dimIdx].clone())
}

/// upstream: the member `dim` of the dimension models
pub fn getDims(this: &ComponentModel) -> Rc<MatrixDimPair> {
    withCreated(this, |created| created.dims.clone())
}

/// upstream: `MatrixModel['getBody']`
pub fn getBody(this: &ComponentModel) -> Rc<MatrixBodyCorner> {
    withCreated(this, |created| created._body.clone())
}

/// upstream: `MatrixModel['getCorner']`
pub fn getCorner(this: &ComponentModel) -> Rc<MatrixBodyCorner> {
    withCreated(this, |created| created._corner.clone())
}
