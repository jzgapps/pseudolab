'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const inter = new Interpreter({ output: t => {}, input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
(async () => {
	await inter.load('Proceso A\na<-"hola";\nescribir a*3;\nfinproceso');
	inter.memoria = inter.mainFunc.memoria; inter.running = false;
	const td1 = V.determinarTipo(inter, 'A*3', 0, 0);
	const td2 = V.determinarTipo(inter, 'A*3', 2, 2);
	console.log('td1:', JSON.stringify(td1), 'td2:', JSON.stringify(td2));
	const E = require('../app/js/engine-core.js');
	console.log('td1==numerica:', E.tvEq(td1, E.VT_NUMERICA));
	console.log('aplicarTipo A<-num:', V.aplicarTipo(inter, 'A*3', 0, 0, E.VT_NUMERICA));
	console.log('tipo A despues:', JSON.stringify(inter.memoria.leerTipo('A')));
})();
