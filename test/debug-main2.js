'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n escribir foo1(2);\nFinAlgoritmo');
inter.memoria = new C.Memoria(inter, inter.mainFunc);
inter.running = true;
(async () => {
	const r = await V.evaluarExpr(inter, 'FOO1(2)');
	console.log('FOO1(2) dentro de main =>', r.kind, r.value);
})();
