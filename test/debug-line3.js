'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => {}, input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load("proceso test\n a<-'hola'\n segun a hacer\n  2: escribir 2;\n finsegun\nfinproceso");
(async () => {
	inter.memoria = new C.Memoria(inter, inter.mainFunc);
	inter.running = true;
	await inter.execAsignar({ text: "ASIGNAR A<-('hola');", userLine: 2 });
	console.log('A despues:', JSON.stringify(inter.memoria.leer('A')));
	console.log('tipo de A:', JSON.stringify(inter.memoria.leerTipo('A')));
	const r = await V.evaluarExpr(inter, '(A)=(2)');
	console.log('(A)=(2) =>', r.kind, r.value, JSON.stringify(r.type));
})().catch(e => console.log('ERR:', e.message));
