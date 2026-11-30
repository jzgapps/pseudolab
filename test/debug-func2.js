'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n escribir 0;\nFinAlgoritmo');
const foo1 = inter.subprocesos.get('FOO1');
console.log('FOO1 nombres:', foo1.nombres, 'line_start:', foo1.line_start, 'line_end:', foo1.line_end, 'tipoRet:', JSON.stringify(foo1.tipos[0]));
inter.memoria = new C.Memoria(inter, inter.mainFunc);
inter.running = true;
(async () => {
	const r = await V.evaluarFuncion(inter, foo1, '(2)', null, true);
	console.log('evaluarFuncion =>', r.kind, r.value, JSON.stringify(r.type));
})();
