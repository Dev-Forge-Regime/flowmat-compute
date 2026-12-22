// Sends the WebAssembly build what no careful host would: broken UTF-8, cut-off JSON, nothing at all, and sources nested
// as deep as they can be. Every call must answer; a trap would stop the module for the whole editor.
// Usage: node wasm/check-boundary.mjs [path/to/module.wasm]
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const module = process.argv[2] ?? join(root, '../target/wasm32-unknown-unknown/release/flowmat_condition.wasm')
const { instance } = await WebAssembly.instantiate(readFileSync(module))
const { memory, alloc, dealloc, check, evaluate } = instance.exports
const encoder = new TextEncoder()
const decoder = new TextDecoder()
const bytesOf = (input) => (typeof input === 'string' ? encoder.encode(input) : Uint8Array.from(input))

function put(input) {
  const bytes = bytesOf(input)
  const pointer = alloc(bytes.length)
  new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes)
  return [pointer, bytes.length]
}

/** Runs one call on fresh memory and frees it. */
function sent(exported, first, second) {
  const pieces = [put(first), put(second)]
  try {
    return exported(...pieces[0], ...pieces[1])
  } catch (trap) {
    const shown = [first, second].map((input) => decoder.decode(bytesOf(input)).slice(0, 80))
    throw new Error(`trapped on ${JSON.stringify(shown)}`, { cause: trap })
  } finally {
    for (const [pointer, length] of pieces) dealloc(pointer, length)
  }
}

function report(source, declared) {
  const packed = sent(check, source, declared)
  const [pointer, length] = [Number(packed >> 32n), Number(packed & 0xffffffffn)]
  const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, pointer, length)))
  dealloc(pointer, length)
  return answer
}

let calls = 0
function expect(what, actual, expected) {
  calls += 1
  if (actual !== expected) throw new Error(`${what}: ${actual}, not ${expected}`)
}

const source = "quantity >= 2 and (unit = 'kg' or attrs.ok = true)"
const snapshot = '{"quantity":2.50,"unit":"kg","attrs":{"ok":true,"이름":"한글"}}'
expect('a good source', report(source, '["ok"]').ok, true)
expect('a good snapshot', sent(evaluate, source, snapshot), 1)
expect('an empty source', report('', '').position, 1)
expect('an empty source', sent(evaluate, '', snapshot), -1)
expect('an empty snapshot', sent(evaluate, source, ''), -2)

// Every way to cut a request short, inside a character too.
for (let end = 0; end < encoder.encode(snapshot).length; end += 1) {
  expect(`a snapshot of ${end} bytes`, sent(evaluate, source, encoder.encode(snapshot).slice(0, end)), -2)
}
for (let end = 0; end < source.length; end += 1) {
  expect(`a source of ${end} bytes`, typeof report(source.slice(0, end), '["ok"]').ok, 'boolean')
}
for (const names of ['[', '{}', '[1]', 'null', '"ok"', [0xff]]) {
  expect(`declared names ${names}`, report(source, names).position, 0)
}
const broken = [[0xff], [0xc3], [0xed, 0xa0, 0x80], [0xf0, 0x9f, 0x98], [0x27, 0x80, 0x27], [0x00], [0xc0, 0x80]]
for (const bytes of broken) {
  expect(`source bytes ${bytes}`, report(bytes, '').ok, false)
  expect(`snapshot bytes ${bytes}`, sent(evaluate, source, bytes), -2)
  expect(`text bytes ${bytes}`, report([...encoder.encode("unit = '"), ...bytes, 0x27], '').ok, !bytes.includes(0x27))
}

// The deepest nesting 500 characters hold, on the module's own stack.
for (const [open, close] of [['(', ')'], ['not ', ''], ['not(', ')']]) {
  const depth = Math.floor((500 - 3) / (open.length + close.length))
  const deep = open.repeat(depth) + '1=1' + close.repeat(depth)
  expect(`${depth} of ${open}`, report(deep, '').ok, true)
  expect(`${depth} of ${open}`, sent(evaluate, deep, '{}'), open === '(' || depth % 2 === 0 ? 1 : 0)
  expect(`${open} never closed`, report(open.repeat(Math.floor(500 / open.length)), '').ok, false)
}
expect('a long source', report('('.repeat(100_000), '').position, 501)
expect('deep JSON', sent(evaluate, source, '['.repeat(100_000)), -2)
expect('a good source, after all that', sent(evaluate, source, snapshot), 1)
console.log(`${calls} calls answered without a trap`)
