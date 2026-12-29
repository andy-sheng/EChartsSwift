'use strict';

const still = (...options) => ({
    steps: options.flatMap(option => [['setOption', {animation: false, ...option}], ['frame', 16]])
});

module.exports = {
    titleBasic: still({title: {text: 'Main Title', subtext: 'Sub Title'}}, {title: {show: false}}, {title: {show: true, text: 2024, left: 10}}),
    titlePlaces: still({title: [
        {text: 'left', left: 0}, {text: 'right\ntwo lines', right: 10, subtext: 'below', padding: [5, 20]},
        {text: 'middle', left: 'middle', top: 'middle', backgroundColor: '#ddd', borderWidth: 1, borderRadius: 5, borderColor: 'red'},
        {text: 'bottom', left: 'right', top: 'bottom', textAlign: 'center', itemGap: 30, subtext: '{a|rich} text',
            subtextStyle: {rich: {a: {color: 'red', fontSize: 20}}}},
        {text: 'percent', left: '20%', top: '70%', textVerticalAlign: 'bottom', textStyle: {color: 'blue', fontStyle: 'italic', textShadowBlur: 2, textShadowColor: 'red'}},
        {subtext: 'only a subtitle', bottom: 0, left: 'center'}
    ]}),
    titleEvents: {
        steps: [
            ['setOption', {title: [{text: 'a title', link: 'x', left: 0, top: 0, triggerEvent: true}, {text: 'another', top: 100, left: 0}]}], ['frame', 16],
            ['mouse', 'mousemove', 20, 15], ['frame', 16], ['mouse', 'mousemove', 20, 115], ['frame', 16]
        ]
    },
    titleLinks: {
        steps: [
            ['setOption', {title: [
                {text: 'a title', link: 'https://a.example/', left: 0, top: 0, subtext: 'below', sublink: 'b', subtarget: 'self'},
                {text: 'another', link: 'c', target: 'self', top: 100, left: 0}
            ]}], ['frame', 16],
            ...[15, 40, 115].flatMap(y => [
                ...['mousemove', 'mousedown', 'mouseup', 'click'].map(type => ['mouse', type, 20, y]), ['frame', 16]
            ])
        ]
    }
};
