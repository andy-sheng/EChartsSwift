'use strict';

const {
    box, feature, collection, toy, svg, registerMap: map, mouse, click, act, convert, places: {A, B, C, nowhere},
    placesOfSVG: {seat, seat2, wing, wing2, round, path, word, line}, onLeft, onRight, leftA, rightA, rightC
} = require('../maps');

/** A region without anything to draw is at (0, 0). */
const withPoint = collection(...toy.features, feature('P', 'Point', [115, 38]));

/** The encoding of the maps that came with old versions of ECharts */
function compress(map, scale) {
    const encode = (points, offset) => {
        let last = offset;
        return points.map(point => {
            const at = point.map(value => Math.round(value * (scale || 1024)));
            const text = at.map((value, i) => {
                const delta = value - last[i];
                return String.fromCharCode(((delta << 1) ^ (delta >> 31)) + 64);
            }).join('');
            last = at;
            return text;
        }).join('');
    };
    const offsetOf = ring => ring[0].map(value => Math.round(value * (scale || 1024)));
    const rings = coordinates => coordinates.map(ring => encode(ring, offsetOf(ring)));
    const features = map.features.filter(one => one.geometry && one.geometry.coordinates.length).map((one, i) => {
        const {type, coordinates} = one.geometry;
        // One that has been added by hand
        if (type === 'Point' || i === 2) {
            return one;
        }
        const geometry = type === 'LineString' ? {encodeOffsets: offsetOf(coordinates), coordinates: encode(coordinates, offsetOf(coordinates))}
            : type === 'MultiPolygon' ? {encodeOffsets: coordinates.map(polygon => polygon.map(offsetOf)), coordinates: coordinates.map(rings)}
            : {encodeOffsets: coordinates.map(offsetOf), coordinates: rings(coordinates)};
        return {...one, geometry: {type, ...geometry}};
    });
    return {type: 'FeatureCollection', UTF8Encoding: true, ...(scale && {UTF8Scale: scale}), features};
}

const styledMap = collection(
    feature('A', 'Polygon', [box(0, 0, 10, 10)], {echartsStyle: {itemStyle: {areaColor: '#fc0', borderColor: 'red'}, label: {show: true, color: 'blue'}}}),
    feature('B', 'Polygon', [box(12, 0, 10, 10)], {other: 'Bee', echartsStyle: {itemStyle: {areaColor: '#0cf', opacity: 0.5}}}),
    feature(undefined, 'Polygon', [box(0, 12, 22, 4)], {other: 'Cee'})
);

const china = collection(
    feature('台湾', 'Polygon', [box(120, 22, 2, 3)]), feature('广东', 'Polygon', [box(110, 21, 6, 4)]),
    feature('香港', 'Polygon', [box(114, 22, 0.5, 0.4)], {cp: [114.2, 22.3]}), feature('澳门', 'Polygon', [box(113, 22, 0.3, 0.3)]),
    feature('天津', 'Polygon', [box(117, 38, 1, 2)]), feature('北京', 'Polygon', [box(115, 39, 2, 2)])
);

