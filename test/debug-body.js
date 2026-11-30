'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n escribir foo1(2);\nFinAlgoritmo');
const foo1 = inter.subprocesos.get('FOO1');
inter.memoria = new C.Memoria(inter, inter.mainFunc);
inter.running = true;
(async () => {
	// emular evaluarFuncion manualmente
	const callerMemoria = inter.memoria;
	inter.memoria = new C.Memoria(inter, foo1);
	inter.memoria.escribirValor('A', C.DataValue.real(2));
	inter.memoria.definirTipo('A', C.VT_NUMERICA);
	console.log('ejecutando rango', foo1.line_start + 1, foo1.line_end - 1);
	await inter.ejecutarRango(foo1.line_start + 1, foo1.line_end - 1);
	console.log('despues: X =', JSON.stringify(inter.memoria.leerValor('X')));
	const ret = inter.memoria.leerValor(foo1.nombres[0]);
	console.log('ret:', ret.kind, ret.value);
})().catch(e => console.log('ERR:', e.message));
