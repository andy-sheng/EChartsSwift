'use strict';
/* Small maps for the cases of the charts on a geo, and the steps that they have in common */

const box = (x, y, width, height) => [[x, y], [x + width, y], [x + width, y + height], [x, y + height], [x, y]];
const feature = (name, type, coordinates, more, geometry) => ({
    type: 'Feature', properties: {name, ...more}, geometry: {type, coordinates, ...geometry}
});
const collection = (...features) => ({type: 'FeatureCollection', features});

/** A region with a hole, one with two parts, one with a center of its own, a line, two lines, and things without an area */
const toy = collection(
    feature('A', 'Polygon', [box(100, 20, 10, 8), box(103, 22, 3, 2)]),
    feature('B', 'MultiPolygon', [[box(112, 20, 4, 4)], [box(112, 25, 6, 3), box(113, 26, 1, 1)], []]),
    feature('C', 'Polygon', [[[100, 30], [108, 30], [106, 36], [101, 37]]], {cp: [104, 32]}),
    feature('River', 'LineString', [[98, 18], [104, 29], [110, 29.5], [119, 33]]),
    feature('Roads', 'MultiLineString', [[[110, 30], [118, 36]], [[110, 36], [114, 31], [118, 30]]]),
    feature('B', 'Polygon', [box(118, 20, 2, 2)]),
    {type: 'Feature', properties: {name: 'nowhere'}, geometry: null},
    feature('nothing', 'Polygon', [])
);

const svg = `<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="300" height="200" viewBox="0 0 150 100" fill-rule="evenodd">
  <rect x="0" y="0" width="150" height="100" fill="#eef"/>
  <rect name="seat" x="10" y="10" width="20" height="15" fill="#a00" stroke="#333"/>
  <circle name="round" cx="60" cy="25" r="12" fill="#0a0" opacity="0.8"/>
  <path name="path" d="M90 10 L130 10 L110 40 Z" fill="none" stroke="#00a" stroke-width="2"/>
  <g name="wing" transform="translate(10 50)">
    <rect x="0" y="0" width="20" height="20" fill="#aa0"/>
    <ellipse cx="35" cy="10" rx="10" ry="6" fill="#0aa"/>
    <text x="0" y="35" font-size="8">wing</text>
  </g>
  <polygon name="seat" points="70,60 90,60 80,80" fill="#a0a"/>
  <line name="line" x1="100" y1="60" x2="140" y2="90" stroke="#555"/>
  <text name="word" x="100" y="55" font-size="10" fill="#111">word</text>
  <image x="120" y="70" width="10" height="10" href="data:image/png;base64,iVBORw0KGgo="/>
</svg>`;

const registerMap = (name, definition, areas) => ['registerMap', name, definition, areas];
const mouse = (name, x, y, more) => [['mouse', name, x, y, more], ['frame', 16], ['frame', 400]];
const click = (x, y) => [['mouse', 'mousemove', x, y], ['mouse', 'mousedown', x, y], ['mouse', 'mouseup', x, y], ['mouse', 'click', x, y], ['frame', 16], ['frame', 400]];
const act = payload => [['dispatchAction', payload], ['frame', 16], ['frame', 400]];
const convert = (finder, ...values) => values.flatMap(value => [
    ['convert', 'convertToPixel', finder, value], ['convert', 'convertFromPixel', finder, Array.isArray(value) ? value : [300, 200]]
]);

/** Where the regions are if the map is in the middle, and those of the SVG, in a chart of 600 x 400 */
const places = {A: [240, 220], B: [400, 215], C: [240, 110], nowhere: [5, 5]};
const placesOfSVG = {
    seat: [120, 90], seat2: [316, 250], wing: [120, 230], wing2: [204, 232], round: [252, 120], path: [400, 72], word: [390, 208], line: [444, 280]
};

/** Two charts next to each other, and where the regions of the first map are in them */
const onLeft = {left: 0, width: 270};
const onRight = {left: 330, width: 270};
const placesOnLeft = {leftA: [45, 220], leftB: [200, 220], leftC: [70, 100]};
const placesOnRight = {rightA: [375, 220], rightB: [530, 220], rightC: [400, 100]};

module.exports = {box, feature, collection, toy, svg, registerMap, mouse, click, act, convert, places, placesOfSVG, onLeft, onRight, ...placesOnLeft, ...placesOnRight};
