/* Runner de la suite PSeInt sobre el binario Rust (pseudolab-cli).
 * Mismo contrato que test/run-all.js: lee .psc/.out en latin1 (\r\n -> \n),
 * aplica .arg (--input=..., flags con comillas literales), compara byte a byte.
 *
 * Uso:  node test/run-rust.js [TEST_DIR] [EXE] [filtro]
 * Por defecto usa ../pseint-src/test y ../rust/target/debug/pseudolab-cli.exe
 */
'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const TEST_DIR = process.argv[2] || path.resolve(__dirname, '..', 'pseint-src', 'test');
const EXE = process.argv[3] || path.resolve(__dirname, '..', 'rust', 'target', 'debug', 'pseudolab-cli.exe');
const ONLY = process.argv[4];

const names = fs.readdirSync(TEST_DIR).filter(f => f.endsWith('.psc')).map(f => f.slice(0, -4)).sort();
let ok = 0, fail = 0;
const failures = [];
for (const name of names) {
  if (ONLY && !name.includes(ONLY)) continue;
  const outPath = path.join(TEST_DIR, name + '.out');
  const argPath = path.join(TEST_DIR, name + '.arg');
  let expected = fs.existsSync(outPath) ? fs.readFileSync(outPath) : Buffer.alloc(0);
  const argv = [path.join(TEST_DIR, name + '.psc')];
  if (fs.existsSync(argPath)) {
    const raw = fs.readFileSync(argPath, 'latin1');
    const re = /--([a-z_-]+)=("[^"]*"|[^\s]*)/g; let m;
    while ((m = re.exec(raw)) !== null) {
      // las comillas son literales (igual que run-one.js)
      argv.push('--' + m[1] + '=' + m[2]);
    }
  }
  let got;
  try {
    got = execFileSync(EXE, argv, { timeout: 60000, maxBuffer: 16 * 1024 * 1024 });
  } catch (e) {
    got = e.stdout || Buffer.alloc(0);
    if (!got.length) {
      fail++;
      failures.push(name + ' [CRASH/ERR ' + (e.status || e.code) + ']');
      continue;
    }
  }
  const norm = (b) => b.toString('latin1').replace(/\r\n/g, '\n');
  if (norm(got) === norm(expected)) { ok++; }
  else { fail++; failures.push(name); }
}
// Desviacion conocida y aceptada (ver README/MEMORY): el codigo fuente de
// PSeInt emite un error extra que el .out no registra.
const ACEPTADOS = new Set(['20120202-2b']);
console.log('OK: ' + ok + ' / FAIL: ' + fail);
if (failures.length) console.log('FALLOS:\n' + failures.join('\n'));
const inesperados = failures.filter(f => !ACEPTADOS.has(f.split(' ')[0]));
process.exit(inesperados.length ? 1 : 0);