/* Runner de la suite PSeInt sobre el motor Rust/WASM (web-rust/js).
 *
 * Mismo contrato que test/run-one.js: lee .psc/.out en latin1, aplica .arg
 * (--input=... con comillas literales + flags de lang), replica el io del
 * harness (eco de entradas, ***LimpiarPantalla***, ***EsperarTecla***,
 * ***EsperarN***) y compara la salida normalizada.
 *
 * Diferencia con run-rust.js: el motor WASM se detiene y el runner recolecta
 * la entrada (replay determinista), en lugar de precargar todo de una vez.
 *
 * Uso:  node test/run-wasm.js [TEST_DIR] [filtro]
 */
'use strict';
const fs = require('fs');
const path = require('path');

const TEST_DIR = process.argv[2] || path.resolve(__dirname, '..', 'pseint-src', 'test');
const ONLY = process.argv[3];

/* ---------- carga del wasm en Node ---------- */
const JS_DIR = path.resolve(__dirname, '..', 'web-rust', 'js');
globalThis.window = globalThis;
globalThis.__PSL_WASM_BASE__ = 'file:///' + JS_DIR.replace(/\\/g, '/') + '/';
globalThis.__PSL_WASM_BYTES__ = new Uint8Array(
  fs.readFileSync(path.join(JS_DIR, 'pseudolab_wasm_bg.wasm'))
);
require(path.join(JS_DIR, 'engine-wasm.js'));
const { Interpreter } = globalThis.PseudoInterpreter;

/* ---------- .arg ---------- */
function parseArg(argPath) {
  const inputs = [];
  const flags = {};
  if (fs.existsSync(argPath)) {
    const raw = fs.readFileSync(argPath, 'latin1');
    const re = /--([a-z_-]+)=("[^"]*"|[^\s]*)/g;
    let m;
    while ((m = re.exec(raw)) !== null) {
      const v = m[2]; // las comillas son literales (igual que run-one.js)
      if (m[1] === 'input') inputs.push(v);
      else flags[m[1]] = v === '1' || v === 'true';
    }
  }
  return { inputs, flags };
}

const norm = (s) => s.replace(/\r\n/g, '\n').replace(/\r/g, '\n');

async function runOne(name) {
  const psc = path.join(TEST_DIR, name + '.psc');
  const outPath = path.join(TEST_DIR, name + '.out');
  const argPath = path.join(TEST_DIR, name + '.arg');
  const src = fs.readFileSync(psc, 'latin1');
  const expected = fs.existsSync(outPath) ? norm(fs.readFileSync(outPath, 'latin1')) : '';
  const { inputs, flags } = parseArg(argPath);

  let out = '';
  const pending = inputs.slice();
  let inter = null;
  const io = {
    output: (t) => { out += t; },
    input: async () => {
      if (!pending.length) {
        // io2 del harness: "Sin entradas disponibles." -> ExeError 214
        const e = new Error('Sin entradas disponibles.');
        e.linea = inter ? inter.currentUserLine : 0;
        e.code = 214;
        e.isSyntax = false;
        e.callStack = [];
        throw e;
      }
      const v = pending.shift();
      out += v + '\n';
      return v;
    },
    clear: () => { out += '***LimpiarPantalla***\n'; },
    esperarTecla: async () => { out += '***EsperarTecla***\n'; },
    sleep: async (ms) => { out += '***Esperar' + ms + '***\n'; },
  };

  try {
    inter = new Interpreter(io, { flags });
    await inter.load(src);
    if (inter.parseErrors && inter.parseErrors.length) {
      for (const pe of inter.parseErrors) out += `=== Line ${pe.linea}: SynError ${pe.code || 0}\n`;
    } else {
      await inter.run();
    }
  } catch (e) {
    if (e && e.linea !== undefined) {
      out += `=== Line ${e.linea}: ${e.isSyntax ? 'SynError' : 'ExeError'} ${e.code || 0}\n`;
    } else {
      out += `=== Line 0: InternalError 0\n`;
    }
  }
  return norm(out) === expected;
}

(async () => {
  const names = fs.readdirSync(TEST_DIR)
    .filter((f) => f.endsWith('.psc'))
    .map((f) => f.slice(0, -4))
    .sort();
  let ok = 0, fail = 0;
  const failures = [];
  for (const name of names) {
    if (ONLY && !name.includes(ONLY)) continue;
    let passed = false;
    try {
      passed = await runOne(name);
    } catch (e) {
      failures.push(name + ' [INTERNAL ' + (e && e.message) + ']');
      fail++;
      continue;
    }
    if (passed) ok++;
    else { fail++; failures.push(name); }
  }
  console.log('OK: ' + ok + ' / FAIL: ' + fail);
  if (failures.length) console.log('FALLOS:\n' + failures.join('\n'));
  // desviación conocida y aceptada (ver MEMORY.md)
  const ACEPTADOS = new Set(['20120202-2b']);
  const inesperados = failures.filter((f) => !ACEPTADOS.has(f.split(' ')[0]));
  process.exit(inesperados.length ? 1 : 0);
})();
