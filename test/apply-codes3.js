'use strict';
const fs = require('fs');
const path = require('path');
const f = path.join(__dirname, '..', 'app', 'js', 'engine-parser.js');
let s = fs.readFileSync(f, 'utf8');
const reps = [
	["err('Falta operador (antes de la cadena de caracteres).');", "err('Falta operador (antes de la cadena de caracteres).', 304);"],
	["else err('Falta cerrar comillas.');", "else err('Falta cerrar comillas.', 37);"],
	["{ err('Falta operando (antes de ' + word + ').'); out += ' '; continue; }", "{ err('Falta operando (antes de ' + word + ').', 237); out += ' '; continue; }"],
	["{ err('Falta operando (despues de ' + cadena[i - 1] + ').'); out += ' '; continue; }", "{ err('Falta operando (despues de ' + cadena[i - 1] + ').', 224); out += ' '; continue; }"],
	["else err('Falta operador o coma entre operandos.');", "else err('Falta operador o coma entre operandos.', 225);"],
	["if (act === ':' && !allowColon) err('Operador no válido (:).');", "if (act === ':' && !allowColon) err('Operador no válido (:).', 226);"],
	["if (w === W_OPERATOR) err('Falta operando (antes de ' + act + ').');", "if (w === W_OPERATOR) err('Falta operando (antes de ' + act + ').', 227);"],
	["if (w === W_OPERATOR) err('Falta operador.');", "if (w === W_OPERATOR) err('Falta operador.', 228);"],
	["else if (w === W_NULL && wext === 'comma') err('Parámetro nulo.');", "else if (w === W_NULL && wext === 'comma') err('Parámetro nulo.', 3);"],
	["if (w === W_OPERAND && wext !== 'id') err('Falta operador.');", "if (w === W_OPERAND && wext !== 'id') err('Falta operador.', 229);"],
	["if (w === W_OPERATOR) err(\"Falta operando (antes de ')').\");", "if (w === W_OPERATOR) err(\"Falta operando (antes de ')').\", 230);"],
	["else if (wext === 'string') err('Falta operador (despues de la cadena de caracteres).');", "else if (wext === 'string') err('Falta operador (despues de la cadena de caracteres).', 305);"],
	["else if (wext === 'expr') err(\"Falta operador (despues de ')').\");", "else if (wext === 'expr') err(\"Falta operador (despues de ')').\", 239);"],
	["else if (wext !== 'number_int') { err('Constante numérica no válida.'); }", "else if (wext !== 'number_int') { err('Constante numérica no válida.', 231); }"],
	["if (wext === 'string') err('Falta operando (después de cadena de texto).');", "if (wext === 'string') err('Falta operando (después de cadena de texto).', 233);"],
	["else if (wext === 'expr') err(\"Falta operando (posiblemente después de ')').\");", "else if (wext === 'expr') err(\"Falta operando (posiblemente después de ')').\", 307);"],
	["else err('Constante numérica no válida.');", "else err('Constante numérica no válida.', 238);"],
	["if (w !== W_OPERAND) { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').'); }", "if (w !== W_OPERAND) { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').', 234); }"],
	["if (w === W_OPERATOR && wext === 'aritmetic') { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').'); }", "if (w === W_OPERATOR && wext === 'aritmetic') { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').', 235); }"],
	["err('Caracter no válido (' + act + ').');", "err('Caracter no válido (' + act + ').', 68);"],
	["if (w === W_OPERATOR) err('Falta operando al final de la expresión');", "if (w === W_OPERATOR) err('Falta operando al final de la expresión', 236);"],
	["if (parentesis < 0) err('Se cerraron paréntesis o corchetes demás.');", "if (parentesis < 0) err('Se cerraron paréntesis o corchetes demás.', 35);"],
	["if (parentesis > 0) err('Falta cerrar paréntesis o corchete.');", "if (parentesis > 0) err('Falta cerrar paréntesis o corchete.', 36);"],
	["if (comillas) err('Falta cerrar comillas.');", "if (comillas) err('Falta cerrar comillas.', 37);"],
];
let n = 0;
for (const [a, b] of reps) {
	if (s.includes(a)) { s = s.split(a).join(b); n++; }
	else console.log('NO ENCONTRADO:', JSON.stringify(a.slice(0, 70)));
}
fs.writeFileSync(f, s);
console.log('reemplazos:', n, 'de', reps.length);
