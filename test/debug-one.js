'use strict';
const fs = require('fs');
const path = require('path');
const { Interpreter } = require('../app/js/engine-interp.js');

const file = process.argv[2];
const src = fs.readFileSync(path.join(__dirname, '..', 'pseint-src', 'test', file + '.psc'), 'latin1');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
(async () => {
try {
	await inter.load(src);
	console.log('--- programa parseado:');
	inter.programa.lines.forEach((l, i) => console.log(i, l.type, JSON.stringify(l.text)));
	console.log('--- subprocesos:', [...inter.subprocesos.keys()], 'main:', inter.mainProcessName, 'mainFunc:', inter.mainFunc && inter.mainFunc.line_start, inter.mainFunc && inter.mainFunc.line_end);
	console.log('--- run:');
	if (inter.parseErrors.length) { console.log('PARSE ERRS:', JSON.stringify(inter.parseErrors)); return; }
	await inter.run().then(() => console.log('fin ok')).catch(e => console.log('RUN ERR:', e.message, 'linea', e.linea));
} catch (e) {
	console.log('PARSE ERR:', e.message, 'linea', e.linea);
}
})();
