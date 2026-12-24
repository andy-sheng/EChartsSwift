// Ported from echarts/src/component/dataZoom/DataZoomView.ts — keep in sync with upstream
/*
* Licensed to the Apache Software Foundation (ASF) under one
* or more contributor license agreements.  See the NOTICE file
* distributed with this work for additional information
* regarding copyright ownership.  The ASF licenses this file
* to you under the Apache License, Version 2.0 (the
* "License"); you may not use this file except in compliance
* with the License.  You may obtain a copy of the License at
*
*   http://www.apache.org/licenses/LICENSE-2.0
*
* Unless required by applicable law or agreed to in writing,
* software distributed under the License is distributed on an
* "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
* KIND, either express or implied.  See the License for the
* specific language governing permissions and limitations
* under the License.
*/

import ZRenderKit

// upstream imports:
//   import ComponentView from '../../view/Component';   -> `ComponentView`
//   import DataZoomModel from './DataZoomModel';        -> `DataZoomModel` (sibling)
//   import GlobalModel from '../../model/Global';       -> `GlobalModel`
//   import ExtensionAPI from '../../core/ExtensionAPI'; -> `ExtensionAPI`

// class DataZoomView extends ComponentView
// SliderZoomView does not extend this class but has its own copy of the three fields.
open class DataZoomView: ComponentView {

    // static type = 'dataZoom';
    // type = DataZoomView.type;
    open class var type: String { return "dataZoom" }

    // note (ownership): the models belong to the chart, which also owns this view.
    public weak var dataZoomModel: DataZoomModel?
    public weak var ecModel: GlobalModel?
    public weak var api: ExtensionAPI?

    open override func render(
        _ dataZoomModel: ComponentModel, _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload
    ) {
        self.dataZoomModel = dataZoomModel as? DataZoomModel
        self.ecModel = ecModel
        self.api = api
    }

}

// export default DataZoomView; -> `open class DataZoomView` above.
