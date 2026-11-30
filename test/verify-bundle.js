'use strict';
// Verifica que el asar empaquetado contenga los fixes de la UI
const asar = require('../electron/node_modules/@electron/asar');
const fs = require('fs');
const os = require('os');
const path = require('path');

const AR = path.join(__dirname, '..', 'electron', 'dist', 'win-unpacked', 'resources', 'app.asar');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'plverify-'));
asar.extractAll(AR, tmp);

const read = (p) => fs.readFileSync(path.join(tmp, p), 'utf8');
const appjs = read(path.join('app', 'js', 'app.js'));
const css = read(path.join('app', 'css', 'style.css'));
const html = read(path.join('app', 'index.html'));

const checks = {
	'stopExecution (Detener durante Leer)': appjs.includes('stopExecution'),
	'F9/Ctrl+S globales en document': appjs.includes("document.addEventListener('keydown'"),
	'gutter con join (numeración vertical)': appjs.includes('g.join'),
	'white-space: pre en #gutter': /#gutter\s*\{[^}]*white-space:\s*pre/.test(css),
	'favicon en index.html': html.includes('favicon.png'),
	'motores empaquetados': fs.existsSync(path.join(tmp, 'app', 'js', 'engine-parser.js')),
	'ejemplos empaquetados': fs.existsSync(path.join(tmp, 'examples', 'hola_mundo.psc')),
	'icono empaquetado': fs.existsSync(path.join(tmp, 'icon.ico')),
};

let ok = true;
for (const [k, v] of Object.entries(checks)) {
	console.log((v ? 'OK   ' : 'FALLO') + ' ' + k);
	if (!v) ok = false;
}
fs.rmSync(tmp, { recursive: true, force: true });
process.exit(ok ? 0 : 1);
