'use strict';

const frames = (...times) => times.map(ms => ['frame', ms]);
const still = (...options) => ({
    steps: options.flatMap((option, i) => [['setOption', i ? option : {animation: false, ...option}], ['frame', 16]])
});
const animated = (...options) => ({
    steps: options.flatMap(option => [['setOption', option], ...frames(16, 150, 200, 1500)])
});
const graphic = (...elements) => ({graphic: elements});
const mouse = (names, ...points) => points.flatMap(([x, y]) => [...names.map(name => ['mouse', name, x, y]), ['frame', 16]]);
const click = ['mousemove', 'mousedown', 'mouseup', 'click'];

const rect = more => ({type: 'rect', shape: {width: 60, height: 40}, style: {fill: 'teal'}, ...more});
const circle = more => ({type: 'circle', shape: {r: 20}, style: {fill: 'steelblue'}, ...more});
const text = more => ({type: 'text', style: {text: 'text', fill: '#333'}, ...more});
const locations = [
    {left: 10, top: 20}, {right: 10, bottom: 20}, {left: 'center', top: 'middle'}, {left: '10%', top: '30%'}, {right: '20%', bottom: '10%'},
    {left: 'left', top: 'top'}, {left: 'right', top: 'bottom'}, {left: 'auto', top: 5}, {right: 'center'}, {bottom: 'middle'}, {left: 30, right: 40}
];

/** One element of each type */
const shapes = [
    {type: 'circle', shape: {cx: 50, cy: 50, r: 20}, style: {fill: 'red', stroke: 'blue', lineWidth: 3}},
    {type: 'ellipse', shape: {cx: 120, cy: 50, rx: 20, ry: 10}, style: {fill: 'green'}},
    {type: 'sector', shape: {cx: 180, cy: 50, r0: 5, r: 25, startAngle: 1, endAngle: 5}, style: {fill: 'orange'}},
    {type: 'ring', shape: {cx: 240, cy: 50, r0: 15, r: 20}, style: {fill: 'purple', opacity: 0.5}},
    {type: 'polygon', shape: {points: [[300, 50], [320, 55], [305, 75]], smooth: 0.3}, style: {fill: 'cyan'}},
    {type: 'polyline', shape: {points: [[350, 50], [370, 55], [355, 75]]}, style: {stroke: 'brown', fill: 'none'}},
    {type: 'rect', shape: {x: 400, y: 50, width: 30, height: 20, r: [5, 0]}, style: {fill: 'pink', shadowBlur: 5, shadowColor: '#333'}},
    {type: 'line', shape: {x1: 450, y1: 50, x2: 480, y2: 30, percent: 0.5}, style: {lineWidth: 4, lineDash: [4, 2]}},
    {type: 'bezierCurve', shape: {x1: 500, y1: 50, x2: 530, y2: 50, cpx1: 510, cpy1: 20}, style: {stroke: 'red'}},
    {type: 'arc', shape: {cx: 570, cy: 50, r: 18, startAngle: 0, endAngle: 2}, style: {stroke: 'navy', fill: 'transparent'}},
    {type: 'text', x: 50, y: 150, style: {text: 'text\nof two', fill: 'red', align: 'center', fontSize: 16}, rotation: 0.3},
    {type: 'image', style: {image: 'a.png', x: 100, y: 150, width: 30, height: 20, opacity: 0.7}},
    {type: 'group', x: 200, y: 150, scaleX: 1.5, children: [
        {type: 'circle', shape: {r: 10}},
        {type: 'group', rotation: 0.5, originX: 10, children: [{type: 'rect', shape: {width: 20, height: 8}, style: {fill: 'red'}}]}
    ]}
];