const show = {show: true};
const geo = option => ({map: 'toy', roam: true, ...option});
const setup = [map('toy', toy)];
const still = (option, ...more) => ({steps: [...setup, ['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
const onSVG = (option, ...more) => ({steps: [map('svg', {svg}), ['setOption', {animation: false, ...option}], ['frame', 16], ...more]});
/** The first animation, and then the ones to the other options */
const animated = (...options) => ({
    steps: [...setup, ...options.flatMap(option => [['setOption', option], ...[16, 300, 1500].map(ms => ['frame', ms])])]
});

module.exports = ({native}) => {
    const mercator = {
        project: native('mercatorProject', ([lng, lat]) =>
            Math.abs(lat) <= 80 ? [lng / 180 * Math.PI, -Math.log(Math.tan((90 + lat) * Math.PI / 360))] : null),
        unproject: native('mercatorUnproject', ([x, y]) => [x * 180 / Math.PI, 2 * 180 / Math.PI * Math.atan(Math.exp(-y)) - 90])
    };
    /** It leaves out what is not on the map, and cuts lines at the meridian 105. */
    const stream = native('cutStream', out => {
        let last = null;
        return {
            polygonStart: () => out.polygonStart(),
            polygonEnd: () => out.polygonEnd(),
            lineStart: () => {
                last = null;
                out.lineStart();
            },
            lineEnd: () => out.lineEnd(),
            point: (lng, lat) => {
                if (last !== null && last < 105 !== lng < 105) {
                    out.lineEnd();
                    out.lineStart();
                }
                last = lng;
                const point = mercator.project([lng, lat]) || [NaN, NaN];
                out.point(point[0], point[1]);
            }
        };
    });

    return {
        geoBasic: animated({geo: geo()}),
        geoLabels: still({geo: geo({label: show, itemStyle: {areaColor: '#eee', borderColor: '#111', borderWidth: 2}})}),
        geoStyles: still({geo: geo({
            label: {show: true, formatter: '<{a}>', color: '#a00', fontSize: 10, distance: 3}, silent: true, z: 5, zlevel: 1,
            itemStyle: {color: '#cde', borderColor: 'red', borderType: 'dashed', shadowBlur: 5, shadowColor: 'rgba(0,0,0,0.4)', opacity: 0.9},
            regions: [
                {name: 'A', itemStyle: {areaColor: 'orange', borderWidth: 4}, label: {show: false}},
                {name: 'B', label: {formatter: ({name, status}) => name + status, position: 'top', offset: [4, 5], rotate: 30}},
                {name: 'River', itemStyle: {borderColor: 'blue', borderWidth: 3}}, {name: 'Roads', itemStyle: {color: 'green', borderColor: null}},
                {name: 'C', itemStyle: {areaColor: null, color: 'purple'}}, {name: 'unknown', label: show}
            ]
        })}),
        geoNoLineStroke: still({geo: geo({itemStyle: {borderColor: '', areaColor: '#caf'}, regions: [{name: 'River', emphasis: {itemStyle: {borderColor: 'red'}}}]})},
            ...act({type: 'highlight', geoIndex: 0, name: 'River'}), ...act({type: 'highlight', geoIndex: 0, name: 'Roads'})),
        geoCompressed: {steps: [map('packed', compress(withPoint)), map('coarse', compress(toy, 100)),
            ['setOption', {animation: false, geo: [geo({map: 'packed', ...onLeft, label: show}), geo({map: 'coarse', ...onRight})]}], ['frame', 16]]},
        geoPoint: {steps: [map('point', withPoint), ['setOption', {animation: false, geo: geo({map: 'point', label: show})}], ['frame', 16], ...convert('geo', 'P'), ['frame', 16]]},
        geoAsText: {steps: [map('text', JSON.stringify(toy)), map('object', {geoJSON: JSON.stringify(toy)}), map('old', {geoJson: toy}),
            ['setOption', {animation: false, geo: ['text', 'object', 'old'].map((name, i) => geo({map: name, left: i * 200, width: 180}))}], ['frame', 16]]},
        geoSpecialAreas: {steps: [
            map('given', toy, {A: {left: 120, top: 34, width: 6}, B: {left: 90, top: 10, height: 5}, River: {left: 95, top: 40, width: 20, height: 3}}),
            map('within', {geoJSON: toy, specialAreas: {C: {left: 130, top: 20, width: 4, height: 4}}}),
            ['setOption', {animation: false, geo: [geo({map: 'given', ...onLeft, label: show}), geo({map: 'within', ...onRight, label: show})]}], ['frame', 16]
        ]},
        geoChina: {steps: [map('china', china), ['setOption', {animation: false, geo: geo({map: 'china', label: show})}], ['frame', 16],
            ...convert('geo', '台湾', '南海诸岛', '香港', '天津'), ['frame', 16]]},
        geoChinaWithIslands: {steps: [map('china', collection(...china.features, feature('南海诸岛', 'Polygon', [box(110, 10, 5, 5)]))),
            ['setOption', {animation: false, geo: geo({map: 'china', label: show})}], ['frame', 16]]},
        geoEchartsStyle: {steps: [map('styled', styledMap),
            ['setOption', {animation: false, geo: [geo({map: 'styled', ...onLeft, regions: [{name: 'A', itemStyle: {borderColor: 'green'}}]}), geo({
                map: 'styled', ...onRight, nameProperty: 'other', label: show, nameMap: {Bee: 'Honey'}, regions: [{name: 'Honey', itemStyle: {areaColor: 'pink'}}, {name: 'Cee', selected: true}], selectedMode: 'single'
            })]}], ['frame', 16], ...convert({geoIndex: 1}, 'Honey', 'Bee', 'Cee'), ['frame', 16]]},
        geoLayoutBox: still({geo: [
            geo({left: 10, top: 10, width: 200}), geo({right: 10, top: '10%', height: 100}), geo({left: 10, bottom: 10, width: 250, height: 100}),
            geo({right: 20, bottom: 20, width: 200, height: 150, aspectScale: 1.5})
        ]}),
        geoLayoutCenter: still({geo: [
            geo({layoutCenter: ['25%', '30%'], layoutSize: '50%'}), geo({layoutCenter: [450, 100], layoutSize: 180, aspectScale: 0.2}),
            geo({layoutCenter: ['wrong', 3], layoutSize: 100, left: 300, top: 220, width: 200})
        ]}),
        geoPreserveAspect: still({geo: [
            geo({left: 10, top: 10, width: 280, height: 100, preserveAspect: true}), geo({left: 300, top: 10, width: 100, height: 180, preserveAspect: 'cover', clip: true}),
            geo({left: 10, top: 220, width: 280, height: 100, preserveAspect: 'contain', preserveAspectAlign: 'right'}),
            geo({left: 450, top: 200, width: 100, height: 180, preserveAspect: 'contain', preserveAspectVerticalAlign: 'top'})
        ]}),
        geoBoundingCoords: still({geo: [
            geo({boundingCoords: [[100, 30], [110, 20]], ...onLeft}), geo({boundingCoords: [[100, 'x'], [110, 20]], ...onRight, bottom: '55%'}),
            geo({boundingCoords: [[95, 40], [112, 25]], ...onRight, top: '55%', projection: mercator})
        ]}, ...convert({geoIndex: 2}, [100, 30], 'A'), ['frame', 16]),
        geoCenterZoom: still({geo: [
            geo({center: [104, 24], zoom: 2, ...onLeft, bottom: '55%'}), geo({center: ['50%', '50%'], zoom: 0.5, ...onRight, bottom: '55%'}),
            geo({center: ['0%', '100%'], zoom: 3, scaleLimit: {max: 2}, ...onLeft, top: '55%', clip: true}), geo({zoom: 0.1, scaleLimit: {min: 0.5}, ...onRight, top: '55%'})
        ]}, ...convert({geoIndex: 0}, [104, 24], 'C'), ...convert({geoIndex: 2}, 'C'), ['convert', 'containPixel', 'geo', [150, 100]], ['convert', 'containPixel', {geoIndex: 3}, [5, 5]], ['frame', 16]),
        geoProjection: still({geo: geo({projection: mercator, label: show, center: [1.9, -0.5], zoom: 1.3})}, ...convert('geo', [105, 24], [105, 85], 'C', 'nobody'), ['frame', 16]),
        geoProjectionStream: still({geo: geo({projection: {...mercator, stream}, label: show})}, ...convert('geo', [105, 24]), ['frame', 16]),
        geoProjectionIncomplete: still({geo: geo({projection: {project: mercator.project}, label: show})}),
        geoHidden: animated({geo: geo({show: false})}, {geo: {show: true}}, {geo: {show: false}}),
        geoUpdate: animated(
            {geo: geo({label: show})}, {geo: {center: [110, 30], zoom: 2, itemStyle: {areaColor: 'red'}, regions: [{name: 'A', selected: true}]}},
            {geo: {left: 10, width: 100, regions: []}}, {geo: {map: 'toy', roam: false, center: null, zoom: 1, label: {show: false}}}
        ),
        geoOtherMap: {steps: [map('toy', toy), map('styled', styledMap), map('svg', {svg}), ...['toy', 'styled', 'svg', 'toy', 'svg'].flatMap(name => [
            ['setOption', {geo: {map: name, label: show}}], ['frame', 16], ['frame', 500]
        ])]},
        geoRegisterAgain: {steps: [map('toy', toy), ['setOption', {geo: geo({map: 'toy'})}], ['frame', 16], map('toy', styledMap), ['setOption', {geo: {label: show}}], ['frame', 16], ['frame', 1500]]},
        geoReplace: {steps: [...setup, ['setOption', {geo: [geo({id: 'one', ...onLeft}), geo({id: 'two', ...onRight})]}], ['frame', 16],
            ['setOption', {geo: [{id: 'two', label: show}]}, {replaceMerge: ['geo']}], ['frame', 16], ['setOption', {title: {}}, {notMerge: true}], ['frame', 16]]},
        geoResize: still({geo: geo({label: show, center: ['30%', '40%'], zoom: 1.5})}, ['resize', 400, 500], ['frame', 16]),
        geoDark: {...still({geo: geo({label: show})}, ['setTheme', 'light'], ['frame', 16]), theme: 'dark'},
        geoHover: still({geo: geo({label: show, emphasis: {itemStyle: {borderWidth: 3}}})}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...nowhere), ...mouse('mousemove', ...C), ...mouse('mouseout', 700, 5)),
        geoHoverAnimated: {steps: [...setup, ['setOption', {geo: geo({label: show, stateAnimation: {duration: 200}})}], ['frame', 1500], ['mouse', 'mousemove', ...A], ['frame', 100], ['frame', 200],
            ['mouse', 'mousemove', ...B], ['frame', 100], ['frame', 200]]},
        ...Object.fromEntries(['self', 'none', undefined].map(focus => [`geoFocus${focus}`, still({geo: geo({
            label: show, emphasis: {focus}, blur: {itemStyle: {opacity: 0.2, areaColor: 'gray'}, label: {color: 'red'}},
            regions: [{name: 'C', emphasis: {focus: 'self', blurScope: 'global'}}, {name: 'River', emphasis: {disabled: true}}]
        })}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...C), ...mouse('mousemove', ...nowhere))])),
        geoSilentRegion: still({geo: geo({selectedMode: true, regions: [{name: 'A', silent: true}, {name: 'B', silent: false}]})}, ...click(...A), ...click(...B), ...click(...C)),
        geoSelectMultiple: still({geo: geo({selectedMode: 'multiple', regions: [{name: 'C', selected: true}], select: {itemStyle: {areaColor: 'lime', borderWidth: 3}, label: {color: 'red'}}})},
            ...click(...A), ...click(...B), ...click(...A), ...act({type: 'geoSelect', name: 'River'}), ...act({type: 'geoUnSelect', name: 'C'}), ...act({type: 'geoToggleSelect', geoIndex: 0, name: 'Roads'}),
            ['setOption', {geo: {regions: [{name: 'A', selected: true}]}}], ['frame', 16]),
        geoSelectSingle: still({geo: [geo({selectedMode: 'single', ...onLeft}), geo({id: 'other', selectedMode: true, ...onRight}), geo({left: '80%', selectedMode: false})]},
            ...click(...leftA), ...click(...rightA), ...click(...rightC), ...act({type: 'geoSelect', name: 'A'}), ...act({type: 'geoSelect', geoId: 'other', name: 'C'}), ...act({type: 'geoUnSelect', geoId: 'nobody', name: 'C'})),
        geoHighlight: still({geo: geo({label: show})}, ...act({type: 'highlight', geoIndex: 0, name: 'B'}), ...act({type: 'highlight', geoIndex: 0, name: 'nobody'}), ...act({type: 'downplay', geoIndex: 0, name: 'B'}),
            ...act({type: 'highlight', geoIndex: 0}), ...act({type: 'downplay', geoIndex: 0})),
        geoWheel: still({geo: geo({label: show, scaleLimit: {max: 1.3}})}, ...mouse('mousewheel', 200, 200, {zrDelta: 1}), ...mouse('mousewheel', 400, 300, {zrDelta: 2}), ...mouse('mousewheel', 400, 300, {zrDelta: -3}), ...mouse('mousewheel', 5, 5, {zrDelta: 1}), ...convert('geo', 'A'), ['frame', 16]),
        geoDrag: still({geo: geo({selectedMode: true})}, ['mouse', 'mousemove', ...A], ['mouse', 'mousedown', ...A], ['mouse', 'mousemove', 270, 190], ['frame', 16], ['mouse', 'mousemove', 260, 230], ['frame', 16],
            ['mouse', 'mouseup', 260, 230], ['mouse', 'click', 260, 230], ['frame', 16], ...click(...A), ['setOption', {geo: {label: show}}], ['frame', 16]),
        geoPinch: still({geo: geo()}, ['pinch', 300, 200, 1.4], ['frame', 16], ['pinch', 250, 180, 0.7], ['frame', 16]),
        geoRoamKinds: still({geo: [geo({roam: 'move', ...onLeft}), geo({roam: 'scale', left: 330, width: 260, top: 10, height: 170}), geo({roam: false, left: 330, width: 260, top: 210, height: 170})]},
            ...[[130, 200], [450, 90], [450, 300]].flatMap(([x, y]) => [...mouse('mousewheel', x, y, {zrDelta: 1}), ['mouse', 'mousedown', x, y], ...mouse('mousemove', x + 20, y + 10), ['mouse', 'mouseup', x + 20, y + 10]])),
        geoRoamGlobal: still({geo: geo({roamTrigger: 'global', left: 100, width: 200, clip: true})}, ...mouse('mousewheel', 550, 20, {zrDelta: 1}), ...mouse('mousewheel', 200, 200, {zrDelta: 1})),
        geoRoamAction: still({geo: [geo({name: 'x', ...onLeft}), geo({id: 'two', ...onRight, center: ['10%', '20%']})]},
            ...act({type: 'geoRoam', componentType: 'geo', geoIndex: 0, dx: 10, dy: 20}), ...act({type: 'geoRoam', geoId: 'two', zoom: 1.5, originX: 400, originY: 200}), ...act({type: 'geoRoam', geoName: 'x', zoom: 0.8, originX: 0, originY: 0}),
            ...act({type: 'geoRoam', componentType: 'series', dx: 5, dy: 5}), ...act({type: 'geoRoam', componentType: 'pie', dx: 5, dy: 5}), ['setOption', {geo: [{label: show}, {id: 'two', zoom: 1}]}], ['frame', 16]),
        geoRoamDuringAnimation: {steps: [...setup, ['setOption', {geo: geo()}], ['frame', 1500], ['setOption', {geo: {zoom: 3, center: [100, 20]}}], ['frame', 100], ['mouse', 'mousewheel', 350, 150, {zrDelta: 1}], ['frame', 16], ['frame', 500]]},
        geoTooltip: still({tooltip: {trigger: 'item'}, geo: geo({tooltip: show, regions: [{name: 'A', tooltip: {formatter: 'area {a}|{b}', backgroundColor: '#ffc'}}, {name: 'C', tooltip: {show: false}}]})},
            ...mouse('mousemove', ...A), ...mouse('mousemove', ...B), ...mouse('mousemove', ...C), ...act({type: 'showTip', geoIndex: 0, name: 'B'}), ...act({type: 'hideTip'})),
        geoTooltipCallback: still({tooltip: {}, geo: geo({tooltip: {show: true, formatter: params => `${params.componentType} ${params.name}`}})}, ...mouse('mousemove', ...A), ...mouse('mousemove', ...nowhere)),
        geoOnMatrix: still({matrix: {x: {data: ['a', 'b']}, y: {data: ['c', 'd']}}, geo: [
            geo({coordinateSystem: 'matrix', coord: ['a', 'c']}), geo({coordinateSystem: 'matrix', coord: ['b', 'd'], layoutCenter: ['50%', '50%'], layoutSize: '90%'}),
            geo({coordinateSystem: 'matrix', coord: ['b', 'c'], left: 5, right: 5, preserveAspect: true})
        ]}),
        geoOnCalendar: still({calendar: {range: '2024-02', cellSize: 60, orient: 'vertical'}, geo: [geo({coordinateSystem: 'calendar', coord: '2024-02-08'}), geo({coordinateSystem: 'calendar', coord: '2024-02-13', width: 30})]}),

        svgBasic: onSVG({geo: geo({map: 'svg'})}, ...convert('geo', [150, 100], 'seat', 'wing', 'round', 'word', 'nobody'), ['frame', 16]),
        svgAnimated: {steps: [map('svg', {svg}), ['setOption', {geo: geo({map: 'svg', label: show, regions: [{name: 'seat', itemStyle: {color: 'gold', borderWidth: 2}}]})}], ['frame', 16], ['frame', 1500],
            ['setOption', {geo: {zoom: 2, left: 5, regions: []}}], ['frame', 16], ['frame', 300], ['frame', 1500]]},
        svgStyles: onSVG({geo: geo({map: 'svg', label: show, itemStyle: {opacity: 0.7}, regions: [
            {name: 'seat', itemStyle: {areaColor: 'gold', borderWidth: 2}, label: {formatter: '{a}!', position: 'top'}}, {name: 'wing', label: {color: 'red', fontSize: 20}, silent: true},
            {name: 'line', itemStyle: {borderColor: 'red'}}, {name: 'word', itemStyle: {color: 'red'}, label: show}
        ]})}),
        ...Object.fromEntries([
            ['ViewBox', 'viewBox="10 10 100 60"'], ['Size', 'width="200" height="50"'], ['Nothing', ''], ['Width', 'width="100"'], ['Percent', 'width="100%" height="50%" viewBox="0 0 50 80"'], ['Tall', 'width="100" height="300" viewBox="0 0 150 100"']
        ].map(([name, size]) => [`svg${name}`, {steps: [map('sized', {svg: svg.replace('width="300" height="200" viewBox="0 0 150 100"', size)}),
            ['setOption', {animation: false, geo: [geo({map: 'sized', ...onLeft}), geo({map: 'sized', ...onRight, layoutCenter: ['75%', '50%'], layoutSize: 200})]}], ['frame', 16], ...convert({geoIndex: 1}, 'wing'), ['frame', 16]]}])),
        svgHover: onSVG({tooltip: {}, geo: geo({map: 'svg', label: show, tooltip: show, regions: [{name: 'wing', tooltip: {formatter: 'the wing'}}]})},
            ...[seat, wing, wing2, round, path, word, line, seat2, [300, 390]].flatMap(at => mouse('mousemove', ...at))),
        svgFocus: onSVG({geo: geo({map: 'svg', emphasis: {focus: 'self'}, blur: {itemStyle: {opacity: 0.3}}, regions: [{name: 'round', blur: {itemStyle: {opacity: 0.6}}}]})},
            ...mouse('mousemove', ...seat), ...mouse('mousemove', ...wing), ...mouse('mousemove', ...round), ...mouse('mousemove', 5, 395), ...act({type: 'highlight', geoIndex: 0, name: 'seat'}), ...act({type: 'downplay', geoIndex: 0, name: 'seat'})),
        svgSelect: onSVG({geo: geo({map: 'svg', selectedMode: 'multiple', select: {itemStyle: {color: 'lime'}}})}, ...click(...seat), ...click(...wing), ...click(...word), ...act({type: 'geoToggleSelect', name: 'round'}), ...click(...seat2)),
        svgTwice: {steps: [map('svg', {svg}), ['setOption', {animation: false, geo: [geo({map: 'svg', id: 'one', ...onLeft, itemStyle: {color: 'red'}}), geo({map: 'svg', id: 'two', ...onRight})]}], ['frame', 16],
            ['setOption', {geo: [{id: 'two'}]}, {replaceMerge: ['geo']}], ['frame', 16], ['setOption', {geo: [{id: 'two'}, geo({map: 'svg', id: 'three', ...onLeft, label: show})]}], ['frame', 16]]},
        svgRoam: onSVG({geo: geo({map: 'svg', label: show, clip: true})}, ...mouse('mousewheel', 200, 200, {zrDelta: 1}), ['mouse', 'mousedown', 200, 200], ...mouse('mousemove', 230, 190), ['mouse', 'mouseup', 230, 190])
    };
};
