/* ============================================================
 * PseudoLab - Parser (SynCheck del PSeInt original)
 * Normalización de líneas, detección de instrucciones,
 * condiciones coloquiales, validación de operadores.
 * ============================================================ */
'use strict';

(function () {
	const E = (typeof module !== 'undefined' && module.exports) ? require('./engine-core.js') : window.PseudoCore;
	const V = (typeof module !== 'undefined' && module.exports) ? require('./engine-eval.js') : window.PseudoEval;

	const { tvClone, tvSet, tvIsOk, tvIsKnown, tvEq, tvCanBe, VT_LOGICA, VT_NUMERICA, VT_CARACTER, VT_DESCONOCIDO, VT_CARACTER_O_NUMERICA, VT_NUMERICA_ENTERA,
		esLetra, toUpperEsp, parteDePalabra, firstWord, leftCompare, rightCompare, fixAcentos, trimEsp,
		pseudoFind, palabraReservada, PSeIntError, Funcion, guestTipo, rightCompareFix } = E;

	/* ---------- condiciones coloquiales (SynCheckAux2) ---------- */
	function getColoquialConditions() {
		// NOTA: Aux1 convierte O→| antes, por eso las formas con O usan | (como el original)
		return [
			{ cond: 'ES ENTERO ', pre: '(', rep: ')=TRUNC(', post: '<PRE>)', binary: false },
			{ cond: 'ES ENTERA ', pre: '(', rep: ')=TRUNC(', post: '<PRE>)', binary: false },
			{ cond: 'ES MENOR A ', pre: '(', rep: ')<(', post: ')' },
			{ cond: 'ES MENOR QUE ', pre: '(', rep: ')<(', post: ')' },
			{ cond: 'ES MAYOR A ', pre: '(', rep: ')>(', post: ')' },
			{ cond: 'ES MAYOR QUE ', pre: '(', rep: ')>(', post: ')' },
			{ cond: 'ES IGUAL | MAYOR A ', pre: '(', rep: ')>=(', post: ')' },
			{ cond: 'ES IGUAL | MAYOR QUE ', pre: '(', rep: ')>=(', post: ')' },
			{ cond: 'ES IGUAL | MENOR A ', pre: '(', rep: ')<=(', post: ')' },
			{ cond: 'ES IGUAL | MENOR QUE ', pre: '(', rep: ')<=(', post: ')' },
			{ cond: 'ES MAYOR | IGUAL A ', pre: '(', rep: ')>=(', post: ')' },
			{ cond: 'ES MAYOR | IGUAL QUE ', pre: '(', rep: ')>=(', post: ')' },
			{ cond: 'ES MENOR | IGUAL A ', pre: '(', rep: ')<=(', post: ')' },
			{ cond: 'ES MENOR | IGUAL QUE ', pre: '(', rep: ')<=(', post: ')' },
			{ cond: 'ES IGUAL A ', pre: '(', rep: ')=(', post: ')' },
			{ cond: 'ES IGUAL QUE ', pre: '(', rep: ')=(', post: ')' },
			{ cond: 'ES DISTINTO A ', pre: '(', rep: ')<>(', post: ')' },
			{ cond: 'ES DISTINTO DE ', pre: '(', rep: ')<>(', post: ')' },
			{ cond: 'ES DISTINTA A ', pre: '(', rep: ')<>(', post: ')' },
			{ cond: 'ES DISTINTA DE ', pre: '(', rep: ')<>(', post: ')' },
			{ cond: 'ES PAR ', pre: '(', rep: ')%2=0 ', post: '', binary: false },
			{ cond: 'ES IMPAR ', pre: '(', rep: ')%2=1 ', post: '', binary: false },
			{ cond: 'ES POSITIVO ', pre: '(', rep: ')>0 ', post: '', binary: false },
			{ cond: 'ES POSITIVA ', pre: '(', rep: ')>0 ', post: '', binary: false },
			{ cond: 'ES NEGATIVO ', pre: '(', rep: ')<0 ', post: '', binary: false },
			{ cond: 'ES NEGATIVA ', pre: '(', rep: ')<0 ', post: '', binary: false },
			{ cond: 'ES CERO ', pre: '(', rep: ')=0 ', post: '', binary: false },
			{ cond: 'ES DIVISIBLE POR ', pre: '(', rep: ') % (', post: ')=0' },
			{ cond: 'ES MULTIPLO DE ', pre: '(', rep: ') % (', post: ')=0' },
			{ cond: 'ES ', pre: '(', rep: ')=(', post: ')' },
		];
	}

	function synCheckAux2(cadena, onError) { // reescribir condiciones coloquiales
		if (!cadena.length) return cadena;
		if (cadena[cadena.length - 1] !== ' ') cadena += ' ';
		// agregar espacio tras , y ;
		let out = '';
		for (let y = 0; y < cadena.length; y++) {
			const ch = cadena[y];
			if (ch === "'" || ch === '"') {
				out += ch;
				y++;
				while (y < cadena.length && cadena[y] !== "'" && cadena[y] !== '"') { out += cadena[y]; y++; }
				if (y < cadena.length) out += cadena[y];
				continue;
			}
			if (y > 0 && (ch === ',' || ch === ';') && cadena[y - 1] !== ' ') out += ' ';
			out += ch;
		}
		cadena = out;
		const lista = getColoquialConditions();
		for (let y = 0; y < cadena.length; y++) {
			const ch = cadena[y];
			if (ch === "'" || ch === '"') {
				y++;
				while (y < cadena.length && cadena[y] !== "'" && cadena[y] !== '"') y++;
				continue;
			}
			if (y + 2 >= cadena.length || (y > 0 && cadena[y - 1] !== ' ' && cadena[y - 1] !== ',') || ch !== 'E' || cadena[y + 1] !== 'S' || cadena[y + 2] !== ' ') continue;
			let cual = -1;
			for (let j = 0; j < lista.length; j++) {
				if (cadena.substring(y, y + lista[j].cond.length) === lista[j].cond) { cual = j; break; }
			}
			if (cual === -1) continue;
			let negate = (y >= 2 && cadena[y - 2] === '~');
			if (negate) { cadena = cadena.substring(0, y - 2) + cadena.substring(y); y -= 2; }
			const col = lista[cual];
			cadena = cadena.substring(0, y) + col.rep + cadena.substring(y + col.cond.length);
			// buscar operando anterior
			let pre = '';
			{
				let parentesis = 0, yold = y, com = false;
				y--;
				while (y >= 0 && ((parentesis > 0 || com) || (cadena[y] !== '&' && cadena[y] !== ',' && cadena[y] !== '|' && cadena[y] !== '~' && cadena[y] !== '('))) {
					if (cadena[y] === "'" || cadena[y] === '"') com = !com;
					else if (!com) {
						if (cadena[y] === ')') parentesis++;
						else if (cadena[y] === '(') parentesis--;
					}
					y--;
				}
				let y2 = yold - 1; while (y2 > y && cadena[y2] === ' ') y2--;
				pre = cadena.substring(y + 1, y2 + 1);
				if (pre === '' && onError) onError('Falta operando (antes de la condición coloquial).', 317);
				let insert = '';
				if (col.pre.length) insert += col.pre;
				if (negate) insert = '~' + insert;
				if (insert) { cadena = cadena.substring(0, y + 1) + insert + cadena.substring(y + 1); }
				y = yold + insert.length;
			}
			{
				let parentesis = 0, yold = y, l = cadena.length, com = false;
				let y0 = y = y + col.rep.length;
				while (y < l &&
					((parentesis > 0 || com) || (cadena[y] !== '&' && cadena[y] !== ',' && cadena[y] !== '|' && cadena[y] !== '~' && cadena[y] !== ')' && cadena[y] !== ';')) &&
					(com || (cadena.substring(y, y + 2) !== '//' && cadena.substring(y, y + 10) !== ' ENTONCES ' && cadena.substring(y, y + 7) !== ' HACER '))) {
					if (cadena[y] === "'" || cadena[y] === '"') com = !com;
					else if (!com) {
						if (cadena[y] === ')') parentesis--;
						else if (cadena[y] === '(') parentesis++;
					}
					y++;
				}
				while (y > yold && cadena[y - 1] === ' ') y--;
				if (onError) {
					if (col.binary === false) {
						if (y0 < y) onError('No corresponde operando (después de la condición coloquial).', 319);
					} else {
						if (y0 >= y) onError('Falta operando (después de la condición coloquial).', 318);
					}
				}
				let post = col.post;
				const n = post.indexOf('<PRE>');
				if (n !== -1) post = post.substring(0, n) + pre + post.substring(n + 5);
				cadena = cadena.substring(0, y) + post + cadena.substring(y);
				y = yold;
			}
		}
		return cadena;
	}

	/* ---------- SynCheckAux1: mayúsculas, comillas, comentarios, word operators ---------- */
	function synCheckAux1(cadena) {
		let len = cadena.length;
		if (len > 0 && (cadena[len - 1] === '\r' || cadena[len - 1] === '\n')) cadena = cadena.substring(0, len - 1), len--;
		if (len > 0 && (cadena[len - 1] === '\r' || cadena[len - 1] === '\n')) cadena = cadena.substring(0, len - 1), len--;
		let res = '';
		for (let i = 0; i < len; i++) {
			let c = cadena[i];
			if (i > 0 && c === '/' && cadena[i - 1] === '/') { // comentario
				res = res.substring(0, res.length - 1); // quita el primer '/'
				break;
			}
			if (c === '"' || c === "'") {
				res += "'";
				i++;
				while (i < len && cadena[i] !== '"' && cadena[i] !== "'") { res += cadena[i]; i++; }
				if (i < len) res += "'";
			} else {
				if (c === '[') c = '(';
				else if (c === ']') c = ')';
				else if (c === '\t') c = ' ';
				if (c === ' ' && i !== 0 && res[res.length - 1] === ' ') continue;
				res += toUpperEsp(c);
			}
		}
		cadena = res; len = cadena.length;
		// word operators: Y O NO MOD (fueron verificados como palabras completas)
		res = ''; let i2 = 0;
		while (i2 < len) {
			const c = cadena[i2];
			if (c === "'") { // saltar literal
				res += c; i2++;
				while (i2 < len && cadena[i2] !== "'") { res += cadena[i2]; i2++; }
				if (i2 < len) { res += cadena[i2]; i2++; }
				continue;
			}
			if (c === 'Y' && (i2 === 0 || !parteDePalabra(cadena[i2 - 1])) && (i2 === len - 1 || !parteDePalabra(cadena[i2 + 1]))) { res += '&'; i2++; continue; }
			if (c === 'O' && (i2 === 0 || !parteDePalabra(cadena[i2 - 1])) && (i2 === len - 1 || !parteDePalabra(cadena[i2 + 1]))) { res += '|'; i2++; continue; }
			if (c === 'O' && i2 > 0 && cadena[i2 - 1] === 'N' && (i2 - 1 === 0 || !parteDePalabra(cadena[i2 - 2])) && (i2 + 1 >= len || !parteDePalabra(cadena[i2 + 1]))) {
				res = res.substring(0, res.length - 1) + '~'; i2++; continue;
			}
			if (c === 'D' && i2 > 1 && cadena[i2 - 1] === 'O' && cadena[i2 - 2] === 'M' && (i2 - 2 === 0 || !parteDePalabra(cadena[i2 - 3])) && (i2 + 1 >= len || !parteDePalabra(cadena[i2 + 1]))) {
				res = res.substring(0, res.length - 2) + '%'; i2++; continue;
			}
			res += c; i2++;
		}
		return trimEsp(res);
	}

	/* ---------- SynCheckAux3: verificar operadores y quitar espacios ---------- */
	/* no-fatal: reporta vía onError y continúa (como el original) */
	function synCheckAux3(cadena, allowMultiple, allowColon, onSplit, onError) {
		const W_NULL = 0, W_OPERAND = 1, W_OPERATOR = 2;
		let w = W_NULL, wext = 'other';
		let parentesis = 0, comillas = false;
		let out = '';
		const err = (m, code) => {
			if (onError) { onError(m, code || 0); return; }
			throw new PSeIntError(m, -1, true, code || 0);
		};
		for (let i = 0; i < cadena.length; i++) {
			const act = cadena[i];
			if (act === "'") {
				if (!comillas && w === W_OPERAND) err('Falta operador (antes de la cadena de caracteres).', 304);
				out += act;
				if (!comillas) { // copiar literal entero
					i++;
					while (i < cadena.length && cadena[i] !== "'") { out += cadena[i]; i++; }
					if (i < cadena.length) out += cadena[i]; else err('Falta cerrar comillas.', 37);
					w = W_OPERAND; wext = 'string'; comillas = false;
					continue;
				}
				comillas = !comillas;
				continue;
			}
			if (act === ' ') {
				const next = cadena[i + 1];
				const nextEsLetra = esLetra(next);
				if (w === W_OPERATOR) {
					if (nextEsLetra) {
						let j = i + 2; while (esLetra(cadena[j], true)) j++;
						const word = cadena.substring(i + 1, j);
						if (palabraReservada(word) && word !== 'VERDADERO' && word !== 'FALSO') { err('Falta operando (antes de ' + word + ').', 237); out += ' '; continue; }
					} else if ((next >= '0' && next <= '9') || next === '.' || next === "'" || next === '(' || next === ':' || next === ';') {
						// quitar espacio
					} else {
						const ret = isValidOperator(cadena[i + 1], i + 2 < cadena.length ? cadena[i + 2] : ' ');
						if (ret.r !== 'unary' && ret.r !== 'ambiguous') { err('Falta operando (despues de ' + cadena[i - 1] + ').', 224); out += ' '; continue; }
					}
					continue;
				} else if (w === W_OPERAND) {
					if (next === undefined) { continue; } // espacio al final: ignorar
					if (next === ')' || next === ':' || next === ';') { continue; }
					else if (nextEsLetra || (next >= '0' && next <= '9') || next === '.' || next === "'" || ((next === '(' || next === '~') && allowMultiple)) {
						if (allowMultiple) { out += ' '; w = W_NULL; continue; }
						else err('Falta operador o coma entre operandos.', 225);
					} else continue;
				} else continue;
			}
			if (act === ';' || act === ':') {
				if (act === ':' && !allowColon) err('Operador no válido (:).', 226);
				if (w === W_OPERATOR) err('Falta operando (antes de ' + act + ').', 227);
				w = W_NULL; wext = 'other'; out += act;
				if (act === ';' && onSplit) {
					// partir la línea: lo que sigue va a una línea nueva (como el original)
					onSplit(cadena.substring(i + 1));
					cadena = cadena.substring(0, i + 1);
					break;
				}
				continue;
			}
			if (act === ',') {
				if (w === W_OPERATOR) err('Falta operador.', 228);
				else if (w === W_NULL && wext === 'comma') err('Parámetro nulo.', 3);
				w = W_NULL; wext = 'comma'; out += act; continue;
			}
			if (act === '(') {
				if (w === W_OPERAND && wext !== 'id') err('Falta operador.', 229);
				w = W_NULL; wext = 'other'; parentesis++; out += act; continue;
			}
			if (act === ')') {
				if (w === W_OPERATOR) err("Falta operando (antes de ')').", 230);
				w = W_OPERAND; wext = 'expr'; parentesis--; out += act; continue;
			}
			if (act >= '0' && act <= '9') {
				if (w !== W_OPERAND) { w = W_OPERAND; wext = 'number_int'; }
				else if (wext === 'string') err('Falta operador (despues de la cadena de caracteres).', 305);
				else if (wext === 'expr') err("Falta operador (despues de ')').", 239);
				out += act; continue;
			}
			if (act === '.') {
				if (w !== W_OPERAND) { w = W_OPERAND; wext = 'number_dec'; }
				else if (wext !== 'number_int') { err('Constante numérica no válida.', 231); }
				else wext = 'number_dec';
				out += act; continue;
			}
			if (esLetra(act)) {
				if (w === W_OPERAND && wext !== 'id') {
					if (wext === 'string') err('Falta operando (después de cadena de texto).', 233);
					else if (wext === 'expr') err("Falta operando (posiblemente después de ')').", 307);
					else err('Constante numérica no válida.', 238);
				}
				w = W_OPERAND; wext = 'id'; out += act; continue;
			}
			const ret = isValidOperator(act, cadena[i + 1] || ' ');
			if (ret.r !== 'none') {
				if (ret.r === 'binary') {
					if (w !== W_OPERAND) { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').', 234); }
				} else {
					if (w === W_OPERATOR && wext === 'aritmetic') { err('Falta operando (antes de ' + cadena.substr(i, ret.len) + ').', 235); }
				}
				w = W_OPERATOR; wext = ret.type; out += cadena.substr(i, ret.len); i += ret.len - 1; continue;
			}
			err('Caracter no válido (' + act + ').', 68);
			out += act; continue; // conservarlo para que los chequeos posteriores lo vean
		}
		if (w === W_OPERATOR) err('Falta operando al final de la expresión', 236);
		if (parentesis < 0) err('Se cerraron paréntesis o corchetes demás.', 35);
		if (parentesis > 0) err('Falta cerrar paréntesis o corchete.', 36);
		if (comillas) err('Falta cerrar comillas.', 37);
		return out;
	}

	function isValidOperator(act, next) {
		switch (act) {
			case '+': case '-': return { r: 'ambiguous', len: 1, type: 'aritmetic' };
			case '*': case '/': case '^': case '%': return { r: 'binary', len: 1, type: 'aritmetic' };
			case '~': return { r: 'unary', len: 1, type: 'logic' };
			case '&': case '|': return { r: 'binary', len: (next === act) ? 2 : 1, type: 'logic' };
			case '!':
				if (next === '=') return { r: 'binary', len: 2, type: 'relational' };
				return { r: 'unary', len: 1, type: 'logic' };
			case '<': case '>': case '=':
				return { r: 'binary', len: (next === '=' || (act === '<' && next === '>')) ? 2 : 1, type: 'relational' };
		}
		return { r: 'none', len: 0, type: 'other' };
	}

	/* ---------- parsear cabecera de subproceso ---------- */
	function nextToken(cadena, p) {
		let l = cadena.length;
		while (p.v < l && (cadena[p.v] === ' ' || cadena[p.v] === '\t')) p.v++;
		if (p.v === l) return '';
		let p1 = p.v;
		if (esLetra(cadena[p.v])) {
			while (p.v < l && parteDePalabra(cadena[p.v])) p.v++;
		} else if ((cadena[p.v] >= '0' && cadena[p.v] <= '9') || cadena[p.v] === '.') {
			while (p.v < l && ((cadena[p.v] >= '0' && cadena[p.v] <= '9') || cadena[p.v] === '.')) p.v++;
		} else if (cadena[p.v] === '"' || cadena[p.v] === "'") {
			const q = cadena[p.v]; p.v++;
			while (p.v < l && cadena[p.v] !== q) p.v++;
			if (p.v < l) p.v++;
			return cadena.substring(p1, p.v);
		} else if (cadena[p.v] === ')') { p.v++; return ')'; }
		else if (cadena[p.v] === '(') { p.v++; return '('; }
		else {
			if (p.v < l) p.v++;
			while (p.v < l && !parteDePalabra(cadena[p.v]) && cadena[p.v] !== ' ' && cadena[p.v] !== '\t' && cadena[p.v] !== ')' && cadena[p.v] !== '(' && cadena[p.v] !== ',' && cadena[p.v] !== ';' && cadena[p.v] !== '"' && cadena[p.v] !== "'") p.v++;
		}
		return cadena.substring(p1, p.v);
	}

	function parsearCabeceraDeSubProceso(cadena, esProceso) {
		const f = new Funcion(tvClone(VT_DESCONOCIDO), null);
		f.tipos = [tvClone(VT_DESCONOCIDO)];
		f.pasajes = ['desconocido'];
		f.nombres = [''];
		const p = { v: 0 };
		let fname = nextToken(cadena, p), tok = nextToken(cadena, p);
		if (tok === '=' || tok === '<-') {
			f.nombres[0] = fname; fname = nextToken(cadena, p); tok = nextToken(cadena, p);
		} else {
			f.tipos = [tvClone({ cb_log: false, cb_num: false, cb_car: false })]; // sin retorno: error si se usa en expresión (278)
		}
		if (fname === '') fname = '<sin_nombre>';
		if (tok === '(') {
			tok = nextToken(cadena, p);
			let closed = false;
			while (tok !== '') {
				if (tok === ')') { closed = true; break; }
				else if (tok === ',') { tok = nextToken(cadena, p); continue; }
				else {
					f.nombres.push(tok);
					f.tipos.push(tvClone(VT_DESCONOCIDO));
					f.pasajes.push('desconocido');
					tok = nextToken(cadena, p);
					if (tok === 'POR') {
						tok = nextToken(cadena, p);
						f.pasajes[f.pasajes.length - 1] = (tok === 'REFERENCIA') ? 'referencia' : 'valor';
						tok = nextToken(cadena, p);
					}
					if (tok === ',') tok = nextToken(cadena, p);
				}
			}
		}
		f.cant_arg = f.nombres.length - 1;
		f.id = fname;
		return f;
	}

	function extraerNombreDeSubProceso(cadena) {
		const p = { v: 0 };
		let fname = nextToken(cadena, p);
		const tok = nextToken(cadena, p);
		if (tok === '=' || tok === '<-') fname = nextToken(cadena, p);
		return fname || '<sin_nombre>';
	}

	/* ---------- Parser principal ---------- */
	class Programa {
		constructor() { this.lines = []; } // {type, text, userLine, inst}
		insert(idx, text, userLine) { this.lines.splice(idx, 0, { type: 'IT_NULL', text, userLine, inst: 0 }); }
		erase(idx) { this.lines.splice(idx, 1); }
	}

	const IT = {
		NULL: 'IT_NULL', ERROR: 'IT_ERROR', PROCESO: 'IT_PROCESO', FINPROCESO: 'IT_FINPROCESO',
		SUBPROCESO: 'IT_SUBPROCESO', FINSUBPROCESO: 'IT_FINSUBPROCESO',
		SI: 'IT_SI', ENTONCES: 'IT_ENTONCES', SINO: 'IT_SINO', FINSI: 'IT_FINSI',
		MIENTRAS: 'IT_MIENTRAS', FINMIENTRAS: 'IT_FINMIENTRAS',
		REPETIR: 'IT_REPETIR', HASTAQUE: 'IT_HASTAQUE', MIENTRASQUE: 'IT_MIENTRASQUE',
		PARA: 'IT_PARA', PARACADA: 'IT_PARACADA', FINPARA: 'IT_FINPARA',
		SEGUN: 'IT_SEGUN', OPCION: 'IT_OPCION', DEOTROMODO: 'IT_DEOTROMODO', FINSEGUN: 'IT_FINSEGUN',
		ESCRIBIR: 'IT_ESCRIBIR', ESCRIBIRNL: 'IT_ESCRIBIRNL', LEER: 'IT_LEER',
		ASIGNAR: 'IT_ASIGNAR', DIMENSION: 'IT_DIMENSION', DEFINIR: 'IT_DEFINIR',
		BORRARPANTALLA: 'IT_BORRARPANTALLA', ESPERARTECLA: 'IT_ESPERARTECLA', ESPERAR: 'IT_ESPERAR',
		INVOCAR: 'IT_INVOCAR'
	};

	function type2str(type, cadena) {
		switch (type) {
			case IT.ESCRIBIR: return 'ESCRIBIR ' + cadena;
			case IT.ESCRIBIRNL: return 'ESCRIBIR_SIN_SALTAR ' + cadena;
			case IT.LEER: return 'LEER ' + cadena;
			case IT.SI: return 'SI ' + cadena;
			case IT.ENTONCES: return 'ENTONCES';
			case IT.SINO: return 'SINO';
			case IT.MIENTRAS: return 'MIENTRAS ' + cadena;
			case IT.SEGUN: return 'SEGUN ' + cadena;
			case IT.REPETIR: return 'REPETIR';
			case IT.HASTAQUE: return 'HASTA QUE ' + cadena;
			case IT.MIENTRASQUE: return 'MIENTRAS QUE ' + cadena;
			case IT.PARA: return 'PARA ' + cadena;
			case IT.PARACADA: return 'PARACADA ' + cadena;
			case IT.DIMENSION: return 'DIMENSION ' + cadena;
			case IT.DEFINIR: return 'DEFINIR ' + cadena;
			case IT.ASIGNAR: return 'ASIGNAR ' + cadena;
			case IT.PROCESO: return 'PROCESO ' + cadena;
			case IT.SUBPROCESO: return 'SUBPROCESO ' + cadena;
			case IT.FINPROCESO: return 'FINPROCESO';
			case IT.FINSUBPROCESO: return 'FINSUBPROCESO';
			case IT.FINSI: return 'FINSI';
			case IT.FINPARA: return 'FINPARA';
			case IT.FINMIENTRAS: return 'FINMIENTRAS';
			case IT.FINSEGUN: return 'FINSEGUN';
			case IT.OPCION: return 'OPCION ' + cadena;
			case IT.DEOTROMODO: return 'DE OTRO MODO:';
			case IT.BORRARPANTALLA: return 'BORRAR PANTALLA;';
			case IT.ESPERARTECLA: return 'ESPERAR TECLA;';
			case IT.ESPERAR: return 'ESPERAR ' + cadena;
			case IT.INVOCAR: return 'INVOCAR ' + cadena;
			default: return cadena;
		}
	}

	function isSequential(t) {
		return t === IT.ESCRIBIR || t === IT.ESCRIBIRNL || t === IT.LEER || t === IT.ASIGNAR ||
			t === IT.DIMENSION || t === IT.DEFINIR || t === IT.BORRARPANTALLA || t === IT.ESPERARTECLA ||
			t === IT.ESPERAR || t === IT.INVOCAR;
	}

	/* Verifica identificador válido (CheckVariable) */
	function checkVariable(str, inter, errCode) {
		if (!str || str.length === 0) return false;
		if (!esLetra(str[0])) return false;
		for (let x = 0; x < str.length; x++) {
			if (!esLetra(str[x]) && !(str[x] >= '0' && str[x] <= '9') && str[x] !== '_') return false;
		}
		if (inter.esFuncion(str, true)) return false; // incluye el proceso principal
		if (palabraReservada(str)) return false;
		if (['FINSUBPROCESO', 'SUBPROCESO', 'FINFUNCION', 'FUNCION', 'FINFUNCIÓN', 'FUNCIÓN'].indexOf(str) !== -1) return false;
		return true;
	}

	/* Parser: convierte texto fuente en programa normalizado */
	async function parse(inter, source) {
		const rawLines = source.split('\n');
		const programa = new Programa();
		for (let i = 0; i < rawLines.length; i++) programa.lines.push({ type: IT.NULL, text: rawLines[i].replace(/\r$/, ''), userLine: i + 1, inst: 0 });
		programa.lines.push({ type: IT.NULL, text: '', userLine: rawLines.length + 1, inst: 0 });

		inter.subprocesos = new Map();
		// pre-scan de cabeceras en orden (como el original): registra subprocesos,
		// detecta duplicados (243), proceso duplicado (272) y falta de proceso (273)
		let haveProceso = false;
		for (let x = 0; x < programa.lines.length; x++) {
			let cadena = synCheckAux1(programa.lines[x].text);
			if (cadena === '') continue;
			const userLine = programa.lines[x].userLine;
			let fw = fixAcentos(firstWord(cadena));
			const esProceso = fw === 'PROCESO' || fw === 'ALGORITMO';
			if (esProceso || fw === 'SUBPROCESO' || fw === 'SUBALGORITMO' || fw === 'FUNCION' || fw === 'FUNCIÓN') {
				let resto = cadena.substring(fw.length); if (resto[0] === ' ') resto = resto.substring(1);
				const f = parsearCabeceraDeSubProceso(resto, esProceso);
				if (inter.subprocesos.has(f.id)) {
					inter.parseErrors.push({ linea: userLine, code: 243 });
				}
				inter.subprocesos.set(f.id, f);
				if (esProceso) {
					if (haveProceso) inter.parseErrors.push({ linea: userLine, code: 272 });
					inter.mainProcessName = f.id;
					haveProceso = true;
				}
			}
		}

		const bucles = [];
		let inProcess = false;
		let currentFunc = null;
		let x = 0;
		while (x < programa.lines.length) {
			const lineNo = programa.lines[x].userLine;
			try {
			let cadena;
			try { cadena = synCheckAux1(programa.lines[x].text); }
			catch (e) { throw new PSeIntError(e.message, lineNo, true, e.code || 0); }
			cadena = trimEsp(cadena);

			if (cadena === '') { programa.erase(x); continue; }
			const lazy = inter.lang.lazySyntax;
			if (lazy && leftCompare(cadena, 'FIN ')) cadena = 'FIN' + cadena.substring(4);
			if (leftCompare(cadena, 'BORRAR ')) cadena = 'BORRAR' + cadena.substring(7);
			// asegurar espacio final antes de ; para procesamiento uniforme
			let len = cadena.length;
			if (len > 2 && cadena[len - 1] === ';' && cadena[len - 2] !== ' ') { cadena = cadena.substring(0, len - 1) + ' ;'; len++; }
			else if (len > 1 && cadena[len - 1] !== ';') { cadena += ' '; len++; }

			const fullCadena = cadena;
			let fw = firstWord(cadena);
			const fwFixed = fixAcentos(fw);
			cadena = cadena.substring(fw.length);
			if (cadena.length > 1 && cadena[0] === ' ') cadena = cadena.substring(1);
			let it = IT.NULL;

			const insertNext = (txt) => { programa.insert(x + 1, txt, lineNo); };
			const err = (m, code) => { throw new PSeIntError(m, lineNo, true, code || 0); };
			// bucle de validación: registra errores por iteración sin abortar (como el original)
			const softLoop = async (items, fn) => {
				for (const item of items) {
					try { await fn(item); }
					catch (e) {
						if (e instanceof PSeIntError && e.isSyntax) inter.parseErrors.push({ linea: lineNo, code: e.code || 0 });
						else throw e;
					}
				}
			};
			// como Lerrores==errores del original (por línea): solo chequeo estático si la línea no falló aún
			const errCount0 = inter.parseErrors.length;
			const noErrYet = () => inter.parseErrors.length === errCount0;
			// error estático no-fatal: registra y continúa con la línea (como el original)
			const staticErr = async (promise) => {
				try { return await promise; }
				catch (e) {
					if (e instanceof PSeIntError && !e.isSyntax) {
						inter.parseErrors.push({ linea: lineNo, code: e.code || 0 });
						return null;
					}
					throw e;
				}
			};

			if (fwFixed === 'ENTONCES') {
				if (x === 0 || programa.lines[x - 1].type !== IT.SI) err('ENTONCES mal colocado.', 1);
				if (cadena.trim().length) insertNext(trimEsp(cadena));
				it = IT.ENTONCES; cadena = '';
			} else if (fwFixed === 'SINO') {
				if (!bucles.length || bucles[bucles.length - 1].type !== IT.SI) err('SINO mal colocado.', 2);
				else { bucles.pop(); bucles.push({ type: IT.SINO, userLine: lineNo }); }
				if (trimEsp(cadena).length) insertNext(trimEsp(cadena));
				it = IT.SINO; cadena = '';
			} else if (fwFixed === 'ESCRIBIR' || (lazy && (fwFixed === 'IMPRIMIR' || fwFixed === 'MOSTRAR' || fwFixed === 'INFORMAR'))) {
				it = IT.ESCRIBIR;
				if (replaceIfFound(cadena, 'SIN SALTAR') || replaceIfFound(cadena, 'SIN BAJAR') || replaceIfFound(cadena, 'SINBAJAR') || replaceIfFound(cadena, 'SINSALTAR')) {
					it = IT.ESCRIBIRNL;
				}
				cadena = replaceIfFound.lastCadena;
			} else if (fwFixed === 'LEER') {
				it = IT.LEER;
			} else if (fwFixed === 'SI' && firstWord(cadena) !== 'ES') {
				it = IT.SI; bucles.push({ type: IT.SI, userLine: lineNo });
				// separar ")ENTONCES" pegado
				{
					let com0 = false;
					for (let y = 0; y < cadena.length - 8; y++) {
						if (cadena[y] === "'" || cadena[y] === '"') com0 = !com0;
						if (!com0 && cadena.substring(y, y + 9).toUpperCase() === ')ENTONCES') {
							cadena = cadena.substring(0, y + 1) + ' ' + cadena.substring(y + 1);
							break;
						}
					}
				}
				// cortar ENTONCES en la misma línea
				if (rightCompareFixStr(cadena, ' ENTONCES ')) {
					cadena = cadena.substring(0, cadena.length - 10);
					insertNext('ENTONCES');
				} else {
					let comillas = false, found = -1;
					for (let y = 0; y < cadena.length - 10; y++) {
						if (cadena[y] === "'" || cadena[y] === '"') comillas = !comillas;
						if (!comillas && cadena.substring(y, y + 10).toUpperCase() === ' ENTONCES ') { found = y; break; }
					}
					if (found !== -1) {
						const str = cadena.substring(found + 1);
						cadena = trimEsp(cadena.substring(0, found + 1));
						insertNext(trimEsp(str));
					}
				}
			} else if (fwFixed === 'MIENTRAS' && firstWord(cadena) !== 'QUE') {
				it = IT.MIENTRAS; bucles.push({ type: IT.MIENTRAS, userLine: lineNo });
			} else if (fwFixed === 'SEGUN' || fwFixed === 'SEGÚN') {
				it = IT.SEGUN; bucles.push({ type: IT.SEGUN, userLine: lineNo });
			} else if (fwFixed === 'DE' && (leftCompare(cadena, 'OTRO MODO:') || leftCompare(cadena, 'OTRO MODO '))) {
				if (!bucles.length || bucles[bucles.length - 1].type !== IT.SEGUN) err('DE OTRO MODO mal colocado.', 321);
				cadena = cadena.substring(10);
				if (trimEsp(cadena).length) insertNext(trimEsp(cadena));
				it = IT.DEOTROMODO; cadena = '';
			} else if (fwFixed === 'DIMENSION' || fwFixed === 'DIMENSIÓN') {
				it = IT.DIMENSION;
			} else if (fwFixed === 'HASTA' && firstWord(cadena) === 'QUE') {
				it = IT.HASTAQUE; cadena = cadena.substring(3);
			} else if (inter.lang.allowRepeatWhile && fwFixed === 'MIENTRAS' && firstWord(cadena) === 'QUE') {
				it = IT.MIENTRASQUE; cadena = cadena.substring(3);
			} else if (fwFixed === 'FINSI') {
				it = IT.FINSI;
			} else if (fwFixed === 'FINPARA') {
				it = IT.FINPARA;
			} else if (fwFixed === 'FINMIENTRAS') {
				it = IT.FINMIENTRAS;
			} else if (fwFixed === 'FINSEGUN' || fwFixed === 'FINSEGÚN') {
				it = IT.FINSEGUN;
			} else if (fwFixed === 'ESPERARTECLA') {
				it = IT.ESPERARTECLA;
			} else if (fwFixed === 'ESPERAR') {
				if (leftCompare(cadena, 'UNA TECLA ')) { it = IT.ESPERARTECLA; cadena = cadena.substring(9); }
				else if (leftCompare(cadena, 'TECLA ')) { it = IT.ESPERARTECLA; cadena = cadena.substring(6); }
				else it = IT.ESPERAR;
			} else if (fwFixed === 'LIMPIARPANTALLA' || fwFixed === 'BORRARPANTALLA') {
				it = IT.BORRARPANTALLA;
			} else if ((fwFixed === 'BORRAR' || fwFixed === 'LIMPIAR') && firstWord(cadena) === 'PANTALLA') {
				it = IT.BORRARPANTALLA; cadena = cadena.substring(8);
			} else if (fwFixed === 'PROCESO' || fwFixed === 'ALGORITMO') {
				it = IT.PROCESO;
			} else if (fwFixed === 'SUBPROCESO' || fwFixed === 'SUBALGORITMO' || fwFixed === 'FUNCION' || fwFixed === 'FUNCIÓN') {
				it = IT.SUBPROCESO;
			} else if (inter.lang.allowForEach && fwFixed === 'PARACADA') {
				it = IT.PARACADA; bucles.push({ type: IT.PARACADA, userLine: lineNo });
			} else if (inter.lang.allowForEach && fwFixed === 'PARA' && firstWord(cadena) === 'CADA') {
				it = IT.PARACADA; cadena = cadena.substring(4); bucles.push({ type: IT.PARACADA, userLine: lineNo });
			} else if (fwFixed === 'PARA') {
				it = IT.PARA; bucles.push({ type: IT.PARA, userLine: lineNo });
				if (inter.lang.overloadEqual) {
					// reemplazar = por <- (solo el de la asignación del contador)
					let ci = 0; const cl = cadena.length;
					while (ci < cl && esLetra(cadena[ci])) ci++;
					while (ci < cl && (cadena[ci] === ' ' || cadena[ci] === '\t')) ci++;
					if (ci < cl && cadena[ci] === '=' && cadena[ci + 1] !== '=') cadena = cadena.substring(0, ci) + '<-' + cadena.substring(ci + 1);
				}
				// reemplazar DESDE por <-
				if (lazy && cadena.indexOf('<-') === -1 && cadena.indexOf(' DESDE ') !== -1)
					cadena = cadena.replace(' DESDE ', '<-');
				// poner paréntesis al valor inicial
				const posFlecha = cadena.indexOf('<-');
				if (posFlecha !== -1) {
					let comillas = false;
					for (let y = posFlecha + 3; y < cadena.length; y++) {
						if (cadena[y] === '"' || cadena[y] === "'") comillas = !comillas;
						if (!comillas && (cadena.substring(y, y + 7) === ' HASTA ' || cadena.substring(y, y + 10) === ' CON PASO ')) {
							cadena = cadena.substring(0, y) + ')' + cadena.substring(y);
							cadena = cadena.substring(0, posFlecha + 2) + '(' + cadena.substring(posFlecha + 2);
							break;
						}
					}
				}
			} else if (fwFixed === 'FINPROCESO' || fwFixed === 'FINALGORITMO') {
				it = IT.FINPROCESO;
			} else if (fwFixed === 'FINFUNCION' || fwFixed === 'FINFUNCIÓN' || fwFixed === 'FINSUBPROCESO' || fwFixed === 'FINSUBALGORITMO') {
				it = IT.FINSUBPROCESO;
			} else if (fwFixed === 'REPETIR' || (lazy && fwFixed === 'HACER')) {
				it = IT.REPETIR; bucles.push({ type: IT.REPETIR, userLine: lineNo });
			} else if (fwFixed === 'DEFINIR') {
				it = IT.DEFINIR;
			} else {
				cadena = fullCadena;
				let flagSegun = false;
				{
					const posDp = pseudoFind(cadena, ':');
					if (posDp !== -1 && cadena[posDp + 1] !== '=') {
						if (lazy) {
							if (cadena.length > 6 && cadena.substring(0, 5) === 'CASO ') { cadena = cadena.substring(5); }
							else if (cadena.length > 6 && cadena.substring(0, 5) === 'SIES ') { cadena = cadena.substring(5); }
							else if (cadena.length > 7 && cadena.substring(0, 6) === 'SI ES ') { cadena = cadena.substring(6); }
							else if (cadena.length > 8 && cadena.substring(0, 7) === 'OPCION ') { cadena = cadena.substring(7); }
							else if (cadena.length > 8 && cadena.substring(0, 7) === 'OPCIÓN ') { cadena = cadena.substring(7); }
						}
						const posDp2 = pseudoFind(cadena, ':');
						it = IT.OPCION;
						const resto = trimEsp(cadena.substring(posDp2 + 1));
						cadena = trimEsp(cadena.substring(0, posDp2 + 1));
						if (resto.length) insertNext(resto);
						flagSegun = true;
						if (!bucles.length || bucles[bucles.length - 1].type !== IT.SEGUN) err('Opción fuera de SEGUN.', 241);
					}
				}
				if (!flagSegun) {
					it = IT.ERROR;
					// ¿asignación?
					let i = 0; const l = cadena.length;
					while (i < l && (cadena[i] === '\t' || cadena[i] === ' ')) i++;
					let par = 0;
					while (i < l && (par > 0 || esLetra(cadena[i]) || (cadena[i] >= '0' && cadena[i] <= '9') || cadena[i] === '_' || cadena[i] === '(' || cadena[i] === ')')) {
						if (cadena[i] === '(') par++;
						else if (cadena[i] === ')') { if (par > 0) par--; }
						i++;
					}
					while (i < l && (cadena[i] === '\t' || cadena[i] === ' ')) i++;
					if (i > 0 && i < l) {
						if (i + 1 < l && cadena[i] === ':' && cadena[i + 1] === '=') { cadena = cadena.substring(0, i) + '<-' + cadena.substring(i + 2); }
						else if (inter.lang.overloadEqual && cadena[i] === '=') cadena = cadena.substring(0, i) + '<-' + cadena.substring(i + 1);
						if (i + 1 < l && cadena[i] === '<' && cadena[i + 1] === '-') {
							let comillas = false;
							for (let y = 0; y < cadena.indexOf('<-'); y++) if (cadena[y] === '"' || cadena[y] === "'") comillas = !comillas;
							if (!comillas) {
								it = IT.ASIGNAR;
								// envolver el valor en paréntesis (como el original)
								cadena = cadena.substring(0, i + 2) + '(' + cadena.substring(i + 2);
								cadena = cadena + ') ';
								let comillas2 = false;
								for (let y = i + 3; y < cadena.length; y++) {
									if (cadena[y] === '"' || cadena[y] === "'") comillas2 = !comillas2;
									if (!comillas2 && cadena[y] === ';') {
										cadena = cadena.substring(0, y) + ')' + cadena.substring(y);
										cadena = cadena.substring(0, cadena.length - 2);
										break;
									}
								}
							}
						}
					}
					if (lazy && cadena.length && it !== IT.ASIGNAR) {
						// definición alternativa: "x es entero"
						const endPad = cadena[cadena.length - 1] === ';' ? 3 : 2;
						let pos = lastIndexOfSpace(cadena, cadena.length - endPad);
						if (pos !== -1) {
							pos = lastIndexOfSpace(cadena, pos - 1);
							if (pos !== -1 && cadena.substring(pos + 1, pos + 5) === 'SON ') { it = IT.DEFINIR; cadena = cadena.substring(0, pos + 1) + 'COMO' + cadena.substring(pos + 4); }
							else if (pos !== -1 && cadena.substring(pos + 1, pos + 4) === 'ES ') { it = IT.DEFINIR; cadena = cadena.substring(0, pos + 1) + 'COMO' + cadena.substring(pos + 3); }
						}
					}
					if (it !== IT.ASIGNAR && it !== IT.DEFINIR) {
						let p = 0; const l2 = cadena.length;
						while (p < l2 && esLetra(cadena[p], true)) p++;
						if (p > 0 && inter.esFuncion(cadena.substring(0, p))) it = IT.INVOCAR;
					}
				}
			}

			// condiciones coloquiales
			cadena = synCheckAux2(cadena, (m, code) => { inter.parseErrors.push({ linea: lineNo, code: code || 0 }); });
			// verificación de operadores y compactación de espacios
			const allowMultiple = it !== IT.DEOTROMODO && it !== IT.ASIGNAR && it !== IT.OPCION;
			cadena = synCheckAux3(cadena, allowMultiple, it === IT.OPCION, (rest) => {
				if (trimEsp(rest).length) insertNext(trimEsp(rest));
			}, (m, code) => { inter.parseErrors.push({ linea: lineNo, code: code || 0 }); });

			// cortar después de HACER
			{
				let comillas = false; const len2 = cadena.length;
				for (let tmp = 0; tmp < len2; tmp++) {
					if (cadena[tmp] === "'") comillas = !comillas;
					else if (!comillas && tmp + 5 < len2 && cadena.substring(tmp, tmp + 6) === 'HACER ') {
						insertNext(trimEsp(cadena.substring(tmp + 5)));
						cadena = cadena.substring(0, tmp + 5);
						break;
					}
				}
			}
			if (cadena.length && cadena[cadena.length - 1] === ',') err('Parámetro nulo.', 31);
			while (cadena[0] === ';' && cadena.length > 1) cadena = cadena.substring(1);
			// si la línea anterior era SI, debe seguir ENTONCES
			if (x && programa.lines[x - 1].type === IT.SI) {
				if (it !== IT.ENTONCES && it !== IT.NULL && it !== IT.ERROR) {
					if (lazy) {
						programa.insert(x, 'ENTONCES', lineNo); programa.lines[x].type = IT.ENTONCES; x++;
					} else err('Se esperaba ENTONCES.', 32);
				}
			}
			// si entramos en SEGUN, lo siguiente debe ser opción
			if (bucles.length && bucles[bucles.length - 1].type === IT.SEGUN && programa.lines[x - 1] && programa.lines[x - 1].type === IT.SEGUN && cadena !== '') {
				if (it !== IT.OPCION) err('Se esperaba <opción>:.', 33);
			}
			// punto y coma en instrucciones secuenciales
			const llevaPyc = it === IT.DIMENSION || it === IT.DEFINIR || it === IT.ESCRIBIR || it === IT.ESCRIBIRNL ||
				it === IT.ASIGNAR || it === IT.LEER || it === IT.ESPERAR || it === IT.ESPERARTECLA ||
				it === IT.BORRARPANTALLA || it === IT.INVOCAR;
			if (llevaPyc) {
				if (cadena.length === 0 || cadena[cadena.length - 1] !== ';') cadena = cadena + ';';
			}
			while (cadena.length && cadena[cadena.length - 1] === ' ') cadena = cadena.substring(0, cadena.length - 1);
			cadena = replaceWord(cadena, ' HASTA-', ' HASTA -');
			cadena = replaceWord(cadena, ' PASO-', ' PASO -');
			cadena = replaceWord(cadena, ' QUE-', ' QUE -');

			/* ---- procesos y subprocesos ---- */
			if (it === IT.SUBPROCESO || it === IT.PROCESO) {
				if (inProcess) { // informar bucles sin cerrar (como InformUnclosedLoops del original)
					while (bucles.length) {
						try { errUnclosed(bucles.pop()); }
						catch (e) { inter.parseErrors.push({ linea: e.linea, code: e.code || 0 }); }
					}
				}
				inProcess = true;
				const esProceso = it === IT.PROCESO;
				const nombre = extraerNombreDeSubProceso(cadena);
				currentFunc = inter.subprocesos.get(nombre);
				if (!currentFunc) { currentFunc = parsearCabeceraDeSubProceso(cadena, esProceso); inter.subprocesos.set(nombre, currentFunc); }
				currentFunc.line_start = x;
				bucles.push({ type: esProceso ? IT.PROCESO : IT.SUBPROCESO, userLine: lineNo, funcName: nombre });
				inter.memoria = currentFunc.memoria = new (E.Memoria)(inter, currentFunc);
			}
			if (!inProcess && it !== IT.NULL && cadena !== '') {
				err('Instrucción fuera de proceso/subproceso.', 43);
			}
			if (it === IT.FINPROCESO || it === IT.FINSUBPROCESO) {
				const sub = it === IT.FINSUBPROCESO; inProcess = false;
				const nombreEsperado = bucles.length ? bucles[bucles.length - 1].funcName : null;
				if (bucles.length && ((!sub && bucles[bucles.length - 1].type === IT.PROCESO) || (sub && bucles[bucles.length - 1].type === IT.SUBPROCESO))) {
					const closing = inter.subprocesos.get(nombreEsperado);
					if (closing) closing.line_end = x;
					if (currentFunc && currentFunc === closing && currentFunc.nombres[0].length) {
						const retT = inter.memoria.leerTipo(currentFunc.nombres[0]);
						currentFunc.tipos[0] = retT;
					}
					currentFunc = null;
					bucles.pop();
				} else {
					if (bucles.length && ((!sub && bucles[0].type === IT.PROCESO) || (sub && bucles[0].type === IT.SUBPROCESO))) {
						const closing = inter.subprocesos.get(bucles[0].funcName);
						if (closing) closing.line_end = x;
						bucles.shift();
						while (bucles.length) {
							try { errUnclosed(bucles.pop()); }
							catch (e) { inter.parseErrors.push({ linea: e.linea, code: e.code || 0 }); }
						}
					} else {
						err(sub ? 'FINSUBPROCESO mal colocado.' : 'FINPROCESO mal colocado.', 308);
					}
				}
				inter.memoria = inter.globalMemoria;
			}

			/* ---- validación por instrucción ---- */
			// nivel-1: los errores de validación se registran pero no abortan la línea (como el original)
			try {
			if (it === IT.DEFINIR) {
				if (cadena === '' || cadena === ';') err('Faltan parámetros.', 44);
				else {
					if (cadena[cadena.length - 1] !== ';') cadena += ';';
					let defTipo = '';
					const posTipo = cadena.lastIndexOf(' ');
					if (posTipo !== -1) {
						defTipo = fixAcentos(cadena.substring(posTipo + 1, cadena.length - 1));
						cadena = cadena.substring(0, posTipo + 1);
					}
					if (['ENTEROS', 'ENTERAS', 'ENTERA'].indexOf(defTipo) !== -1) defTipo = 'ENTERO';
					else if (['REALES', 'NUMERO', 'NUMEROS', 'NUMERICA', 'NUMERICO', 'NUMERICAS', 'NUMERICOS', 'NÚMERO', 'NÚMEROS', 'NUMÉRICO', 'NUMÉRICA'].indexOf(defTipo) !== -1) defTipo = 'REAL';
					else if (['CARACTER', 'CARACTERES', 'TEXTO', 'TEXTOS', 'CADENA', 'CADENAS', 'CARÁCTER'].indexOf(defTipo) !== -1) defTipo = 'CARACTER';
					else if (['LOGICOS', 'LOGICAS', 'LOGICA', 'LÓGICO', 'LÓGICA'].indexOf(defTipo) !== -1) defTipo = 'LOGICO';
					cadena += defTipo + ';';
					if (!rightCompare(cadena, ' COMO REAL;') && !rightCompare(cadena, ' COMO ENTERO;') && !rightCompare(cadena, ' COMO CARACTER;') && !rightCompare(cadena, ' COMO LOGICO;')) {
						err('Falta tipo de dato o tipo no válido.', 46);
					} else {
						let tipoDef = VT_DESCONOCIDO, largoTipo = 0;
						if (rightCompare(cadena, ' COMO REAL;')) { largoTipo = 11; tipoDef = VT_NUMERICA; }
						else if (rightCompare(cadena, ' COMO ENTERO;')) { largoTipo = 13; tipoDef = VT_NUMERICA_ENTERA; }
						else if (rightCompare(cadena, ' COMO LOGICO;')) { largoTipo = 13; tipoDef = VT_LOGICA; }
						else if (rightCompare(cadena, ' COMO CARACTER;')) { largoTipo = 15; tipoDef = VT_CARACTER; }
						// validar nombres de variables (el original pone ',' antes del tipo)
						const cutPos = cadena.length - largoTipo;
						cadena = cadena.substring(0, cutPos) + ',' + cadena.substring(cutPos + 1);
						const listaNombres = cadena.substring(0, cadena.length - largoTipo + 1);
						const isEntero = tvEq0(tipoDef, VT_NUMERICA_ENTERA);
						const partsD = [];
						{
							let tmp3 = 0, tmp2 = 0;
							for (let tmp1 = 0; tmp1 < listaNombres.length; tmp1++) {
								const ch = listaNombres[tmp1];
								if (ch === '(') tmp2++;
								if (ch === ')') tmp2--;
								if (tmp2 === 0 && ch === ',') { partsD.push(listaNombres.substring(tmp3, tmp1)); tmp3 = tmp1 + 1; }
							}
						}
						await softLoop(partsD, (nombre) => {
							if (nombre.indexOf('(') === -1) {
								if (!checkVariable(nombre, inter)) err('Identificador no válido (' + nombre + ').', 48);
								else {
									if (inter.memoria.esArgumento(nombre)) err('No debe redefinir el tipo de un argumento.', 222);
									inter.memoria.definirTipo(nombre, tipoDef, isEntero);
								}
							} else {
								err('No debe utilizar subíndices (' + nombre.substring(0, nombre.indexOf('(')) + ').', 212);
							}
						});
						cadena = cadena.substring(0, cutPos) + ' ' + cadena.substring(cutPos + 1); // restaurar
					}
				}
			}
			if (it === IT.ESCRIBIR || it === IT.ESCRIBIRNL) {
				if (cadena === '' || cadena === ';') err('Faltan parámetros.', 53);
				else {
					let tmp = cadena[cadena.length - 1] === ';' ? cadena.substring(0, cadena.length - 1) + ',' : cadena + ',';
					let comillas = false, parentesis = 0, lastI = 0;
					const idxs = [];
					for (let i = 0; i < tmp.length; i++) idxs.push(i);
					await softLoop(idxs, (i) => {
						const ch = tmp[i];
						if (ch === "'") { comillas = !comillas; return; }
						else if (comillas) return;
						if (ch === '(') parentesis++;
						if (ch === ')') parentesis--;
						if (i > 0 && i < tmp.length - 1) {
							if (lazy && tmp[i] === ' ') tmp = tmp.substring(0, i) + ',' + tmp.substring(i + 1);
							if (tmp[i] === ' ' && tmp[i - 1] !== '&' && tmp[i - 1] !== '|' && tmp[i + 1] !== '&' && tmp[i + 1] !== '|')
								err('Se esperaba fin de expresión.', 54);
						}
						if (parentesis === 0 && tmp[i] === ',') {
							lastI = i + 1;
						}
					});
					cadena = tmp.substring(0, tmp.length - 1) + ';';
					if (noErrYet()) {
						await softLoop(splitTopLevel(tmp.substring(0, tmp.length - 1)), async (p) => {
							if (p.trim() !== '') await inter.evaluarEstatico(p, undefined, lineNo);
						});
					}
				}
			}
			if (it === IT.ESPERAR) {
				if (cadena === '' || cadena === ';') err('Faltan parámetros.', 217);
				else {
					let args = cadena;
					if (rightCompare(args, ' SEGUNDOS;')) args = args.substring(0, args.length - 10);
					else if (rightCompare(args, ' SEGUNDO;')) args = args.substring(0, args.length - 9);
					else if (rightCompare(args, ' MILISEGUNDOS;')) args = args.substring(0, args.length - 14);
					else if (rightCompare(args, ' MILISEGUNDO;')) args = args.substring(0, args.length - 13);
					else err('Falta unidad o unidad desconocida.', 218);
					if (noErrYet()) {
						const idxsE = [];
						for (let ti = 0; ti < args.length; ti++) idxsE.push(ti);
						await softLoop(idxsE, (ti) => {
							if (args[ti] === ' ') err('Se esperaba una sola expresión.', 240);
						});
						const res = await inter.evaluarEstatico(args, VT_NUMERICA, lineNo);
						if (res.isOk() && !res.canBeReal()) err('La longitud del intervalo debe ser numérica.', 219);
					}
				}
			}
			if (it === IT.DIMENSION) {
				if (cadena === '' || cadena === ';') err('Faltan parámetros.', 56);
				else {
					let tmp = cadena[cadena.length - 1] === ';' ? cadena.substring(0, cadena.length - 1) + ',' : cadena + ',';
					const partsM = [];
					{
						let tmp2 = 0, tmp3 = 0;
						for (let tmp1 = 0; tmp1 < tmp.length; tmp1++) {
							if (tmp[tmp1] === '(') tmp2++;
							if (tmp[tmp1] === ')') tmp2--;
							if (tmp2 === 0 && tmp[tmp1] === ',') { partsM.push(tmp.substring(tmp3, tmp1)); tmp3 = tmp1 + 1; }
						}
					}
					await softLoop(partsM, async (str) => {
						if (str.indexOf('(') === -1) {
							if (!checkVariable(str, inter)) err('Identificador no válido (' + str + ').', 59);
							else if (!inter.memoria.estaDefinida(str)) inter.memoria.definirTipo(str, tvClone(VT_DESCONOCIDO));
							err('Faltan subíndices.', 58);
						} else {
							const aname = str.substring(0, str.indexOf('('));
							if (!checkVariable(aname, inter)) err('Identificador no válido (' + aname + ').', 60);
							if (inter.memoria.esArgumento(aname)) err('No debe redimensionar un argumento.', 223);
							else if (noErrYet()) {
								let dimsPart = str.substring(str.indexOf('(') + 1);
								if (dimsPart.endsWith(')')) dimsPart = dimsPart.substring(0, dimsPart.length - 1);
								const dimExprs = splitTopLevel(dimsPart);
								const dims = [dimExprs.length];
								await softLoop(dimExprs, async (d) => {
									if (d.trim() === '') err('Parámetro nulo.', 61);
									const hasLetter = (() => { let inS = false; for (const ch of d) { if (ch === "'") inS = !inS; else if (!inS && esLetra(ch)) return true; } return false; })();
									if (hasLetter && !inter.lang.allowDynamicDimensions) err('Las dimensiones deben ser constantes.', 153);
									const res = await inter.evaluarEstatico(d, VT_NUMERICA, lineNo);
									if (!res.isOk()) { dims.push(-1); return; }
									if (!res.canBeReal()) err('No coinciden los tipos.', 62);
									dims.push(hasLetter ? -1 : res.asInt());
								});
								inter.memoria.agregarArreglo(aname, dims);
							}
						}
					});
				}
			}
			if (it === IT.LEER) {
				if (cadena === '' || cadena === ';') err('Faltan parámetros.', 63);
				else {
					let tmp = cadena[cadena.length - 1] === ';' ? cadena.substring(0, cadena.length - 1) + ',' : cadena + ',';
					let parentesis = 0, inStr = false;
					const idxsL = [];
					for (let i = 0; i < tmp.length; i++) idxsL.push(i);
					await softLoop(idxsL, (i) => {
						const ch = tmp[i];
						if (ch === "'") { inStr = !inStr; return; }
						if (inStr) return;
						if (ch === '(') parentesis++;
						if (ch === ')') parentesis--;
						if (i > 0 && i < tmp.length - 1) {
							if (lazy && tmp[i] === ' ') tmp = tmp.substring(0, i) + ',' + tmp.substring(i + 1);
							if (tmp[i] === ' ' && tmp[i - 1] !== '&' && tmp[i - 1] !== '|' && tmp[i + 1] !== '&' && tmp[i + 1] !== '|')
								err('Se esperaba fin de expresión.', 64);
						}
					});
					cadena = tmp.substring(0, tmp.length - 1) + ';';
					await softLoop(splitTopLevel(tmp.substring(0, tmp.length - 1)), async (vname) => {
						if (vname.trim() === '') return;
						const pi = vname.indexOf('(');
						if (pi === -1) {
							if (!checkVariable(vname, inter)) err('Identificador no válido (' + vname + ').', 65);
							else {
								if (!inter.memoria.estaDefinida(vname)) inter.memoria.definirTipo(vname, tvClone(VT_DESCONOCIDO));
								if (inter.memoria.leerDims(vname)) err('Faltan subíndices para el arreglo (' + vname + ').', 255);
							}
						} else if (!inter.memoria.esArgumento(vname.substring(0, pi))) {
							const aname = vname.substring(0, pi);
							if (!checkVariable(aname, inter)) err('Identificador no válido (' + aname + ').', 66);
							else {
								if (!inter.memoria.estaDefinida(aname)) inter.memoria.definirTipo(aname, tvClone(VT_DESCONOCIDO));
								if (!inter.memoria.leerDims(aname)) err('La variable (' + aname + ') no es un arreglo.', 256);
								else if (noErrYet()) {
									await V.checkDims(inter, vname, { staticCountCode: 257, staticNumeric: true, staticNumericCode: 154 });
								}
							}
						}
					});
				}
			}
			if (it === IT.PARA) {
				let str = cadena;
				if (str.indexOf(' ') === -1) inter.parseErrors.push({ linea: lineNo, code: 70 });
				if (!rightCompareFixObj(str, ' HACER')) {
					if (lazy) { str += ' HACER'; cadena += ' HACER'; }
					else err('Falta HACER.', 71);
				}
				if (rightCompareFixObj(str, ' HACER')) {
					const asg = str.substring(0, str.indexOf(' '));
					if (asg.indexOf('<-') === -1) err('Se esperaba asignación.', 72);
					else if (asg === '<-' || rightCompare(asg, '<-HASTA') || rightCompare(asg, '<-CON PASO') || leftCompare(asg, '<-'))
						err('Asignación incompleta.', 73);
					else {
						// resto después de "CONTADOR<-": "(INIT) HASTA FIN [CON PASO P] HACER"
						const ci0 = cadena.indexOf('<-');
						let resto = ci0 !== -1 ? cadena.substring(ci0 + 2) : cadena.substring(cadena.indexOf(' ') + 1);
						// saltar el valor inicial (está entre paréntesis por el preprocesamiento)
						let pos = 0;
						if (resto[0] === '(') { let depth = 0, instr = false; for (pos = 0; pos < resto.length; pos++) { const ch = resto[pos]; if (ch === "'") instr = !instr; else if (!instr) { if (ch === '(') depth++; else if (ch === ')') { depth--; if (depth === 0) break; } } } pos++; }
						const cola = resto.substring(pos); // " HASTA FIN [CON PASO P] HACER"
						const posH = cola.indexOf(' HASTA ');
						const posC = cola.indexOf(' CON PASO ');
						if (posH === -1 && posC !== -1 && leftCompare(cola, ' CON PASO ')) {
							err('CON PASO va después de HASTA.', 216);
						} else if (posC !== -1 && posH !== -1 && posC < posH) {
							if (lazy) {
								// reordenar: "CON PASO P" al final
								const e = cola.indexOf(' ', posC + 10);
								const paso = e === -1 ? cola.substring(posC) : cola.substring(posC, e);
								const sinPaso = (e === -1 ? cola.substring(0, posC) : cola.substring(0, posC) + cola.substring(e));
								const sinHacer = sinPaso.substring(0, sinPaso.length - 6);
								cadena = cadena.substring(0, cadena.indexOf(' ') + 1) + resto.substring(0, pos) + sinHacer + paso + ' HACER';
							} else err('CON PASO va después de HASTA.', 216);
						} else if (posH === -1) {
							err('Falta HASTA.', 78);
						} else if (leftCompare(cola.substring(posH), ' HASTA HACER')) {
							err('Falta el valor final del PARA.', 79);
						} else {
							const despues = cola.substring(posH + 7, cola.length - 6); // entre HASTA y HACER
							const pc2 = despues.indexOf(' CON PASO ');
							if (pc2 !== -1) {
								if (despues.substring(pc2 + 10).trim() === '') err('Falta el valor del paso.', 258);
							} else if (rightCompare(despues, ' CON PASO')) {
								err('Falta el valor del paso.', 258);
							}
						}
					}
				}
			}
			if (it === IT.PARA && noErrYet()) {
				// chequeo estático de tipos sobre la forma normalizada (como el original)
				const ciC = cadena.indexOf('<-');
				const contador = ciC !== -1 ? cadena.substring(0, ciC) : cadena.substring(0, cadena.indexOf(' '));
				if (!checkVariable(contador, inter)) err('Identificador no válido (' + contador + ').', 74);
				inter.memoria.definirTipo(contador, VT_NUMERICA);
				const ci0b = cadena.indexOf('<-');
				let resto2 = ci0b !== -1 ? cadena.substring(ci0b + 2) : cadena.substring(cadena.indexOf(' ') + 1);
				let initEnd = 0;
				if (resto2[0] === '(') { let depth = 0, instr2 = false; for (initEnd = 0; initEnd < resto2.length; initEnd++) { const ch = resto2[initEnd]; if (ch === "'") instr2 = !instr2; else if (!instr2) { if (ch === '(') depth++; else if (ch === ')') { depth--; if (depth === 0) break; } } } initEnd++; }
				const initExpr = resto2.substring(1, initEnd - 1);
				const cola2 = resto2.substring(initEnd);
				const pH2 = cola2.indexOf(' HASTA ');
				const resto3 = cola2.substring(pH2 + 7, cola2.length - 6);
				const pC2 = resto3.indexOf(' CON PASO ');
				const finalExpr = pC2 === -1 ? resto3 : resto3.substring(0, pC2);
				const pasoExpr = pC2 === -1 ? null : resto3.substring(pC2 + 10);
				const rC = await inter.evaluarEstatico(contador, VT_NUMERICA, lineNo);
				if (rC.isOk() && !rC.canBeReal()) err('No coinciden los tipos.', 76);
				const rI = await inter.evaluarEstatico(initExpr, VT_NUMERICA, lineNo);
				if (rI.isOk() && !rI.canBeReal()) err('No coinciden los tipos.', 77);
				const rF = await inter.evaluarEstatico(finalExpr, VT_NUMERICA, lineNo);
				if (rF.isOk() && !rF.canBeReal()) err('No coinciden los tipos.', pC2 === -1 ? 80 : 81);
				if (pasoExpr !== null) {
					const rP = await inter.evaluarEstatico(pasoExpr, VT_NUMERICA, lineNo);
					if (rP.isOk() && !rP.canBeReal()) err('No coinciden los tipos.', 84);
				}
			}
			if (it === IT.PARACADA) {
				let str = cadena;
				if (str.indexOf(' ') === -1) inter.parseErrors.push({ linea: lineNo, code: 70 });
				if (!rightCompareFixObj(str, ' HACER')) {
					if (lazy) { str += ' HACER'; cadena += ' HACER'; }
					else err('Falta HACER.', 71);
				}
				let pi = 0;
				while (pi < str.length && str[pi] !== ' ') pi++;
				if (!checkVariable(str.substring(0, pi), inter)) inter.parseErrors.push({ linea: lineNo, code: 259 });
				if (str.substring(pi, pi + 4) === ' EN ') cadena = cadena.substring(0, pi) + ' DE ' + cadena.substring(pi + 4);
				else if (str.substring(pi, pi + 4) !== ' DE ') err('Se esperaba DE o EN.', 260);
				else {
					const arr = cadena.substring(cadena.indexOf(' DE ') + 4, cadena.length - 6);
					if (!checkVariable(arr, inter)) err('Identificador no válido (' + arr + ').', 261);
				}
			}
			if (it === IT.OPCION) {
				if (lazy) cadena = cadena.replace(/ O /g, ',').replace(/\|/g, ',');
				if (!cadena.endsWith(':')) cadena += ':';
				if (noErrYet()) {
					const forced = inter.lang.integerOnlySwitch ? VT_NUMERICA : VT_CARACTER_O_NUMERICA;
					await softLoop(splitTopLevel(cadena.substring(0, cadena.length - 1)), async (o) => {
						const res = await inter.evaluarEstatico(o, forced, lineNo);
						if (res.isOk() && !res.canBeReal() && inter.lang.integerOnlySwitch)
							err('Las opciones deben ser de tipo numérico.', 203);
					});
				}
			}
			if (it === IT.ASIGNAR) {
				const posFlecha = cadena.indexOf('<-');
				if (posFlecha === -1) err('Asignación incompleta.', 85);
				else {
					const vname = cadena.substring(0, posFlecha);
					if (!vname.length) err('Asignación incompleta.', 85);
					else if (!checkVariable(vname.replace(/\(.*$/, ''), inter)) err('Identificador no válido (' + vname + ').', 86);
					else if (noErrYet()) {
						// rhs: quitar paréntesis externos añadidos y ; final
						let rhs = cadena.substring(posFlecha + 2);
						if (rhs.endsWith(';')) rhs = rhs.substring(0, rhs.length - 1);
						if (rhs.startsWith('(') && rhs.endsWith(')')) rhs = rhs.substring(1, rhs.length - 1);
						let tipoLeft = inter.memoria.leerTipo(vname);
						tipoLeft.rounded = false;
						const res = await inter.evaluarEstatico(rhs, tvIsOk(tipoLeft) ? tipoLeft : tvClone(VT_DESCONOCIDO), lineNo);
						if (res.isOk() && !tvCanBe(res.type, tipoLeft)) err('No coinciden los tipos.', 125);
						else { res.type.rounded = false; inter.memoria.definirTipo(vname, res.type); }
					}
				}
			}
			if (it === IT.SI) {
				if (cadena === '') err('Falta la condición en la estructura Si-Entonces.', 90);
				else {
					// si hay una instrucción tras la condición en la misma línea, partirla (sintaxis flexible)
					{
						let comillasSI = false, foundSI = -1;
						for (let tmp1 = 0; tmp1 < cadena.length; tmp1++) {
							if (cadena[tmp1] === "'") comillasSI = !comillasSI;
							if (tmp1 > 0 && tmp1 < cadena.length - 1) {
								if (!comillasSI && cadena[tmp1] === ' ' && cadena[tmp1 - 1] !== '&' && cadena[tmp1 - 1] !== '|' && cadena[tmp1 + 1] !== '&' && cadena[tmp1 + 1] !== '|') {
									foundSI = tmp1;
									break;
								}
							}
						}
						if (foundSI !== -1) {
							if (lazy) {
								insertNext(trimEsp(cadena.substring(foundSI)));
								cadena = trimEsp(cadena.substring(0, foundSI));
							} else err('Se esperaba ENTONCES o fin de expresión.', 91);
						}
					}
					if (noErrYet()) {
						const res = await inter.evaluarEstatico(cadena, VT_LOGICA, lineNo);
						if (res.isOk() && !res.canBeLogic()) err('No coinciden los tipos.', 92);
					}
				}
			}
			if (it === IT.HASTAQUE || it === IT.MIENTRASQUE) {
				if (cadena === '' || cadena === ';') err('Falta la condición en la estructura Repetir.', 93);
				else {
					if (cadena[cadena.length - 1] === ';') cadena = cadena.substring(0, cadena.length - 1);
					if (noErrYet()) {
						const res = await inter.evaluarEstatico(cadena, VT_LOGICA, lineNo);
						if (res.isOk() && !res.canBeLogic()) err('No coinciden los tipos.', 95);
					}
				}
			}
			if (it === IT.SEGUN) {
				if (cadena === 'HACER' || cadena === '') err('Falta la variable/expresión de control en la estructura Segun.', 96);
				else if (!rightCompareFixObj(cadena, ' HACER')) {
					if (lazy) cadena += ' HACER';
					else err('Falta HACER.', 97);
				} else if (noErrYet()) {
					const ctrl = cadena.substring(0, cadena.length - 6);
					const forced = inter.lang.integerOnlySwitch ? VT_NUMERICA : VT_CARACTER_O_NUMERICA;
					const res = await inter.evaluarEstatico(ctrl, forced, lineNo);
					if (res.isOk() && !res.canBeReal() && inter.lang.integerOnlySwitch) err('No coinciden los tipos.', 100);
				}
			}
			if (it === IT.MIENTRAS) {
				if (cadena === '' || cadena === 'HACER') err('Falta la condición en la estructura Mientras.', 101);
				else {
					if (rightCompare(cadena, ';')) {
						cadena = cadena.substring(0, cadena.length - 1);
					}
					if (!rightCompareFixObj(cadena, ' HACER')) {
						if (lazy) cadena += ' HACER';
						else err('Falta HACER.', 102);
					} else if (noErrYet()) {
						const cond = cadena.substring(0, cadena.length - 6);
						const res = await inter.evaluarEstatico(cond, VT_LOGICA, lineNo);
						if (res.isOk() && !res.canBeLogic()) err('No coinciden los tipos.', 104);
					}
				}
			}
			const finAlgo = it === IT.FINSI || it === IT.FINPARA || it === IT.FINMIENTRAS || it === IT.FINPROCESO || it === IT.FINSUBPROCESO || it === IT.FINSEGUN;
			if (finAlgo || it === IT.REPETIR || it === IT.BORRARPANTALLA || it === IT.ESPERARTECLA) {
				if (finAlgo && cadena === ';') cadena = '';
				else if (cadena.length && cadena !== ';') { err('La instrucción no debe tener parámetros.', 105); }
			}
			if (it === IT.ERROR && cadena !== '' && cadena !== ';') {
				if (leftCompare(cadena, 'FIN ')) err('Instrucción no válida.', 99);
				else err('Instrucción no válida.', 106);
			}
			if (it === IT.INVOCAR) {
				const p = { v: 0 };
				const fname = nextToken(cadena, p);
				const func = inter.esFuncion(fname);
				if (!func) err('Subproceso no definido (' + fname + ').');
				else {
					if (tvIsOk0(func.tipos[0])) inter.parseErrors.push({ linea: lineNo, code: 310 });
					let args = trimEsp(cadena.substring(p.v));
					if (args.endsWith(';')) args = args.substring(0, args.length - 1);
					if (args === '') args = '()';
					if (args === '()') {
						if (func.cant_arg !== 0) err('Se esperaban argumentos para el subproceso (' + fname + ').', 264);
					} else if (func.cant_arg === 0) {
						if (args !== '()') err('El subproceso (' + fname + ') no debe recibir argumentos.', 265);
					} else if (args[0] !== '(') {
						err('Los argumentos para invocar a un subproceso deben ir entre paréntesis.', 266);
					} else {
						const { buscarComa } = E;
						const closePar = buscarComa(args, 1, args.length - 1, ')');
						if (closePar !== -1) {
							// contar y validar argumentos
							let posComa = 0, lastPos = 0, cantArgs = 0;
							const argList = [];
							do {
								posComa = buscarComa(args, posComa + 1, closePar, ',');
								if (posComa === -1) posComa = closePar;
								argList.push(args.substring(lastPos + 1, posComa));
								cantArgs++; lastPos = posComa;
							} while (posComa !== closePar);
							const idxsA = [];
							for (let ai = 0; ai < argList.length && ai < func.cant_arg; ai++) idxsA.push(ai);
							await softLoop(idxsA, async (ai) => {
								const argActual = trimEsp(argList[ai]);
								if (!V.sirveParaReferencia(inter, argActual)) {
									if (func.pasajes[ai + 1] === 'referencia') err('No puede utilizar una expresión en un pasaje por referencia (' + argActual + ')', 268);
									else if (noErrYet()) await inter.evaluarEstatico(argActual, func.tipos[ai + 1], lineNo);
								}
							});
							if (cantArgs !== func.cant_arg) err('Cantidad de argumentos incorrecta para el subproceso (' + fname + ')', 268);
							else if (closePar !== args.length - 1) err('Se esperaba fin de instrucción.', 269);
						}
					}
				}
			}
			} catch (e) {
				if (e instanceof PSeIntError && e.isSyntax) {
					inter.parseErrors.push({ linea: lineNo, code: e.code || 0 });
				} else throw e;
			}

			/* ---- control de cierre de bucles ---- */
			if (it === IT.FINSEGUN) {
				if (bucles.length && bucles[bucles.length - 1].type === IT.SEGUN) bucles.pop();
				else err('FINSEGUN mal colocado.', 107);
			}
			if (it === IT.FINPARA) {
				if (bucles.length && (bucles[bucles.length - 1].type === IT.PARA || bucles[bucles.length - 1].type === IT.PARACADA)) bucles.pop();
				else err('FINPARA mal colocado.', 108);
			}
			if (it === IT.FINMIENTRAS) {
				if (bucles.length && bucles[bucles.length - 1].type === IT.MIENTRAS) bucles.pop();
				else err('FINMIENTRAS mal colocado.', 109);
			}
			if (it === IT.FINSI) {
				if (bucles.length && (bucles[bucles.length - 1].type === IT.SI || bucles[bucles.length - 1].type === IT.SINO)) bucles.pop();
				else err('FINSI mal colocado.', 110);
			}
			if (it === IT.HASTAQUE || it === IT.MIENTRASQUE) {
				if (bucles.length && bucles[bucles.length - 1].type === IT.REPETIR) bucles.pop();
				else err(it === IT.MIENTRASQUE ? 'MIENTRAS QUE mal colocado.' : 'HASTA QUE mal colocado.', it === IT.MIENTRASQUE ? 270 : 111);
			}
			if (x > 0 && it === IT.SINO && (programa.lines[x - 1].type === IT.SI || programa.lines[x - 1].type === IT.ENTONCES)) {
				err('Debe haber acciones en la salida por verdadero.', 113);
			}

			programa.lines[x].type = it;
			if ((it === IT.NULL || it === IT.ERROR) && (cadena.length === 0 || cadena === ';')) { programa.erase(x); continue; }
			programa.lines[x].text = type2str(it, cadena);
			x++;
			} catch (e) {
				if (e instanceof PSeIntError && e.isSyntax) {
					inter.parseErrors.push({ linea: e.linea === -1 ? lineNo : e.linea, code: e.code || 0 });
					x++;
					continue;
				}
				throw e;
			}
		}
		while (bucles.length) {
			try { errUnclosed(bucles.pop()); }
			catch (e) { inter.parseErrors.push({ linea: e.linea, code: e.code || 0 }); }
		}
		if (!haveProceso) {
			const firstLine = programa.lines.length ? programa.lines[0].userLine : 1;
			inter.parseErrors.push({ linea: firstLine, code: 273 });
		}
		programa.lines.pop(); // línea en blanco final
		return programa;

		function errUnclosed(b) {
			const mapa = {
				[IT.PARA]: ['Falta cerrar PARA.', 114], [IT.PARACADA]: ['Falta cerrar PARA.', 114],
				[IT.REPETIR]: ['Falta cerrar REPETIR.', 115], [IT.MIENTRAS]: ['Falta cerrar MIENTRAS.', 116],
				[IT.SI]: ['Falta cerrar SI.', 117], [IT.SINO]: ['Falta cerrar SI.', 117], [IT.SEGUN]: ['Falta cerrar SEGUN.', 118],
				[IT.PROCESO]: ['Falta cerrar ALGORITMO/PROCESO.', 119], [IT.SUBPROCESO]: ['Falta cerrar FUNCION/SUBPROCESO.', 119]
			};
			const e = mapa[b.type] || ['Falta cerrar estructura.', 0];
			throw new PSeIntError(e[0], b.userLine, true, e[1]);
		}
	}

	function tvSet0(a, b) { a.cb_log = a.cb_log && b.cb_log; a.cb_num = a.cb_num && b.cb_num; a.cb_car = a.cb_car && b.cb_car; return (a.cb_log ? 1 : 0) + (a.cb_num ? 1 : 0) + (a.cb_car ? 1 : 0) !== 0; }
	function tvIsOk0(t) { return (t.cb_log ? 1 : 0) + (t.cb_num ? 1 : 0) + (t.cb_car ? 1 : 0) !== 0; }
	function tvEq0(a, b) { return a.cb_log === b.cb_log && a.cb_num === b.cb_num && a.cb_car === b.cb_car; }
	/* partir por comas de nivel superior (respeta paréntesis y strings) */
	function splitTopLevel(s) {
		const parts = [];
		let depth = 0, inStr = false, last = 0;
		for (let i = 0; i < s.length; i++) {
			const ch = s[i];
			if (ch === "'") inStr = !inStr;
			else if (!inStr) {
				if (ch === '(') depth++;
				else if (ch === ')') depth--;
				else if (ch === ',' && depth === 0) { parts.push(s.substring(last, i)); last = i + 1; }
			}
		}
		parts.push(s.substring(last));
		return parts;
	}

	function fixParenSpacing(s) {
		let out = '';
		let inStr = false;
		for (let i = 0; i < s.length; i++) {
			const c = s[i];
			if (c === "'") { inStr = !inStr; out += c; continue; }
			if (!inStr) {
				if (c === '(' && out.length && esLetra(out[out.length - 1])) out += ' ';
				if (c === ')' && i + 1 < s.length && esLetra(s[i + 1])) { out += c + ' '; continue; }
			}
			out += c;
		}
		return out;
	}
	function replaceIfFound(cadena, str1) {
		const x = findSkippingStrings(cadena, str1);
		if (x !== -1) {
			replaceIfFound.lastCadena = cadena.substring(0, x) + cadena.substring(x + str1.length);
			return true;
		}
		replaceIfFound.lastCadena = cadena;
		return false;
	}
	replaceIfFound.lastCadena = '';
	function findSkippingStrings(s, sub) {
		let inStr = false;
		for (let i = 0; i + sub.length <= s.length; i++) {
			const c = s[i];
			if (c === "'" || c === '"') inStr = !inStr;
			if (!inStr && s.substring(i, i + sub.length) === sub) return i;
		}
		return -1;
	}
	function replaceWord(s, from, to) {
		let p = s.indexOf(from);
		while (p !== -1) { s = s.substring(0, p) + to + s.substring(p + from.length); p = s.indexOf(from, p + to.length); }
		return s;
	}
	function rightCompareFixObj(s, e) {
		let fix = e[0] === ' ';
		if (fix) e = e.substring(1);
		const le = e.length, ls = s.length;
		if (ls < le) return false;
		if (le === ls) return s === e;
		return s.substring(ls - le) === e;
	}
	// alias usado en la detección de SI...ENTONCES (equivalente al RightCompareFix del original)
	function rightCompareFixStr(s, e) { return rightCompareFixObj(s, e); }
	function lastIndexOfSpace(s, from) {
		for (let i = Math.min(from, s.length - 1); i >= 0; i--) if (s[i] === ' ') return i;
		return -1;
	}

	const API = { parse, IT, isSequential, synCheckAux1, synCheckAux2, synCheckAux3, type2str, nextToken, parsearCabeceraDeSubProceso, extraerNombreDeSubProceso, checkVariable, Programa };
	if (typeof module !== 'undefined' && module.exports) module.exports = API;
	else window.PseudoParser = API;
})();
