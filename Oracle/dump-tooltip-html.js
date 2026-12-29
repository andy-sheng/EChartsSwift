#!/usr/bin/env node
'use strict';
/*
 * Records where a real browser puts the tooltip of the real ECharts, and everything in it, for
 * rust/crates/echarts/tests/tooltipHTML.rs. The other recordings have no DOM, and there the tooltip is a rich text.
 *
 *     node Oracle/dump-tooltip-html.js                 writes rust/crates/echarts/tests/fixtures/tooltipHTML.jsonl
 *     node Oracle/dump-tooltip-html.js --page x.html   only writes the page, to look at it
 *
 * It needs Google Chrome (`CHROME=<path>` for another place) and a Mac, because the font is Menlo: each of its characters is
 * 1233/2048 em wide, so the test can measure texts like the browser does.
 *
 * A line is one case: {name, width, height, option, action, box, texts, rects}. `box` is [x, y, width, height] of the tooltip
 * in the chart, null if it is hidden. `texts` has [text, x, y of the middle, width, color, font size, bold] and `rects` has
 * [x, y, width, height, color] of what has a background and of each border inside, both relative to the tooltip.
 */

const fs = require('fs');
const os = require('os');
const path = require('path');
const {execFileSync} = require('child_process');

const root = path.join(__dirname, '..');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';

const days = ['Mon', 'Tue', 'Wed', 'Thu'];
const bars = {xAxis: {type: 'category', data: days}, yAxis: {}, series: [{type: 'bar', name: 'Sales', data: [5, 1234.5, 36, 10]}]};
const three = {
    xAxis: {type: 'category', data: days}, yAxis: {},
    series: ['Email', 'Direct', 'Search Engine'].map((name, i) => ({type: 'line', name, data: days.map((_, j) => (i * 7 + j) * 110.5)}))
};
const onTue = {type: 'showTip', seriesIndex: 0, dataIndex: 1};

const item = (tooltip, more) => ({option: {...bars, tooltip, ...more}, action: onTue});
const axis = (tooltip, more) => ({option: {...three, tooltip: {trigger: 'axis', ...tooltip}, ...more}, action: onTue});
const html = (formatter, tooltip) => item({formatter, ...tooltip});
const dot = color => `<span style="display:inline-block;margin-right:5px;border-radius:10px;width:9px;height:9px;background-color:${color};"></span>`;

