'use strict';
const fs = require('fs');
const path = require('path');
const f = path.join(__dirname, '..', 'app', 'js', 'engine-parser.js');
let s = fs.readFileSync(f, 'utf8');
const reps = [
	["err('ENTONCES mal colocado.');", "err('ENTONCES mal colocado.', 1);"],
	["err('SINO mal colocado.');", "err('SINO mal colocado.', 2);"],
	["err('DE OTRO MODO mal colocado.');", "err('DE OTRO MODO mal colocado.', 321);"],
	["err(sub ? 'FINSUBPROCESO mal colocado.' : 'FINPROCESO mal colocado.');", "err(sub ? 'FINSUBPROCESO mal colocado.' : 'FINPROCESO mal colocado.', 308);"],
	["err('Opción fuera de SEGUN.');", "err('Opción fuera de SEGUN.', 241);"],
	["err('Parámetro nulo.');", "err('Parámetro nulo.', 31);"],
	["err('Se esperaba <opción>:.');", "err('Se esperaba <opción>:.', 33);"],
	["err('Instrucción fuera de proceso/subproceso.');", "err('Instrucción fuera de proceso/subproceso.', 43);"],
	["err('Faltan parámetros.');", "err('Faltan parámetros.', 0);"], // se ajusta por contexto abajo
	["err('Falta tipo de dato o tipo no válido.');", "err('Falta tipo de dato o tipo no válido.', 46);"],
	["err('Identificador no válido (' + nombre + ').');", "err('Identificador no válido (' + nombre + ').', 48);"],
	["err('No debe utilizar subíndices (' + nombre.substring(0, nombre.indexOf('(')) + ').');", "err('No debe utilizar subíndices (' + nombre.substring(0, nombre.indexOf('(')) + ').', 212);"],
	["err('Falta unidad o unidad desconocida.');", "err('Falta unidad o unidad desconocida.', 218);"],
	["err('Faltan subíndices.');", "err('Faltan subíndices.', 58);"],
	["err('Se esperaba asignación.');", "err('Se esperaba asignación.', 72);"],
	["err('Se esperaba DE o EN.');", "err('Se esperaba DE o EN.', 260);"],
	["err('Asignación incompleta.');", "err('Asignación incompleta.', 85);"],
	["err('Identificador no válido (' + vname + ').');", "err('Identificador no válido (' + vname + ').', 86);"],
	["err('Falta la condición en la estructura Si-Entonces.');", "err('Falta la condición en la estructura Si-Entonces.', 90);"],
	["err('Falta la condición en la estructura Repetir.');", "err('Falta la condición en la estructura Repetir.', 93);"],
	["err('Falta la variable/expresión de control en la estructura Segun.');", "err('Falta la variable/expresión de control en la estructura Segun.', 96);"],
	["err('Falta la condición en la estructura Mientras.');", "err('Falta la condición en la estructura Mientras.', 101);"],
	["err('La instrucción no debe tener parámetros.');", "err('La instrucción no debe tener parámetros.', 105);"],
	["err('La función retorna un valor, debe ser parte de una expresión (' + fname + ').');", "err('La función retorna un valor, debe ser parte de una expresión (' + fname + ').', 310);"],
	["else err('FINSEGUN mal colocado.');", "else err('FINSEGUN mal colocado.', 107);"],
	["else err('FINPARA mal colocado.');", "else err('FINPARA mal colocado.', 108);"],
	["else err('FINMIENTRAS mal colocado.');", "else err('FINMIENTRAS mal colocado.', 109);"],
	["else err('FINSI mal colocado.');", "else err('FINSI mal colocado.', 110);"],
	["else err(it === IT.MIENTRASQUE ? 'MIENTRAS QUE mal colocado.' : 'HASTA QUE mal colocado.');", "else err(it === IT.MIENTRASQUE ? 'MIENTRAS QUE mal colocado.' : 'HASTA QUE mal colocado.', it === IT.MIENTRASQUE ? 270 : 111);"],
];
let n = 0;
for (const [a, b] of reps) {
	if (s.includes(a)) { s = s.split(a).join(b); n++; }
	else console.log('NO ENCONTRADO:', JSON.stringify(a.slice(0, 70)));
}
fs.writeFileSync(f, s);
console.log('reemplazos:', n, 'de', reps.length);
