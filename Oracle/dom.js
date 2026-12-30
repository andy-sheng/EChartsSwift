'use strict';
/*
 * The `DOMParser` that ZRender needs for SVG and that Node does not have. Expat, which comes with Python, reads the XML.
 * It is a parser that has nothing to do with the one of the Rust port, `parseXML.rs`, which is compared with it.
 */

const {execFileSync} = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const READ_XML = `
import json, sys
from xml.parsers import expat

root = [9, '#document', {}, []]
open_nodes = [root]
text_ends = True

def add(node):
    global text_ends
    text_ends = node[0] != 3
    open_nodes[-1][3].append(node)

def start(name, attributes):
    node = [1, name, attributes, []]
    add(node)
    open_nodes.append(node)

def end(name):
    global text_ends
    open_nodes.pop()
    text_ends = True

def characters(data):
    siblings = open_nodes[-1][3]
    if in_cdata:
        siblings[-1][3] += data
    elif text_ends:
        add([3, '#text', None, data])
    else:
        siblings[-1][3] += data

def cdata(begins):
    global in_cdata, text_ends
    in_cdata = begins
    if begins:
        add([4, '#cdata-section', None, ''])
    text_ends = True

in_cdata = False
parser = expat.ParserCreate()
parser.StartElementHandler = start
parser.EndElementHandler = end
parser.CharacterDataHandler = characters
parser.StartCdataSectionHandler = lambda: cdata(True)
parser.EndCdataSectionHandler = lambda: cdata(False)
parser.CommentHandler = lambda data: add([8, '#comment', None, data])
parser.ProcessingInstructionHandler = lambda target, data: add([7, target, None, data])
parser.StartDoctypeDeclHandler = lambda name, *rest: add([10, name, None, ''])
with open(sys.argv[1], 'rb') as file:
    parser.Parse(file.read(), True)
json.dump(root, sys.stdout)
`;

class Node {
    constructor([nodeType, nodeName, attributes, content]) {
        this.nodeType = nodeType;
        this.nodeName = nodeName;
        this.attributes = attributes;
        this.childNodes = Array.isArray(content) ? content.map(child => new Node(child)) : [];
        this.textContent = Array.isArray(content) ? this.childNodes.map(child => child.textContent).join('') : content;
        this.childNodes.forEach((child, index) => {
            child.nextSibling = this.childNodes[index + 1] || null;
        });
        this.firstChild = this.childNodes[0] || null;
        this.nextSibling = null;
    }
    getAttribute(name) {
        return Object.hasOwn(this.attributes, name) ? this.attributes[name] : null;
    }
}

class DOMParser {
    parseFromString(text) {
        // A file, because Python sometimes waited forever for the end of its input when several recorders ran at once.
        const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'dump-charts-'));
        const file = path.join(folder, 'document.xml');
        try {
            fs.writeFileSync(file, text);
            const options = {
                stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 1 << 28, env: {...process.env, PYTHONIOENCODING: 'utf-8'}
            };
            return new Node(JSON.parse(execFileSync('python3', ['-I', '-c', READ_XML, file], options)));
        }
        finally {
            fs.rmSync(folder, {recursive: true});
        }
    }
}

module.exports = {DOMParser};