const contents = {
    lineBreaks: 'a <br/>b<br>c<BR />d<br /><br>e',
    lineBreakAtTheEnd: 'one<br>two<br>',
    marker: `${dot('#ff0000')}first: 1<br>${dot('#0000ff')}second: 22`,
    bold: 'plain <b>bold</b> and <strong>strong</strong> 1 &lt; 2',
    spans: '<span style="color:#ff0000;font-size:20px">big</span> small <span style="font-size:10px;font-weight:bold">tiny</span>',
    entities: 'a&nbsp;&nbsp;b &amp; &lt;c&gt; &quot;d&quot; &#39;e&#39; &#x41;&#66;',
    spaces: '  a   b \n   c <b> d </b>  e  <br>  f\n',
    divs: '<div>one</div>two<div>three</div><div></div><div>four</div>',
    margins: '<div style="margin: 10px 0">one</div><div style="margin: 20px 0 5px">two</div><div style="margin-top:3px">three</div>',
    nestedMargins: '<div style="margin:10px 0"><div style="margin:15px 0">one<div style="margin:4px">two</div></div></div>three',
    padding: '<div style="padding:5px 20px 7px 10px">one</div><div style="padding:1em">two</div>',
    // official-scatter-aqi-color
    borderBottom: '<div style="border-bottom: 1px solid rgba(255,0,0,.5); font-size: 18px;padding-bottom: 7px;margin-bottom: 7px">'
        + 'City 12</div>AQI: 55<br>PM2.5: 9<br>',
    // official-treemap-obama
    title: '<div class="tooltip-title">Health</div>2012 Amount: &nbsp;&nbsp;$1,000<br>Change: &nbsp;&nbsp;5%',
    floats: '<div>name<span style="float:right;margin-left:20px">1,234</span></div><div>a longer name<span style="float:right;margin-left:20px">5</span></div>',
    floatFirst: '<span style="float:right">right</span>left<br>second line, longer',
    floatsOfBothSides: '<span style="float:left;margin-right:9px">L</span><span style="float:right">1</span><span style="float:right">2</span>middle text',
    tallFloat: '<div style="line-height:1">name<span style="float:right;font-size:30px;margin-left:4px">30</span><div style="clear:both"></div></div>after',
    center: '<div style="text-align:center">short</div><div>a much longer line</div><div style="text-align:right">right</div>',
    label: 'state <span style="background:#ff0000;color:#fff;padding:2px 6px;border-radius:3px;margin:0 4px">NEW</span> after',
    inlineBlocks: '<span style="display:inline-block;width:60px">one</span>two<br><span style="display:inline-block;width:60px;text-align:right">three</span>four',
    middle: '<span style="display:inline-block;vertical-align:middle;margin-right:8px;margin-left:3px;border-radius:4px;width:4px;height:4px;background-color:#00ff00"></span>sub',
    blockWithBackground: '<div style="background-color:#333;color:#fff;padding:4px 8px;border-radius:4px">dark</div>after a long line',
    fixedWidth: '<div style="width:200px;background-color:#eee">narrow<span style="float:right">edge</span></div>',
    headings: '<h3>Title</h3><p>first</p><p>second</p>',
    hr: 'above<hr style="border:none;border-top:2px solid #00ff00;margin:6px 0">below',
    lineHeights: '<div style="line-height:30px">thirty</div><div style="line-height:1">one</div><div style="line-height:2">two</div>',
    list: '<ul style="margin:0;padding-left:20px"><li>one</li><li>two</li></ul>',
    small: 'text <small>small</small> <em>em</em> <i>i</i> <u>u</u><font color="#ff0000">font</font>',
    table: '<table><tr><td>name</td><td>value</td></tr><tr><td>a longer name</td><td style="text-align:right">5</td></tr></table>',
    wideTable: '<div>a line that is wider than the table</div><table style="width:100%;border-collapse:collapse"><tr><td>a</td><td align="right">1</td></tr><tr><td>bbb</td><td align="right">22</td></tr></table>',
    flex: '<div style="display:flex;justify-content:space-between"><span>name</span><span style="margin-left:20px">1</span></div>'
        + '<div style="display:flex;justify-content:space-between"><span>longer name</span><span style="margin-left:20px">1,000</span></div>',
    flexGap: '<div style="display:flex;align-items:center;gap:8px"><span style="width:8px;height:8px;background-color:#ff0000"></span><span>name</span><b style="flex:1;text-align:right">5</b></div><div>a longer line below</div>',
    comment: 'a<!-- not <b>shown</b> -->b<style>i {color: red}</style>c'
};

