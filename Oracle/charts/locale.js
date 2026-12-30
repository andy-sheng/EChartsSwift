'use strict';
// The texts of a chart in another language: a locale of `registerLocale`, or an object

const lang = name => JSON.parse(JSON.stringify(require(`../../upstream/echarts/i18n/lang${name}-obj.js`)));
const DE = lang('DE');
const FR = lang('FR');
const day = 86400000;
const start = Date.UTC(2023, 0, 5);
const still = option => ({steps: [['setOption', {animation: false, ...option}], ['frame', 16]]});
const time = {
    xAxis: {type: 'time'},
    yAxis: {type: 'value'},
    series: [{type: 'line', data: Array.from({length: 12}, (_, i) => [start + i * 11 * day, i * 7 % 10])}]
};
const calendar = more => ({range: ['2017-01-01', '2017-04-20'], left: 60, ...more});
const pie = [{type: 'pie', name: 'S', data: [{name: 'a', value: 1}, {name: 'b', value: 2}]}];
const texts = {
    legend: {selector: true},
    toolbox: {left: 15, top: 15, feature: {
        saveAsImage: {}, restore: {}, dataZoom: {}, dataView: {}, magicType: {type: ['line', 'bar', 'stack']},
        brush: {type: ['rect', 'polygon', 'clear']}
    }},
    xAxis: {data: ['a', 'b']}, yAxis: {}, brush: {},
    series: [{type: 'bar', name: 'one', data: [1, 2]}]
};

module.exports = {
    localeTime: {locale: 'DE', locales: {DE}, ...still(time)},
    // The name is not case-sensitive, neither here nor there.
    localeName: {locale: 'fr', locales: {Fr: FR}, ...still(time)},
    localeUnknown: {locale: 'XX', ...still(time)},
    localeChinese: {locale: 'ZH', ...still(time)},
    // What it does not have is English.
    localeSmall: {
        locale: 'SMALL',
        locales: {small: {time: {monthAbbr: ['m1', 'm2', 'm3', 'm4', 'm5', 'm6', 'm7', 'm8', 'm9', 'm10', 'm11', 'm12']}}},
        ...still({...time, xAxis: {type: 'time', axisLabel: {formatter: '{MMM}|{MMMM}|{ee}|{eeee}'}}})
    },
    localeObject: {locale: {time: {month: DE.time.month}}, ...still({...time, xAxis: {type: 'time', axisLabel: {formatter: '{MMMM}'}}})},
    // The one that is there at the time of `init`
    localeReplaced: {
        locale: 'OWN', locales: {OWN: {time: {monthAbbr: Array(12).fill('new')}}}, ...still(time)
    },
    localeCalendar: {locale: 'DE', locales: {DE}, ...still({calendar: calendar()})},
    localeCalendarOther: {
        locale: 'DE', locales: {DE, FR},
        ...still({calendar: calendar({dayLabel: {nameMap: 'FR', firstDay: 1}, monthLabel: {nameMap: 'ZH'}})})
    },
    // The name of a map of names has to be in upper case; otherwise it is the locale of the chart.
    localeCalendarUnknown: {
        locale: 'FR', locales: {DE, FR}, ...still({calendar: calendar({dayLabel: {nameMap: 'de'}, monthLabel: {nameMap: 'DE'}})})
    },
    localeTexts: {
        locale: 'DE', locales: {DE},
        steps: [
            ['setOption', {animation: false, ...texts}], ['frame', 16],
            // The titles of the icons
            ...Array.from({length: 11}, (_, i) => [['mouse', 'mousemove', 39 + 28.6 * i, 40], ['frame', 16]]).flat()
        ]
    },
    localeAria: {locale: 'DE', locales: {DE}, ...still({title: {text: 'T'}, series: pie, aria: {enabled: true}})},
    localeAriaSmall: {
        locale: 'WORDS', locales: {WORDS: {aria: {general: {withoutTitle: 'only this'}}, series: {typeNames: {pie: 'cake'}}}},
        ...still({series: pie, aria: {enabled: true}})
    },
    localeStays: {
        // The locale stays the one of the chart when the option is a new one, and with another theme.
        locale: 'DE', locales: {DE},
        steps: [
            ['setOption', {animation: false, ...time}], ['frame', 16], ['setOption', {animation: false, ...texts}, true], ['frame', 16],
            ['setOption', {animation: false, ...time}, true], ['setTheme', 'dark'], ['frame', 16]
        ]
    }
};
