'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const src = process.argv.slice(2).join(' ').replace(/\\n/g, '\n');
const inter = new Interpreter({ output: t => process.stdout.write(JSON.stringify(t) + ' '), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
(async () => {
try {
	await inter.load(src);
	if (inter.parseErrors.length) { console.log(' PARSEERRS:', JSON.stringify(inter.parseErrors)); return; }
	await inter.run().then(() => console.log(' ok')).catch(e => console.log(' RUNERR:', e.message, 'linea', e.linea));
} catch (e) { console.log('PARSEERR:', e.message, 'linea', e.linea); }
})();
