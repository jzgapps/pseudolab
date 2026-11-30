'use strict';
// Verifica que el asar empaquetado contenga los fixes de la UI
const asar = require('../electron/node_modules/@electron/asar');
const fs = require('fs');
const os = require('os');
const path = require('path');
const tmp = path.join(os.tmpdir(), 'plverify');
fs.mkdirSync(tmp, { recursive: true });
const AR = 'dist/win-unpacked/resources/app.asar';
process.chdir(path.join(__dirname, '..', 'electron'));
for (const f of ['\\app\\js\\app.js', '\\app\\css\\style.css']) {
	try {
		const data = asar.extractFile(AR, f);
		fs.writeFileSync(path.join(tmp, path.basename(f)), data);
		console.log('extraido:', f);
	} catch (e) { console.log('FALLO:', f, e.message); process.exit(1); }
}
const appjs = fs.readFileSync(path.join(tmp, 'app.js'), 'utf8');
console.log('stopExecution:', appjs.includes('stopExecution'));
console.log('F9 global:', appjs.includes("document.addEventListener('keydown'"));
console.log('gutter join:', appjs.includes("g.join"));
const css = fs.readFileSync(path.join(tmp, 'style.css'), 'utf8');
console.log('gutter pre:', /#gutter\s*\{[^}]*white-space:\s*pre/.test(css));
