// Sends the WebAssembly build what no careful host would: broken UTF-8, cut-off JSON, nothing at all, and JSON of the
// wrong shape. Every call must answer; a trap would stop the module for the whole editor.
// Usage: node wasm/check-boundary.mjs [path/to/module.wasm]
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const module = process.argv[2] ?? join(root, '../target/wasm32-unknown-unknown/release/flowmat_flow_kernel.wasm')
const { instance } = await WebAssembly.instantiate(readFileSync(module))
const { memory, alloc, dealloc, validate, route, walk } = instance.exports
const exportsByName = { validate, route, walk }
const encoder = new TextEncoder()
const decoder = new TextDecoder()

let calls = 0
/** Sends bytes or JSON text and reads, then frees, the JSON answer. */
function call(name, request) {
  const bytes = typeof request === 'string' ? encoder.encode(request) : Uint8Array.from(request)
  const pointer = alloc(bytes.length)
  new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes)
  let packed
  try {
    packed = exportsByName[name](pointer, bytes.length)
  } catch (trap) {
    throw new Error(`${name} trapped on ${decoder.decode(bytes).slice(0, 200)}`, { cause: trap })
  }
  dealloc(pointer, bytes.length)
  const [at, length] = [Number(packed >> 32n), Number(packed & 0xffffffffn)]
  const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, at, length)))
  dealloc(at, length)
  calls += 1
  return answer
}

function expect(what, holds, answer) {
  if (!holds) throw new Error(`${what}: ${JSON.stringify(answer).slice(0, 400)}`)
}

const node = (processId, nodeType = 'process') => ({ processId, nodeType })
const link = (connectionId, fromProcessId, toProcessId, fields = {}) =>
  ({ connectionId, fromProcessId, toProcessId, ...fields })
const good = {
  graph: {
    processes: [node('시작'), node('b', 'split'), node('c'), node('d')],
    ports: [{ processIoId: 'p', processId: 'c', direction: 'input', quantity: 2.5, unit: 'kg' }],
    connections: [link('1', '시작', 'b', { delayTimeSec: 60 }), link('2', 'b', 'c', { splitKind: 'share', splitValue: 40 }),
      link('3', 'b', 'd', { splitKind: 'rest', lossRate: 0.1 })],
    nodeExecutors: [{ processId: 'c', sideEffects: 'EXTERNAL' }],
    loopPasses: 3,
  },
  knownUnits: { kg: 'mass' },
  probes: [{ nodeId: 'b', output: { quantity: 10 } }],
  input: { quantity: 10, unit: 'kg' },
  schemaVersion: 3,
  time: { start: '2026-12-21T09:00:00+09:00', stretches: [], equipmentId: null, crew: [] },
}
const text = JSON.stringify(good)

function stillWorks() {
  expect('validate', call('validate', text).errors === 0, call('validate', text))
  expect('route', call('route', text).probes[0].decisions.length === 2, call('route', text))
  expect('walk', call('walk', text).status === 'finished', call('walk', text))
}
stillWorks()

const bytes = encoder.encode(text)
const broken = [[], [0xff], [0xc3], [0xed, 0xa0, 0x80], [0x22, 0x80, 0x22], [0x00], encoder.encode('['.repeat(100_000)),
  encoder.encode(`${text}x`), encoder.encode('{"graph":1e}')]
for (const name of Object.keys(exportsByName)) {
  // Every way to cut a request short, inside a character too.
  for (let end = 0; end < bytes.length; end += 1) {
    const answer = call(name, bytes.slice(0, end))
    expect(`${name} of ${end} bytes`, typeof answer.requestError === 'string', answer)
  }
  for (const request of broken) {
    const answer = call(name, request)
    expect(`${name} of broken bytes`, typeof answer.requestError === 'string', answer)
  }
}

/** The request with each of its values, one at a time, replaced by each wrong one. */
const wrong = [null, true, -1, 1.5, '', '\u0000', '한', [], [null], {}, { processId: 'b' }]
function* variants(value) {
  yield* wrong
  if (Array.isArray(value)) {
    yield [...value, ...value]
    for (let index = 0; index < value.length; index += 1) {
      for (const other of variants(value[index])) yield value.with(index, other)
    }
  } else if (value !== null && typeof value === 'object') {
    for (const key of Object.keys(value)) {
      const { [key]: _, ...rest } = value
      yield rest
      for (const other of variants(value[key])) yield { ...value, [key]: other }
    }
  }
}
for (const request of variants(good)) {
  const sent = JSON.stringify(request)
  expect('validate', Array.isArray(call('validate', sent).issues), sent)
  const routed = call('route', sent)
  expect('route', routed.error !== undefined || Array.isArray(routed.probes), sent)
  const walked = call('walk', sent)
  expect('walk', walked.error !== undefined || Array.isArray(walked.steps), sent)
}

// Numbers with more places than memory holds: read, compared and passed on, and refused where they are computed with.
const raw = (value) => JSON.stringify(value).replace(/"@([^"]*)"/g, '$1')
for (const number of ['@1e999999999', '@-1e999999999', '@1e-999999999', '@1e2147483647', '@1e2147483648', '@1e-2147483648',
  '@0e999999999', '@0.5e-9223372036854775808', '@1e9223372036854775807', `@1e${'9'.repeat(40)}`]) {
  for (const request of [
    { ...good, input: { quantity: number, unit: 'kg' }, probes: [{ nodeId: 'b', output: { quantity: number } }] },
    ...[['ports', 0, 'quantity'], ['connections', 0, 'delayTimeSec'], ['connections', 0, 'capacity'],
      ['connections', 1, 'splitValue'], ['connections', 2, 'lossRate']].map(([part, index, field]) => ({
      ...good, graph: { ...good.graph, [part]: good.graph[part].with(index, { ...good.graph[part][index], [field]: number }) },
    })),
  ]) {
    const sent = raw(request)
    expect('validate', Array.isArray(call('validate', sent).issues), sent)
    const routed = call('route', sent)
    expect('route', routed.error !== undefined || Array.isArray(routed.probes), sent)
    const walked = call('walk', sent)
    expect('walk', walked.error !== undefined || Array.isArray(walked.steps), sent)
  }
}
const refused = call('walk', raw({ ...good, input: { quantity: '@1e999999999' } })).steps.find((step) => step.refusal)
expect('a number too long', refused?.refusal.status === 500, refused)

// A line of gateways far longer than the module's stack could follow call by call.
for (const [kind, fields] of [['exclusive', {}], ['split', { splitKind: 'rest' }]]) {
  const length = 6000
  const gateways = Array.from({ length }, (_, index) => node(`g${index}`, kind))
  const graph = {
    processes: [node('start'), ...gateways, node('end')], ports: [],
    connections: [link('in', 'start', 'g0'),
      ...gateways.map((gateway, index) => link(`c${index}`, gateway.processId, gateways[index + 1]?.processId ?? 'end', fields))],
  }
  const walked = call('walk', JSON.stringify({ graph, input: { quantity: 1 } }))
  expect(`${length} ${kind} gateways`, walked.status === 'finished' && walked.steps.length === length + 2, walked)
}
stillWorks()
console.log(`${calls} calls answered without a trap`)
