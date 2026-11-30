'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const inter = new Interpreter({ output: t => {}, input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
(async () => {
	await inter.load('Proceso A\na<-"hola";\nescribir a*3;\nfinproceso');
	console.log('parseErrors:', JSON.stringify(inter.parseErrors));
	console.log('tipo A:', JSON.stringify(inter.mainFunc.memoria.leerTipo('A')));
	inter.memoria = inter.mainFunc.memoria; inter.running = false;
	try {
		const r = await inter.evaluarEstatico('A*3', undefined, 3);
		console.log('static A*3 =>', r.kind, r.value, JSON.stringify(r.type));
	} catch (e) { console.log('static ERR:', e.message, 'code', e.code); }
})();