const cases = {
    itemDefault: item({}),
    itemName: item({}, {series: [{type: 'bar', name: 'a <b> & "c"', data: [1, {name: '<i>', value: 2}]}]}),
    itemWithoutSeriesName: item({}, {series: [{type: 'bar', data: [1, 2]}]}),
    axisDefault: axis({}),
    axisOne: axis({}, {series: three.series.slice(0, 1)}),
    axisTwoAxes: axis({axisPointer: {type: 'cross'}}, {xAxis: [three.xAxis, three.xAxis],
        series: three.series.map((series, i) => ({...series, xAxisIndex: i ? 1 : 0}))}),
    axisStyled: axis({padding: 3, borderWidth: 4, borderRadius: 0, textStyle: {fontSize: 10, color: '#123456', fontWeight: 'bold'}}),
    lineHeight: axis({textStyle: {lineHeight: 30}}),
    lineHeightOfAContent: html('one<br>two', {textStyle: {lineHeight: 30, align: 'right'}}),
    manyDimensions: item({}, {dataset: {source: [['d', 'low', 'high'], ['Mon', 1, 2], ['Tue', 3, 4000]]}, xAxis: {type: 'category'},
        series: [{type: 'bar', name: 'S', encode: {x: 'd', y: 'low', tooltip: ['low', 'high']}}]}),
    paddings: html('text', {padding: [1, 20, 3], borderWidth: 0}),
    cssOfTheTooltip: html('a text that needs more than one line in this tooltip, because it is long', {
        extraCssText: 'width: 200px; white-space: normal; background: #000; color: #fff; padding: 4px 12px; border: 2px solid #ff0000'}),
    maxWidth: html('a text that needs more than one line in this tooltip, because it is long<br>and <b>more bold text</b>', {
        extraCssText: 'max-width:180px;white-space:pre-wrap;line-height:18px;font-size:12px'}),
    longWord: html('a verylongwordthatdoesnotfitatall and more', {
        extraCssText: 'width:100px;white-space:normal;word-break:break-all;box-sizing:border-box'}),
    wrapsInTheChart: html('a long text without a width, '.repeat(6), {extraCssText: 'white-space:normal'}),
    wrappedAndCentered: html('<div style="text-align:center">a text that needs more than one line <b>in this tooltip</b></div>'
        + '<div style="text-align:right">and another one that needs more than one</div>', {extraCssText: 'width:180px;white-space:normal'}),
    longerThanTheChart: html('a long text that cannot have a second line, '.repeat(3) + '<br>and one that is short'),
    longerThanTheChartInside: html('<div style="padding:3px 9px;background-color:#eee"><b>a long text that cannot have a second line, '
        + 'because of this chart</b></div><span style="display:inline-block;background-color:#ddd">'
        + 'another long text that cannot have a second line, longer</span>', {extraCssText: 'max-width:none'}),
    aLongWordThatIsLonger: html('short ' + 'longword'.repeat(12) + ' <span style="float:right">right</span>', {
        extraCssText: 'white-space:normal'}),
    longTable: html('<table><tr><td>' + 'a long text in a table '.repeat(3) + '</td><td>' + 'and another one '.repeat(2) + '</td></tr></table>'),
    longFlex: html('<div style="display:flex"><div>' + 'a long text in a row '.repeat(3) + '</div><div>' + 'and another one '.repeat(2) + '</div></div>'),
    // official-scatter-nutrients-matrix
    nutrients: html('<div style="margin: 10px 0"><div style="font-size: 16px; color: #aaa">POINTS ON CROSS</div><br/>Milk<br/>'
        + '<span style="color:#2A8339;">protein</span>: 3.2<br/><span style="color:#367DA6;">calcium</span>: 113</div>'
        + '<div style="margin: 10px 0">another</div>', {
        padding: [10, 20, 10, 20], textStyle: {color: '#fff', fontSize: 12}, extraCssText: 'width: 300px; white-space: normal'}),
    empty: html('', {formatter: ' '}),
    ...Object.fromEntries(Object.entries(contents).map(([name, content]) => [name, html(content)])),

    // The place
    ...Object.fromEntries(['top', 'inside', 'left', 'right', 'bottom'].flatMap(position => [
        [`at_${position}`, item({position})],
        [`at_${position}_confined`, item({position, confine: true})]
    ])),
    atThickBorder: item({position: 'top', borderWidth: 3, backgroundColor: '#eee'}),
    atPoint: item({position: [10, 20]}),
    atPercent: item({position: ['50%', '25%']}),
    atBox: item({position: {right: 5, bottom: '10%'}}),
    alignCenter: item({position: [300, 200], align: 'center', verticalAlign: 'middle'}),
    alignRight: axis({align: 'right', verticalAlign: 'bottom'}),
    outsideOfTheGrid: {option: axis({}).option, action: {type: 'showTip', x: 530, y: 5}},
    noTriggerElement: {option: axis({}).option, action: {type: 'showTip', x: 200, y: 150}},
    rightEdge: {option: axis({}).option, action: {type: 'showTip', x: 530, y: 150}},
    bottomEdge: {option: axis({}).option, action: {type: 'showTip', x: 530, y: 300}},
    narrowChart: {width: 220, height: 160, ...axis({}, {grid: {left: 40, right: 10, top: 10, bottom: 30}})},
    narrowChartConfined: {width: 220, height: 160, ...axis({confine: true}, {grid: {left: 40, right: 10, top: 10, bottom: 30}})}
};

for (const [name, one] of Object.entries(cases)) {
    const {option} = one;
    option.textStyle = {fontFamily: 'Menlo'};
    option.animation = false;
    // Where it is at the end, not on the way
    option.tooltip.transitionDuration = 0;
    Object.assign(one, {name, width: one.width || 600, height: one.height || 400});
}

