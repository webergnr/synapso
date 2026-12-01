// node --test src/lib/llm.test.ts
// Every ```json block on /llm is a canvas the app will open: valid JSON, only
// the node types and keys the app reads (crates/synapso-core/src/vault.rs:
// `Node`, `Edge`, `Canvas`), unique ids, and edges that land on nodes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const md = readFileSync(new URL('../content/llm.md', import.meta.url), 'utf8');
const blocks = [...md.matchAll(/^```json\n([\s\S]*?)^```$/gm)].map((m) => m[1]);

const NODE_KEYS = new Set([
  'id', 'type', 'x', 'y', 'width', 'height', 'text', 'file', 'subpath', 'excerpt', 'label', 'color',
  'shape', 'rotation', 'fontSize', 'fontWeight', 'align', 'fontFamily', 'draw', 'strokeWidth',
]);
const EDGE_KEYS = new Set([
  'id', 'fromNode', 'fromSide', 'toNode', 'toSide', 'toEnd', 'fromEnd', 'color', 'label',
  'fontFamily', 'fromAt', 'toAt', 'bend', 'route', 'dash', 'strokeWidth',
]);
const SIDES = new Set(['top', 'right', 'bottom', 'left']);

test('the page has canvas examples', () => {
  assert.ok(blocks.length >= 5, `found ${blocks.length} json blocks`);
});

blocks.forEach((src, i) => {
  test(`json block ${i + 1} is a canvas the app opens`, () => {
    const canvas = JSON.parse(src);
    assert.deepEqual(Object.keys(canvas).sort(), ['edges', 'nodes']);
    const ids = new Set<string>();
    for (const n of canvas.nodes) {
      for (const k of Object.keys(n)) assert.ok(NODE_KEYS.has(k), `node ${n.id}: unknown key ${k}`);
      for (const k of ['id', 'type', 'x', 'y', 'width', 'height']) assert.ok(k in n, `node ${n.id}: no ${k}`);
      assert.ok(['text', 'file', 'group'].includes(n.type), `node ${n.id}: type ${n.type}`);
      if (n.type === 'text') assert.equal(typeof n.text, 'string', `node ${n.id}: text`);
      assert.ok(!ids.has(n.id), `duplicate id ${n.id}`);
      ids.add(n.id);
    }
    const nodes = new Set(ids);
    for (const e of canvas.edges) {
      for (const k of Object.keys(e)) assert.ok(EDGE_KEYS.has(k), `edge ${e.id}: unknown key ${k}`);
      assert.ok(!ids.has(e.id), `duplicate id ${e.id}`);
      ids.add(e.id);
      assert.ok(nodes.has(e.fromNode), `edge ${e.id}: no node ${e.fromNode}`);
      assert.ok(nodes.has(e.toNode), `edge ${e.id}: no node ${e.toNode}`);
      for (const side of [e.fromSide, e.toSide]) {
        if (side !== undefined) assert.ok(SIDES.has(side), `edge ${e.id}: side ${side}`);
      }
    }
  });
});
