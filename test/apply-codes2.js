'use strict';
const fs = require('fs');
const path = require('path');
function apply(file, reps) {
	const f = path.join(__dirname, '..', 'app', 'js', file);
	let s = fs.readFileSync(f, 'utf8');
	let n = 0;
	for (const [a, b] of reps) {
		if (s.includes(a)) { s = s.split(a).join(b); n++; }
		else console.log(file, 'NO ENCONTRADO:', JSON.stringify(a.slice(0, 70)));
	}
	fs.writeFileSync(f, s);
	console.log(file, 'reemplazos:', n, 'de', reps.length);
}
apply('engine-interp.js', [
	["this.runtimeError('Faltan subíndices para el arreglo (' + aux2 + ').');", "this.runtimeError('Faltan subíndices para el arreglo (' + aux2 + ').', 200);"],
	["this.runtimeError('La variable (' + aux2.substring(0, pp) + ') no es un arreglo.');", "this.runtimeError('La variable (' + aux2.substring(0, pp) + ') no es un arreglo.', 201);"],
	["this.runtimeError('No se puede modificar la variable ' + aux2);", "this.runtimeError('No se puede modificar la variable ' + aux2, 322);"],
	["if (!tvSet(tipo, tipo2)) this.runtimeError('No coinciden los tipos (' + aux2 + ').');", "if (!tvSet(tipo, tipo2)) this.runtimeError('No coinciden los tipos (' + aux2 + ').', 120);"],
	["this.runtimeError('No coinciden los tipos (' + aux2 + '), el valor ingresado debe ser un entero.');", "this.runtimeError('No coinciden los tipos (' + aux2 + '), el valor ingresado debe ser un entero.', 313);"],
	["if (!index.canBeReal()) this.runtimeError('No coinciden los tipos.');", "if (!index.canBeReal()) this.runtimeError('No coinciden los tipos.', 122);"],
	["this.runtimeError('Las dimensiones deben ser mayores a 0.');", "this.runtimeError('Las dimensiones deben ser mayores a 0.', 274);"],
	["if (this.memoria.haSidoUsada(name) || this.memoria.leerDims(name)) this.runtimeError('Identificador en uso.');", "if (this.memoria.haSidoUsada(name) || this.memoria.leerDims(name)) this.runtimeError('Identificador en uso.', 123);"],
	["this.runtimeError('La variable (' + aux2 + ') ya estaba definida.');", "this.runtimeError('La variable (' + aux2 + ') ya estaba definida.', 124);"],
	["if (!time.canBeReal()) this.runtimeError('La longitud del intervalo debe ser numérica.');", "if (!time.canBeReal()) this.runtimeError('La longitud del intervalo debe ser numérica.', 219);"],
	["if (!resIni.canBeReal()) this.runtimeError('No coinciden los tipos.');", "if (!resIni.canBeReal()) this.runtimeError('No coinciden los tipos.', 126);"],
	["if (!tvCanBe(tipoAux1, result.type)) this.runtimeError('No coinciden los tipos.');", "if (!tvCanBe(tipoAux1, result.type)) this.runtimeError('No coinciden los tipos.', 125);"],
	["if (tipoAux1.readOnly) this.runtimeError('No se puede modificar la variable ' + aux1);", "if (tipoAux1.readOnly) this.runtimeError('No se puede modificar la variable ' + aux1, 322);"],
	["this.runtimeError('No coinciden los tipos, el valor a asignar debe ser un entero.');", "this.runtimeError('No coinciden los tipos, el valor a asignar debe ser un entero.', 314);"],
	["if (!dims) this.runtimeError('La variable (' + aux2 + ') no es un arreglo.');", "if (!dims) this.runtimeError('La variable (' + aux2 + ') no es un arreglo.', 276);"],
	["this.runtimeError('La expresión del SEGUN debe ser de tipo numérica o caracter.');", "this.runtimeError('La expresión del SEGUN debe ser de tipo numérica o caracter.', 205);"],
	["this.runtimeError('Faltan subíndices para el arreglo (' + aux1 + ').');", "this.runtimeError('Faltan subíndices para el arreglo (' + aux1 + ').', 200);"],
	["this.runtimeError('La variable (' + aux1.substring(0, aux1.indexOf('(')) + ') no es un arreglo.');", "this.runtimeError('La variable (' + aux1.substring(0, aux1.indexOf('(')) + ') no es un arreglo.', 201);"],
]);
apply('engine-core.js', [
	["{ err('Raiz cuadrada de número negativo.'); return DataValue.empty(VT_NUMERICA); }", "{ err('Raiz cuadrada de número negativo.', 147); return DataValue.empty(VT_NUMERICA); }"],
	["{ err('Logaritmo de 0 o negativo.'); return DataValue.empty(VT_NUMERICA); }", "{ err('Logaritmo de 0 o negativo.', 148); return DataValue.empty(VT_NUMERICA); }"],
	["{ err('Argumento inválido para la función ASEN (debe estar en [-1;+1]).'); return DataValue.empty(VT_NUMERICA); }", "{ err('Argumento inválido para la función ASEN (debe estar en [-1;+1]).', 312); return DataValue.empty(VT_NUMERICA); }"],
	["{ err('Argumento inválido para la función ACOS (debe estar en [-1;+1]).'); return DataValue.empty(VT_NUMERICA); }", "{ err('Argumento inválido para la función ACOS (debe estar en [-1;+1]).', 312); return DataValue.empty(VT_NUMERICA); }"],
	["{ err('Azar de 0 o negativo.'); return DataValue.empty(VT_NUMERICA_ENTERA); }", "{ err('Azar de 0 o negativo.', 306); return DataValue.empty(VT_NUMERICA_ENTERA); }"],
	["{ err(`La cadena (\"${s}\") no representa un número.`); return DataValue.empty(VT_NUMERICA); }", "{ err(`La cadena (\"${s}\") no representa un número.`, 311); return DataValue.empty(VT_NUMERICA); }"],
]);
