'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nSubAlgoritmo foo2(a)\n escribir 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n foo2(foo1(2));\nFinAlgoritmo');
inter.memoria = new (require('../app/js/engine-core.js').Memoria)(inter, inter.mainFunc);
inter.running = true;
(async () => {
	try {
		const f1 = await V.evaluarExpr(inter, 'FOO1(2)');
		console.log('FOO1(2):', f1.kind, f1.value);
		const f2 = await V.evaluarExpr(inter, 'FOO2(4)');
		console.log('FOO2(4):', f2.kind, f2.value);
		const r = await V.evaluarExpr(inter, 'FOO2(FOO1(2))');
		console.log('resultado:', r.kind, r.value);
	} catch (e) { console.log('ERR:', e.message); }
})();