/** The page of the tests of upstream for `left`, `right`, `top` and `bottom` in groups */
const container = [
    {id: 'img', type: 'image', right: 20, top: 'center', style: {image: 'logo.png', width: 50, height: 50, opacity: 0.5}},
    {id: 'uriimg', type: 'image', origin: [20, 20], left: 10, top: 10, style: {image: 'uri.png', width: 80, height: 80, opacity: 0.5}},
    {type: 'text', bottom: 0, right: 0, rotation: Math.PI / 4, style: {font: '24px Arial', text: 'the lower right'}, z: 100},
    {type: 'text', bottom: 0, left: 'center', style: {font: '18px sans-serif', text: 'below\nmore lines\nand the third'}, z: 100},
    {type: 'group', id: 'ggggg', right: 0, top: 0, bounding: 'raw', children: [
        {type: 'rect', left: 'center', top: 'middle', shape: {width: 80, height: 60}, style: {fill: 'green'}, z: 99},
        {type: 'text', left: 'center', top: 'middle', style: {font: '14px Arial', text: 'center\nof the text\noutside'}, z: 100}
    ]},
    {type: 'group', id: 'gr', width: 230, height: 110, position: [70, 90], children: [
        {type: 'rect', shape: {width: 230, height: 80}, style: {stroke: 'red', fill: 'transparent', lineWidth: 2}, z: 100},
        {type: 'rect', shape: {width: 60, height: 110}, style: {stroke: 'red', fill: 'transparent', lineWidth: 2}, z: 100},
        {id: 'grouptext', type: 'text', bottom: 0, right: 0, rotation: 0.5, style: {font: '14px Arial', text: 'the lower right of the group'}, z: 100}
    ]},
    {type: 'group', id: 'bl', width: '100%', height: '100%', children: [
        {type: 'rect', right: 0, bottom: 0, shape: {width: 200, height: 100}, style: {stroke: 'blue', fill: 'blue', lineWidth: 2}},
        {type: 'rect', position: [10, 20], shape: {width: 50, height: 150}, style: {stroke: 'blue', fill: 'blue', lineWidth: 2}},
        {type: 'group', width: '50%', height: '50%', children: [
            {type: 'rect', shape: {width: 100, height: 100}, style: {stroke: 'blue', fill: 'blue', lineWidth: 2}, right: 0, bottom: 0}
        ]}
    ]},
    {type: 'rect', shape: {width: 100, height: 100}, style: {stroke: 'orange', fill: 'transparent', lineWidth: 2}, right: '50%', bottom: '50%'}
];

const line = {xAxis: {type: 'category', data: ['a', 'b', 'c', 'd']}, yAxis: {max: 100}, series: [{type: 'line', data: [20, 50, 40, 80]}]};

