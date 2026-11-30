'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => {}, input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load("proceso test\n a<-'hola'\n finproceso");
(async () => {
	inter.memoria = new C.Memoria(inter, inter.mainFunc);
	inter.running = true;
	await inter.execAsignar({ text: "ASIGNAR A<-('hola');", userLine: 2 });
	// simular comparar paso a paso
	const expr = '(A)=(2)';
	// quitar paréntesis externos
	const o1 = { v: 0 }, o2 = { v: expr.length - 1 };
	const pos = V.buscarOperador(expr, o1, o2);
	console.log('buscarOperador:', pos, 'char:', expr[pos], 'p1:', o1.v, 'p2:', o2.v);
	const td1 = V.determinarTipo(inter, expr, o1.v, pos - 1);
	const td2 = V.determinarTipo(inter, expr, pos + 2, o2.v);
	console.log('td1:', JSON.stringify(td1), 'td2:', JSON.stringify(td2));
	const r = await V.evaluarExpr(inter, expr);
	console.log('eval =>', r.kind, r.value, JSON.stringify(r.type));
	// llamar comparar directamente
	try {
		const rc = await V.evaluar(inter, expr, o1.v, o2.v, null);
		console.log('comparar =>', rc.kind, rc.value);
	} catch (e) { console.log('comparar ERR:', e.message); }
})().catch(e => console.log('ERR:', e.message));