/** Runs in the page. */
function record(cases) {
    const transparent = color => /^rgba\(.*, 0\)$/.test(color);
    return cases.map(({name, width, height, option, action}) => {
        const dom = document.createElement('div');
        dom.style.cssText = `position:absolute;left:0;top:0;width:${width}px;height:${height}px`;
        document.body.appendChild(dom);
        const chart = echarts.init(dom);
        chart.setOption(JSON.parse(JSON.stringify(option)));
        chart.getZr().flush();
        chart.dispatchAction(action);
        const tip = dom.children[1];
        // (It is an empty block as long as nothing was shown.)
        if (!tip || getComputedStyle(tip).display === 'none' || !tip.innerHTML) {
            chart.dispose();
            dom.remove();
            return {name, width, height, option, action, box: null};
        }
        const outer = tip.getBoundingClientRect();
        const box = [outer.x, outer.y, tip.offsetWidth, tip.offsetHeight];
        const place = ({x, y, width, height}) => [x - outer.x, y - outer.y, width, height];
        const texts = [];
        const rects = [];
        for (const el of tip.querySelectorAll('*')) {
            const style = getComputedStyle(el);
            if (style.display === 'none') {
                continue;
            }
            for (const rect of el.getClientRects()) {
                const [x, y, w, h] = place(rect);
                if (!transparent(style.backgroundColor) && w && h) {
                    rects.push([x, y, w, h, style.backgroundColor]);
                }
                if (el.style.transform) {
                    continue;
                }
                const border = side => (w && h && parseFloat(style[`border${side}Width`])) || 0;
                const [top, right, bottom, left] = ['Top', 'Right', 'Bottom', 'Left'].map(border);
                top && rects.push([x, y, w, top, style.borderTopColor]);
                bottom && rects.push([x, y + h - bottom, w, bottom, style.borderBottomColor]);
                left && rects.push([x, y, left, h, style.borderLeftColor]);
                right && rects.push([x + w - right, y, right, h, style.borderRightColor]);
            }
        }
        const walker = document.createTreeWalker(tip, NodeFilter.SHOW_TEXT);
        while (walker.nextNode()) {
            const node = walker.currentNode;
            const style = getComputedStyle(node.parentElement);
            // One text for each line
            const lines = [];
            const range = document.createRange();
            for (let i = 0; i < node.data.length; i++) {
                range.setStart(node, i);
                range.setEnd(node, i + 1);
                const [rect] = range.getClientRects();
                if (!rect || !rect.width) {
                    continue;
                }
                const [x, y, w, h] = place(rect);
                const line = lines[lines.length - 1];
                if (line && Math.abs(line.y - y) < 1) {
                    line.text += node.data[i];
                    line.right = x + w;
                }
                else {
                    lines.push({text: node.data[i], x, y, right: x + w, h});
                }
            }
            for (const {text, x, y, right, h} of lines) {
                // (Whether a space at the end of a line has a width depends on the browser.)
                const shown = text.replace(/[ \n\t]/g, ' ').replace(/^ +/, '');
                const start = x + (text.length - shown.length) * (right - x) / text.length;
                const end = shown.replace(/ +$/, '');
                end && texts.push([
                    end, start, y + h / 2, (right - start) * end.length / shown.length, style.color, parseFloat(style.fontSize),
                    style.fontWeight >= 600
                ]);
            }
        }
        chart.dispose();
        dom.remove();
        const round = list => list.map(value => (typeof value === 'number' ? Math.round(value * 1000) / 1000 : value));
        return {name, width, height, option, action, box: round(box), texts: texts.map(round), rects: rects.map(round)};
    });
}

const bundle = path.join(root, 'upstream/echarts/dist/echarts.js');
const script = code => `<script>${code.replace(/<\/script/g, '<\\/script')}</script>`;
const list = JSON.stringify(Object.values(cases)).replace(/</g, '\\u003c');
const page = `<!doctype html><html><head><meta charset="utf-8"></head><body style="margin:0">${
    script(fs.readFileSync(bundle, 'utf8'))}${script(
    `const recorded = (${record})(${list}); document.title = ''; const result = document.createElement('pre'); result.id = 'result';
    result.textContent = recorded.map(one => btoa(unescape(encodeURIComponent(JSON.stringify(one))))).join('\\n');
    document.body.appendChild(result);`)}</body></html>`;

if (process.argv[2] === '--page') {
    fs.writeFileSync(process.argv[3], page);
    process.exit();
}
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'tooltip-html-'));
try {
    const file = path.join(folder, 'page.html');
    fs.writeFileSync(file, page);
    const dom = execFileSync(chrome, [
        '--headless=new', '--disable-gpu', '--no-first-run', '--disable-extensions', '--force-device-scale-factor=1',
        `--user-data-dir=${folder}/profile`, '--window-size=1200,900', '--dump-dom', 'file://' + file
    ], {encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore']});
    const [, encoded] = /<pre id="result">([^<]*)<\/pre>/.exec(dom) || [];
    if (!encoded) {
        throw new Error('The page has failed. Write it with --page and open it.');
    }
    const lines = encoded.split('\n').map(line => Buffer.from(line, 'base64').toString());
    const out = path.join(root, 'rust/crates/echarts/tests/fixtures/tooltipHTML.jsonl');
    fs.writeFileSync(out, lines.join('\n') + '\n');
    console.log(`${lines.length} cases in ${path.relative(process.cwd(), out)}`);
}
finally {
    fs.rmSync(folder, {recursive: true, force: true});
}
