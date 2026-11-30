'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const V = require('../app/js/engine-eval.js');
const C = require('../app/js/engine-core.js');
const inter = new Interpreter({ output: t => {}, input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('Algoritmo Main\n x <- 1;\nFinAlgoritmo');
inter.memoria = new C.Memoria(inter, inter.mainFunc);
inter.running = true;
inter.memoria.escribirValor('A', C.DataValue.real(2));
inter.memoria.definirTipo('A', C.VT_NUMERICA);
(async () => {
	const node = { text: 'ASIGNAR X<-(2*A;);', userLine: 2 };
	console.log('aux2 debug:');
	const cadena = node.text.substring(9);
	const tmp1 = cadena.indexOf('<-');
	const aux1test = cadena.substring(0, tmp1);
	console.log('cadena:', JSON.stringify(cadena), 'tmp1:', tmp1, 'aux1:', JSON.stringify(aux1test));
	let aux2 = cadena.substring(tmp1 + 3);
	console.log('aux2 crudo:', JSON.stringify(aux2));
	let depth = 1, end = 0;
	for (end = 0; end < aux2.length; end++) {
		const c = aux2[end];
		if (c === "'") { end++; while (end < aux2.length && aux2[end] !== "'") end++; continue; }
		if (c === '(') depth++;
		else if (c === ')') { depth--; if (depth === 0) break; }
	}
	aux2 = aux2.substring(0, end);
	if (aux2.endsWith(';')) aux2 = aux2.substring(0, aux2.length - 1);
	console.log('aux2 limpio:', JSON.stringify(aux2));
	const r = await V.evaluarExpr(inter, aux2);
	console.log('eval =>', r.kind, r.value, 'isOk:', r.isOk());
	const orig = inter.memoria.escribirValor.bind(inter.memoria);
	inter.memoria.escribirValor = (n, v) => { console.log('escribirValor llamado con', n, JSON.stringify(v)); orig(n, v); };
	try { await inter.execAsignar(node); } catch (e) { console.log('EXC:', e.constructor.name, e.message); }
	console.log('X =', JSON.stringify(inter.memoria.leerValor('X')));
})().catch(e => console.log('ERR:', e.message, e.stack));
