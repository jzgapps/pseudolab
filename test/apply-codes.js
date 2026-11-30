'use strict';
// Aplica códigos de error originales (new_evaluar.cpp) a engine-eval.js
const fs = require('fs');
const path = require('path');
const f = path.join(__dirname, '..', 'app', 'js', 'engine-eval.js');
let s = fs.readFileSync(f, 'utf8');
const reps = [
	["err('El subproceso (' + (func.id || '') + ') no devuelve ningún valor.');", "err('El subproceso (' + (func.id || '') + ') no devuelve ningún valor.', 278);"],
	["err('Cantidad de argumentos incorrecta para el subproceso (' + (func.id || '') + ')');", "err('Cantidad de argumentos incorrecta para el subproceso (' + (func.id || '') + ')', 279);"],
	["err('Tipo de dato incorrecto en el argumento ' + (i + 1) + ' (' + argumentos.substring(p1, p2 + 1) + ')');", "err('Tipo de dato incorrecto en el argumento ' + (i + 1) + ' (' + argumentos.substring(p1, p2 + 1) + ')', 280);"],
	["err('Los arreglos solo pueden pasarse a subprocesos/funciones por referencia (' + argActual + ')');", "err('Los arreglos solo pueden pasarse a subprocesos/funciones por referencia (' + argActual + ')', 281);"],
	["err('No puede utilizar una expresión en un pasaje por referencia (' + argActual + ')');", "err('No puede utilizar una expresión en un pasaje por referencia (' + argActual + ')', 268);"],
	["err('La función espera un único valor, pero recibe un arreglo (' + argVals[i].asString() + ')');", "err('La función espera un único valor, pero recibe un arreglo (' + argVals[i].asString() + ')', 282);"],
	["err('El identificador ' + str.substring(0, pp) + ' no corresponde a un arreglo o subproceso');", "err('El identificador ' + str.substring(0, pp) + ' no corresponde a un arreglo o subproceso', 202);"],
	["err('Cantidad de índices incorrecta para el arreglo (' + nombre + ')');", "err('Cantidad de índices incorrecta para el arreglo (' + nombre + ')', 300);"],
	["err('Subíndice no entero (' + ret.forUser() + ')');", "err('Subíndice no entero (' + ret.forUser() + ')', 301);"],
	["{ err('Subíndice (' + ret.forUser() + ') fuera de rango (0...' + (adims[i + 1] - 1) + ')'); return false; }", "{ err('Subíndice (' + ret.forUser() + ') fuera de rango (0...' + (adims[i + 1] - 1) + ')', 302); return false; }"],
	["{ err('Subíndice (' + ret.forUser() + ') fuera de rango (1...' + adims[i + 1] + ')'); return false; }", "{ err('Subíndice (' + ret.forUser() + ') fuera de rango (1...' + adims[i + 1] + ')', 303); return false; }"],
	["{ err('Se esperaba solo una expresión'); return DataValue.error(); }", "{ err('Se esperaba solo una expresión', 284); return DataValue.error(); }"],
	["{ err('Faltan parámetros para la función (' + nombre + ')'); return DataValue.error(); }", "{ err('Faltan parámetros para la función (' + nombre + ')', 286); return DataValue.error(); }"],
	["{ err('Faltan subíndices para el arreglo (' + nombre + ')'); return DataValue.error(); }", "{ err('Faltan subíndices para el arreglo (' + nombre + ')', 220); return DataValue.error(); }"],
	["{ err('Identificador no válido (' + nombre + ')'); return DataValue.error(); }", "{ err('Identificador no válido (' + nombre + ')', 287); return DataValue.error(); }"],
	["err('No coinciden los tipos (|/O, &/Y). Los operandos deben ser lógicos.');", "err('No coinciden los tipos (|/O, &/Y). Los operandos deben ser lógicos.', 289);"],
	["if (p2a > p2) err('Falta operando para la negación (~/NO).');", "if (p2a > p2) err('Falta operando para la negación (~/NO).', 290);"],
	["err('No coinciden los tipos (~ o NO). El operando debe ser lógico.');", "err('No coinciden los tipos (~ o NO). El operando debe ser lógico.', 291);"],
	["err('No coinciden los tipos (+). Los operandos deben ser numéricos o caracter.');", "err('No coinciden los tipos (+). Los operandos deben ser numéricos o caracter.', 293);"],
	["err('No coinciden los tipos (+, -, *, /, ^, % o MOD). Los operandos deben ser numéricos.');", "err('No coinciden los tipos (+, -, *, /, ^, % o MOD). Los operandos deben ser numéricos.', 213);"],
	["{ err('División por cero'); return DataValue.error(); }", "{ err('División por cero', 296); return DataValue.error(); }"],
	["{ err('El segundo operando para el operador MOD no puede ser cero'); return DataValue.error(); }", "{ err('El segundo operando para el operador MOD no puede ser cero', 316); return DataValue.error(); }"],
	["err('Los operandos para el operador MOD deben ser enteros');", "err('Los operandos para el operador MOD deben ser enteros', 298);"],
	["err('No coinciden los tipos (<, >, <= o >=). Los operandos no deben ser lógicos.');", "err('No coinciden los tipos (<, >, <= o >=). Los operandos no deben ser lógicos.', 292);"],
	["err('No coinciden los tipos (<, >, <=, >=, <> o =). No se puede comparar variables o expresiones de distinto tipo.');", "err('No coinciden los tipos (<, >, <=, >=, <> o =). No se puede comparar variables o expresiones de distinto tipo.', 207);"],
];
let n = 0;
for (const [a, b] of reps) {
	if (s.includes(a)) { s = s.split(a).join(b); n++; }
	else console.log('NO ENCONTRADO:', JSON.stringify(a.slice(0, 60)));
}
fs.writeFileSync(f, s);
console.log('reemplazos:', n, 'de', reps.length);