module.exports = {
    // ------------------------------------------------------------ The forms of the option
    one: still({graphic: circle({left: 10, top: 10})}),
    list: still(graphic(circle({x: 50, y: 60}), rect({x: 100, y: 60}))),
    withElements: still({graphic: {elements: [circle({x: 50, y: 60})]}}),
    listWithElements: still({graphic: [{elements: [circle({x: 50, y: 60})]}, {elements: [rect({x: 90})]}]}),
    empty: still({graphic: []}, {graphic: circle({x: 40, y: 40})}, {graphic: []}, {graphic: {elements: []}}, {graphic: null}),
    withNull: still({graphic: [circle({x: 40, y: 40}), null, rect({x: 100, y: 40, children: null}), {type: 'group', children: [null, circle({x: 200, y: 30})]}]}),
    unlistedChildren: still(graphic({type: 'group', x: 30, y: 30, children: []}, {type: 'group'})),

    // ------------------------------------------------------------ Elements
    shapes: still(graphic(...shapes)),
    shapesAnimated: animated(graphic(...shapes), graphic(...shapes.map(({type}) => ({type, x: 20, y: 40, transition: 'all'})))),
    attributes: still(graphic(
        rect({x: 10, y: 10, z: 5, z2: 3, zlevel: 1, cursor: 'move', silent: true}),
        rect({x: 20, y: 20, z: null, z2: null, zlevel: null, cursor: null, ignore: true}),
        rect({x: 30, y: 30, invisible: true}),
        rect({x: 40, y: 40, rotation: 0.3, originX: 30, originY: 20, scaleX: 2, scaleY: 0.5, skewX: 0.1}),
        rect({position: [50, 150], scale: [2, 1], origin: [10, 10], rotation: 1})
    ), graphic({silent: false}, {ignore: false, z: 4}, {invisible: false, z2: 9}, {scaleX: 1}, {position: [60, 160]})),
    zOfComponent: still({graphic: {z: 50, zlevel: 2, elements: [rect({x: 5}), rect({x: 20, z: 3})]}, ...line}),
    styles: still(graphic(
        rect({x: 10, y: 10, style: {fill: {type: 'linear', x: 0, y: 0, x2: 1, y2: 0, colorStops: [{offset: 0, color: 'red'}, {offset: 1, color: 'blue'}]}}}),
        rect({x: 90, y: 10, style: {stroke: 'red', lineWidth: 5, lineDash: 'dashed', lineJoin: 'round', opacity: 0.4, blend: 'lighter'}}),
        rect({x: 170, y: 10, style: undefined}),
        text({x: 10, y: 100, style: {text: 'a {b|rich} text', rich: {b: {color: 'red', fontSize: 20, backgroundColor: 'yellow', padding: 4}}, backgroundColor: '#eee', padding: [5, 10], borderColor: 'red', borderWidth: 1, borderRadius: 4}}),
        text({x: 10, y: 160, style: {text: 'a long text that is truncated', width: 80, overflow: 'truncate', ellipsis: '…'}}),
        text({x: 10, y: 200, style: {text: 'a long text that is broken', width: 80, overflow: 'break', lineHeight: 22}}),
        text({x: 210, y: 200, style: {text: 0}})
    )),

    // ------------------------------------------------------------ Where elements are
    locations: still(graphic(...locations.map((location, i) => rect({...location, shape: {width: 20 + i * 3, height: 30}})))),
    locationsOfText: still(graphic(...locations.map((location, i) => text({
        ...location, style: {text: 'text ' + i, align: 'center', verticalAlign: 'bottom', textAlign: 'right', fontSize: 10 + i}
    })))),
    locationsRotated: still(graphic(...locations.map(location => rect({...location, rotation: 0.4, scaleX: 1.5, originX: 10})))),
    locationsRaw: still(graphic(
        ...locations.map(location => rect({...location, rotation: 0.4, bounding: 'raw', x: 30, y: 20})),
        {type: 'group', bounding: 'raw', right: 10, bottom: 10, width: 100, height: 50, children: [rect()]}
    )),
    locationsOfShape: still(graphic(...locations.map(location => circle({...location, shape: {cx: 100, cy: 50, r: 10}, x: 4, y: 5})))),
    container: {steps: [
        ['setOption', {animation: false, backgroundColor: '#bba', graphic: container}], ['frame', 16],
        ['resize', 800, 300], ['frame', 16],
        ['setOption', {graphic: [{id: 'img', left: 'center', top: 'middle'}]}], ['frame', 16],
        ['setOption', {graphic: [{id: 'img', rotation: 1}, {id: 'uriimg', rotation: 1}, {id: 'grouptext', rotation: 0}]}], ['frame', 16],
        ['resize', 400, 500], ['frame', 16]
    ]},
    groupSizes: still(graphic(
        {type: 'group', id: 'a', left: 'center', top: 'center', children: [rect({right: 0, bottom: 0}), circle({left: 0, top: 0})]},
        {type: 'group', id: 'b', left: 20, top: 20, width: '50%', height: 100, children: [
            rect({left: 'center', top: 'center'}),
            {type: 'group', id: 'c', width: '50%', height: '50%', right: 0, bottom: 0, children: [circle({right: 0, bottom: 0})]}
        ]}
    ), graphic({id: 'b', width: 300, height: null}), graphic({id: 'c', width: '100%'}), graphic({id: 'a', width: 100, height: 100, left: null, right: 5})),
    changeLocation: still(
        graphic(rect({left: 10, top: 20}), rect({right: 10, bottom: 20}), rect({x: 100, y: 100})),
        graphic({right: 30}, {left: 'center'}, {top: 5}), graphic({left: null, right: null}, {top: 0}, {x: 5, top: 'auto'}),
        graphic({bottom: 0}, {bottom: 5, top: 10}, {y: 7})
    ),
    changeShapeOfLocated: still(
        graphic(rect({right: 10, bottom: 20}), text({left: 'center', bottom: 5})),
        graphic({shape: {width: 200}}, {style: {text: 'a longer text\nof lines', fontSize: 30}})
    ),

    // ------------------------------------------------------------ Changes
    merge: still(
        graphic(circle({id: 'a', x: 50, y: 50}), rect({id: 'b', x: 100, y: 50}), text({name: 'c', x: 200, y: 50})),
        graphic({id: 'b', style: {stroke: 'red'}}, {name: 'c', style: {fontSize: 30}}, {id: 'a', shape: {r: 10}}),
        graphic(circle({id: 'new', x: 300, y: 50}), {x: 5}),
        graphic({id: 'a', $action: 'merge', type: 'circle', style: {fill: 'red'}}, text({name: 'c', x: 250}))
    ),
    replace: still(
        graphic(circle({id: 'a', x: 50, y: 50}), rect({id: 'b', x: 100, y: 50, textContent: {style: {text: 'b'}}, clipPath: circle({shape: {r: 30}})}), circle({x: 300, y: 50})),
        graphic(rect({id: 'a', $action: 'replace', x: 60}), {id: 'b', $action: 'replace', type: 'circle', shape: {r: 40}, x: 120, y: 80, textContent: {style: {text: 'new'}}, clipPath: rect()}),
        graphic({id: 'a', style: {fill: 'red'}}, {id: 'b', style: {fill: 'red'}, clipPath: {shape: {width: 20}}}),
        graphic(circle({id: 'unknown', $action: 'replace', left: 'center'}))
    ),
    remove: still(
        graphic(circle({id: 'a', x: 50, y: 50}), rect({id: 'b', x: 100, y: 50}), circle({id: 'c', x: 200, y: 50})),
        graphic({id: 'b', $action: 'remove'}), graphic({id: 'c', x: 250}),
        graphic(rect({id: 'b', x: 120, y: 80})), graphic({$action: 'remove'}, {$action: 'remove'}, {$action: 'remove'})
    ),
    removeGroup: still(
        graphic({type: 'group', id: 'g', x: 20, y: 30, children: [
            circle({id: 'a', x: 50}), rect({id: 'b', x: 100}), circle({id: 'c', x: 200}), rect({id: 'd', x: 250}),
            {type: 'group', id: 'h', y: 100, children: [circle({id: 'e'}), circle({id: 'f', x: 50}), circle({id: 'i', x: 100})]}
        ]}),
        graphic({id: 'g', $action: 'remove'}),
        graphic({type: 'group', id: 'other', x: 20, y: 30, children: [circle({id: 'z', x: 50, y: 50}), rect({id: 'y', x: 100})]}),
        graphic({id: 'other', $action: 'replace', type: 'group', children: [circle({id: 'x', x: 50, y: 50})]}), graphic({id: 'x', x: 200})
    ),
    children: still(
        graphic({type: 'group', id: 'g', x: 20, y: 30, children: [circle({id: 'a'}), rect({x: 40}), {type: 'group', name: 'h', y: 50, children: [text()]}]}),
        graphic({id: 'g', children: [{id: 'a', style: {fill: 'red'}}, rect({id: 'new', x: 200})]}),
        graphic({id: 'a', x: 30}, circle({id: 'of', parentId: 'g', x: 300})),
        graphic({id: 'g', x: 80, children: [{id: 'of', $action: 'remove'}]})
    ),
    ids: still(graphic(circle({id: 5, x: 50, y: 50}), rect({id: '6', x: 100, y: 50})), graphic({id: '5', x: 80}, {id: 6, y: 100})),
    notMerge: {steps: [
        ['setOption', {animation: false, ...graphic(circle({id: 'a', x: 50, y: 50}), {type: 'group', children: [rect({x: 100, y: 50}), circle({y: 90})]})}], ['frame', 16],
        ['setOption', {animation: false, ...graphic(rect({id: 'a', x: 150, y: 50}))}, {notMerge: true}], ['frame', 16],
        ['setOption', {graphic: circle({id: 'b', x: 50, y: 50})}, {replaceMerge: 'graphic'}], ['frame', 16],
        ['setOption', {}, {replaceMerge: 'graphic'}], ['frame', 16],
        ['setOption', line, {notMerge: true}], ['frame', 16]
    ]},
    withChart: {steps: [
        ['setOption', {...line, ...graphic({type: 'group', left: '15%', top: 20, children: [
            rect({z: 100, left: 'center', top: 'middle', shape: {width: 160, height: 60}}), text({z: 100, left: 'center', top: 'middle', style: {text: 'a\nnote', fill: 'white'}})
        ]})}], ...frames(16, 500, 1500),
        ['setOption', {series: [{data: [30, 20, 60, 10]}]}], ...frames(16, 500), ['resize', 700, 300], ...frames(16, 500)
    ]},

    // ------------------------------------------------------------ Text, clip path and the style of ECharts 4
    textContent: still(
        graphic(rect({x: 50, y: 50, textContent: {style: {text: 'inside'}}, textConfig: {position: 'inside'}}),
            circle({x: 200, y: 50, textContent: {type: 'text', style: {text: 'right', fill: 'red', fontSize: 20}, rotation: 0.2, z2: 5}, textConfig: {position: 'right', distance: 10, offset: [2, 3]}}),
            rect({x: 300, y: 50, textContent: {style: {text: 'default'}}}), rect({x: 400, y: 50})),
        graphic({textContent: {style: {text: 'changed'}}}, {textConfig: {position: 'bottom'}}, {textContent: {style: {fill: 'yellow'}}, style: {fill: 'black'}}, {textContent: {style: {text: 'new'}}, textConfig: {rotation: 1}})
    ),
    clipPath: animated(
        graphic(rect({x: 50, y: 50, clipPath: circle({shape: {cx: 20, cy: 20, r: 15}})}), {type: 'group', x: 200, y: 50, children: [rect(), circle()],
            clipPath: {type: 'rect', shape: {width: 30, height: 30}, enterFrom: {scaleX: 0}, transition: 'shape'}}, rect({x: 300, y: 50})),
        graphic({clipPath: {type: 'circle', shape: {r: 30}}}, {clipPath: {shape: {width: 60}}}, {clipPath: circle({shape: {r: 10}, shapeTransition: 'r'})}),
        graphic({clipPath: rect()}, {x: 220}, {clipPath: {style: {}, x: 9, transition: ['x', 'shape'], shape: {r: 50}}})
    ),
    clipPathKeyframes: animated(graphic(rect({x: 50, y: 50, shape: {width: 200, height: 100}, clipPath: {type: 'rect', shape: {height: 100, width: 200}, keyframeAnimation: {
        duration: 1000, loop: true, keyframes: [{percent: 0, shape: {width: 0}}, {percent: 1, shape: {width: 200}}]
    }}}))),
    styleOfEC4: still(
        graphic(
            rect({x: 50, y: 50, style: {fill: 'orange', text: 'text', textFill: 'red', textPosition: 'top'}}),
            rect({x: 150, y: 50, style: {fill: 'orange', text: 'in', textStroke: 'blue', textStrokeWidth: 2, textDistance: 4, textRotation: 0.2, textAlign: 'left', textVerticalAlign: 'top', textOffset: [3, 4], fontSize: 18}}),
            rect({x: 250, y: 50, style: {text: 'rich {a|a}', rich: {a: {textFill: 'red', textPadding: 5, textBackgroundColor: 'yellow'}}, textLineHeight: 30}}),
            rect({x: 350, y: 50, style: {text: 'not converted', legacy: false}}),
            rect({x: 450, y: 50, style: {text: 'own', fill: 'red'}, textConfig: {position: 'bottom'}}),
            text({x: 50, y: 150, style: {text: 'text', textFill: 'red', textStroke: 'blue', textStrokeWidth: 1, textAlign: 'center', textVerticalAlign: 'middle', textFont: '20px serif'}}),
            text({left: 100, top: 150, style: {text: 'located', textAlign: 'right', textVerticalAlign: 'bottom', fill: 'green'}}),
            {type: 'image', x: 250, y: 150, style: {image: 'a.png', width: 50, height: 40, text: 'image', textFill: 'black', textPosition: 'bottom'}}
        ),
        graphic({style: {text: 'changed'}}, {style: {textFill: 'green'}}, {style: {fill: 'blue'}}, {}, {style: {text: 'b'}}, {style: {textFill: 'orange'}}, {style: {text: 'and more'}}, {style: {text: null}})
    ),

    // ------------------------------------------------------------ Animations
    transition: animated(
        {...graphic(rect({id: 'a', x: 50, y: 50, transition: ['x', 'shape']}), rect({id: 'b', x: 50, y: 150, transition: 'all'}), rect({id: 'c', x: 50, y: 250}),
            circle({id: 'd', x: 300, y: 50, style: {fill: 'red', transition: ['fill', 'opacity']}, shape: {r: 10, transition: 'r'}}))},
        graphic({id: 'a', x: 150, y: 80, shape: {width: 90}, style: {fill: 'red'}}, {id: 'b', x: 150, y: 180, shape: {width: 90}, style: {fill: 'red'}, rotation: 1}, {id: 'c', x: 150, y: 280},
            {id: 'd', y: 80, shape: {r: 40}, style: {fill: 'blue', opacity: 0.5}}),
        graphic({id: 'a', transition: null, x: 50}, {id: 'b', transition: 'y', x: 50, y: 50}, {id: 'c', transition: ['style', 'x'], x: 100, style: {fill: 'green', lineWidth: 4}})
    ),
    transitionOfLocation: {steps: [
        ['setOption', graphic(rect({id: 'a', left: 50, top: 50, transition: 'x'}), rect({id: 'b', right: 50, bottom: 50, transition: 'all'}), rect({id: 'c', left: 'center'}),
            {type: 'group', id: 'd', left: 'center', top: 'center', width: 100, height: 100, transition: ['x', 'y'], children: [circle({right: 0, transition: ['x']}), rect({bottom: 0})]})],
        ...frames(16, 300, 1000),
        ['setOption', graphic({id: 'a', left: 150, top: 80}, {id: 'b', right: 150, bottom: 80}, {id: 'c', left: 9}, {id: 'd', left: 0, top: 10})], ...frames(16, 300, 1000),
        ['resize', 800, 500], ...frames(16, 300, 1000)
    ]},
    enter: animated(
        graphic(
            rect({x: 50, y: 50, enterFrom: {x: 0, rotation: 1}}), rect({x: 150, y: 50, enterFrom: {style: {opacity: 0}, shape: {width: 0}}}),
            rect({x: 250, y: 50, style: {fill: 'red', enterFrom: {opacity: 0}}, shape: {width: 50, height: 40, enterFrom: {width: 0}}, enterAnimation: {duration: 300, delay: 100, easing: 'linear'}}),
            {type: 'group', left: 350, top: 50, enterFrom: {scaleX: 0}, children: [circle({enterFrom: {style: {fill: 'red'}}})]},
            rect({left: 'center', top: 'center', enterFrom: {x: 0, y: 0}})
        ),
        graphic(rect({id: 'late', x: 50, y: 200, enterFrom: {x: 300}, extra: {a: 1, enterFrom: {a: 0}}}))
    ),
    leave: animated(
        graphic(rect({id: 'a', x: 50, y: 50, leaveTo: {x: 300, style: {opacity: 0}}}), rect({id: 'b', x: 50, y: 100}),
            circle({id: 'c', x: 50, y: 200, style: {fill: 'red', leaveTo: {opacity: 0}}, shape: {r: 30, leaveTo: {r: 0}}, updateAnimation: {duration: 200}}),
            {type: 'group', id: 'g', x: 200, y: 200, leaveTo: {y: 300}, children: [circle({id: 'd', leaveTo: {x: 100}}), rect({id: 'e'}), circle({id: 'f', x: 50})]}),
        graphic({id: 'a', $action: 'remove'}, {id: 'b', $action: 'remove', leaveTo: {x: 200}}, {id: 'c', $action: 'remove', updateAnimation: {duration: 800, easing: 'linear'}}, {id: 'g', $action: 'remove'}),
        graphic(rect({id: 'a', x: 100, y: 50}), rect({id: 'b', $action: 'replace', x: 100, y: 100}))
    ),
    replaceAnimated: animated(
        graphic(rect({id: 'a', x: 50, y: 50, leaveTo: {x: 300}, transition: 'all'})),
        graphic(circle({id: 'a', $action: 'replace', x: 50, y: 50, enterFrom: {x: 0}})), graphic({id: 'a', x: 200, transition: 'x'})
    ),
    clearAnimated: {steps: [
        ['setOption', graphic(rect({id: 'a', x: 50, y: 50, leaveTo: {x: 300}}), circle({x: 50, y: 150}))], ...frames(16, 500),
        ['setOption', graphic(rect({id: 'a', x: 50, y: 100, enterFrom: {x: 0}})), {notMerge: true}], ...frames(16, 150, 300, 1000)
    ]},
    animationOptions: animated(
        {animationDuration: 400, animationEasing: 'linear', animationDurationUpdate: 200, graphic: {animationDelay: 50, animationEasingUpdate: 'quadraticIn', elements: [
            rect({x: 50, y: 50, enterFrom: {x: 0}, transition: 'x'}), rect({x: 50, y: 100, enterFrom: {x: 0}, transition: 'x', updateAnimation: {duration: 1000, delay: 100}})]}},
        graphic({x: 200}, {x: 200})
    ),
    noAnimation: animated({graphic: {animation: false, elements: [rect({x: 50, y: 50, enterFrom: {x: 0}, transition: 'x', keyframeAnimation: {duration: 500, keyframes: [{percent: 1, x: 90}]}})]}}, graphic({x: 200})),
    keyframes: animated(
        graphic(
            {type: 'group', left: 'center', top: 'center', children: [0, 1, 2].map(val => ({
                type: 'rect', x: val * 20, shape: {x: 0, y: -40, width: 10, height: 80}, style: {fill: '#5470c6'},
                keyframeAnimation: {duration: 1000, delay: val * 200, loop: true, keyframes: [{percent: 0.5, scaleY: 0.3, easing: 'cubicIn'}, {percent: 1, scaleY: 1, easing: 'cubicOut'}]}
            }))},
            text({left: 'center', top: 20, style: {text: 'Apache ECharts', fontSize: 40, fontWeight: 'bold', lineDash: [0, 200], lineDashOffset: 0, fill: 'transparent', stroke: '#000', lineWidth: 1},
                keyframeAnimation: {duration: 1500, keyframes: [{percent: 0.7, style: {fill: 'transparent', lineDashOffset: 200, lineDash: [200, 0]}}, {percent: 0.8, style: {fill: 'transparent'}}, {percent: 1, style: {fill: 'black'}}]}}),
            circle({id: 'c', x: 50, y: 50, keyframeAnimation: [{duration: 600, keyframes: [{percent: 1, x: 100}]}, {duration: 300, easing: 'linear', keyframes: [{percent: 0, shape: {r: 0}}, {percent: 1, shape: {r: 40}}]}]})
        ),
        graphic({id: 'c', style: {fill: 'red'}}), graphic({id: 'c', keyframeAnimation: {duration: 500, keyframes: [{percent: 1, y: 100}]}})
    ),
    during: animated(
        graphic({type: 'rect', x: 50, y: 50, shape: {width: 100, height: 20}, style: {fill: 'red'}, enterFrom: {extra: {t: 0}}, extra: {t: 1}, transition: 'all',
            during(api) {
                api.setShape('width', 100 * api.getExtra('t') + 1);
            }}),
        graphic({extra: {t: 2}})
    ),

    // ------------------------------------------------------------ Events
    events: {steps: [
        ['setOption', {animation: false, tooltip: {}, ...graphic(
            rect({x: 50, y: 50, name: 'first', info: {any: 1}}), circle({x: 200, y: 70, id: 'second', silent: true}), {type: 'group', name: 'group', info: 'of group', x: 300, y: 50, children: [rect({name: 'child'}), rect({x: 100, info: 7})]},
            rect({x: 50, y: 200, name: 'tip', tooltip: {formatter: 'the {b}', trigger: 'item'}}), rect({x: 200, y: 200, name: 'string', tooltip: 'as string {b}'}),
            rect({x: 350, y: 200, name: 'none', tooltip: {show: false}, textContent: {style: {text: 'a text'}}})
        )}], ['frame', 16],
        ...mouse(click, [60, 60], [200, 70], [310, 60], [410, 60], [60, 210], [210, 210], [360, 210], [380, 220], [5, 5]),
        ['setOption', graphic({info: {any: 2}}, {silent: false}, {name: 'renamed'})], ...mouse(click, [60, 60], [200, 70], [310, 60], [410, 60])
    ]},
    handlers: {
        script(run) {
            const colors = ['red', 'green', 'blue'];
            let count = 0;
            run.setOption({animation: false, ...graphic(
                rect({id: 'a', name: 'button', x: 50, y: 50,
                    onclick() {
                        run.setOption({graphic: {id: 'a', style: {fill: colors[count++ % 3]}}});
                    },
                    onmouseover() {
                        run.setOption({graphic: {id: 'a', x: this.x + 10}});
                    },
                    onmouseout: event => event.offsetX > 100
                }),
                {type: 'group', id: 'g', x: 200, y: 50, onclick: () => true, onmousedown() {}, children: [rect({id: 'b', name: 'child', ondblclick() {}, onmousewheel() {}, onclick: 'no function'})]}
            )});
            const mouse = (name, x, y, more) => {
                run.mouse(name, x, y, more);
                run.frame(16);
            };
            for (const [x, y] of [[60, 60], [70, 70], [210, 60], [400, 300]]) {
                ['mousemove', 'mousedown', 'mouseup', 'click'].forEach(name => mouse(name, x, y));
            }
            mouse('dblclick', 210, 60);
            mouse('mousewheel', 210, 60, {zrDelta: 1});
            run.setOption({graphic: [{id: 'a', onclick: null}, {id: 'b', onclick: () => {}}]});
            for (const [x, y] of [[80, 60], [210, 60]]) {
                ['mousemove', 'mousedown', 'mouseup', 'click'].forEach(name => mouse(name, x, y));
            }
        }
    },
    draggable: {
        script(run) {
            const data = [[15, 0], [30, 50], [56, 20], [65, 80]];
            run.setOption({animation: false, xAxis: {min: 0, max: 100}, yAxis: {min: 0, max: 100}, grid: {left: 50, right: 50, top: 50, bottom: 50, containLabel: false, outerBoundsMode: 'none'},
                series: [{id: 'a', type: 'line', smooth: true, symbolSize: 20, data}]});
            const position = ([x, y]) => [50 + x * 5, 350 - y * 3];
            run.setOption({graphic: data.map((item, dataIndex) => ({
                type: 'circle', id: 'p' + dataIndex, position: position(item), shape: {cx: 0, cy: 0, r: 10}, invisible: true, draggable: true, z: 100,
                ondrag() {
                    data[dataIndex] = [(this.x - 50) / 5, (350 - this.y) / 3];
                    run.setOption({series: [{id: 'a', data}]});
                },
                ondragstart() {}, ondragend() {},
                onmousemove() {
                    run.dispatchAction({type: 'showTip', seriesIndex: 0, dataIndex});
                },
                onmouseout() {
                    run.dispatchAction({type: 'hideTip'});
                }
            }))});
            run.frame(16);
            for (const [name, x, y] of [['mousemove', 200, 200], ['mousedown', 200, 200], ['mousemove', 220, 180], ['mousemove', 240, 150], ['mouseup', 240, 150], ['mousemove', 300, 150], ['mousemove', 375, 110]]) {
                run.mouse(name, x, y);
                run.frame(16);
            }
        }
    },
    draggableDirections: {steps: [
        ['setOption', {animation: false, ...graphic(
            rect({x: 50, y: 50, draggable: 'horizontal'}), rect({x: 50, y: 150, draggable: 'vertical'}), {type: 'group', x: 50, y: 250, draggable: true, children: [rect(), circle({x: 100})]}, rect({left: 300, top: 50, draggable: true}), rect({x: 300, y: 200, draggable: false})
        )}], ['frame', 16],
        ...[[60, 60], [60, 160], [60, 260], [310, 60], [310, 210]].flatMap(([x, y]) => [
            ['mouse', 'mousemove', x, y], ['mouse', 'mousedown', x, y], ['mouse', 'mousemove', x + 20, y + 30], ['frame', 16], ['mouse', 'mouseup', x + 20, y + 30]
        ]),
        ['setOption', graphic({style: {fill: 'red'}})], ['frame', 16], ['resize', 500, 300], ['frame', 16]
    ]},
    saveAsImage: {steps: [
        ['setOption', {animation: false, toolbox: {feature: {saveAsImage: {}, restore: {}}}, ...graphic(rect({x: 50, y: 50}))}], ['frame', 16],
        ['setOption', graphic({x: 100})], ['frame', 16], ['dispatchAction', {type: 'restore'}], ['frame', 16]
    ]}
};
