'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nSubAlgoritmo foo2(a)\n escribir 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n foo2(foo1(2));\nFinAlgoritmo');
console.log('subprocesos:', [...inter.subprocesos.entries()].map(([k, f]) => k + '(args=' + f.cant_arg + ',ret=' + JSON.stringify(f.tipos[0]) + ',start=' + f.line_start + ',end=' + f.line_end + ')'));
inter.memoria = new (require('../app/js/engine-core.js').Memoria)(inter, inter.mainFunc);
inter.running = true;
(async () => {
	const r = await V.evaluarExpr(inter, 'FOO1(2)');
	console.log('FOO1(2) =>', r && r.kind, r && r.value, JSON.stringify(r && r.type));
	const r2 = await V.evaluarExpr(inter, 'FOO2(FOO1(2))');
	console.log('FOO2(FOO1(2)) =>', r2 && r2.kind, r2 && r2.value);
})().catch(e => console.log('ERR:', e.message));
