/* Ejecuta cada test en un proceso hijo con timeout duro */
'use strict';
const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const TEST_DIR = path.join(__dirname, '..', 'pseint-src', 'test');
const files = fs.readdirSync(TEST_DIR).filter(f => f.endsWith('.psc')).sort();
let pass = 0, fail = 0;
const failures = [];
for (const f of files) {
	const name = f.replace(/\.psc$/, '');
	try {
		const out = execFileSync(process.execPath, [path.join(__dirname, 'run-one.js'), name], { timeout: 6000, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'] });
		if (out.trim() === 'PASS') pass++;
		else { fail++; failures.push({ name, info: out.trim().slice(0, 400) }); }
	} catch (e) {
		fail++;
		failures.push({ name, info: 'TIMEOUT/CRASH: ' + String(e.message).slice(0, 200) });
	}
}
console.log(`\n===== ${pass} OK, ${fail} fallos de ${files.length} =====`);
for (const r of failures) console.log('FALLO:', r.name, '::', r.info.replace(/\n/g, ' | '));
