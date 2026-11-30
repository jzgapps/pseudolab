/* ============================================================
 * PseudoLab - Evaluador de expresiones (new_evaluar.cpp)
 * Precedencia: , < O/| < Y/& < NO/~ < = < <,>,<=,>=,<> < +,- < *,/,%,MOD < ^
 * Comparaciones numéricas difusas con epsilon=1e-11 (como PSeInt)
 * ============================================================ */
'use strict';

(function () {
	const E = (typeof module !== 'undefined' && module.exports) ? require('./engine-core.js') : window.PseudoCore;
	const { EPS, tv, VT_LOGICA, VT_NUMERICA, VT_CARACTER, VT_DESCONOCIDO, VT_ERROR, VT_CARACTER_O_NUMERICA,
		tvSet, tvIntersect, tvIsOk, tvIsKnown, tvEq, tvCanBe, tvClone, DataValue, buscarComa, esLetra, palabraReservada, PSeIntError } = E;

	/* tabla de operadores del original */
	const OPERADORES = [
		{ oper: ',', level: 0, right: true },
		{ oper: '|', level: 1, right: true },
		{ oper: '&', level: 2, right: true },
		{ oper: '~', level: 2, right: false },
		{ oper: '!', level: 2, right: true },
		{ oper: '=', level: 3, right: true },
		{ oper: '<', level: 4, right: true },
		{ oper: '>', level: 4, right: true },
		{ oper: '+', level: 8, right: true },
		{ oper: '-', level: 8, right: true },
		{ oper: '*', level: 10, right: true },
		{ oper: '/', level: 10, right: true },
		{ oper: '%', level: 10, right: true },
		{ oper: '^', level: 12, right: true },
		{ oper: ' ', level: 14, right: true }
	];
	const MAX_IND = OPERADORES.length - 1;

	/* BuscarOperador: encuentra el operador principal (menor precedencia, asoc. der.) */
	function buscarOperador(expr, p1obj, p2obj) {
		let p1 = p1obj.v, p2 = p2obj.v;
		let parentesisExternos = true;
		let indiceOperador = MAX_IND, posicionOperador = -1;
		while (parentesisExternos) {
			const c0 = expr[p1]; let i = p1;
			parentesisExternos = i <= p2 && c0 === '(';
			let comillas = false, parentesis = 0, c = c0;
			while (i <= p2) {
				c = expr[i];
				if (c === '"' || c === "'") comillas = !comillas;
				else if (!comillas) {
					if (c === '(' || c === '[') parentesis++;
					else if (c === ')' || c === ']') parentesis--;
					else if (parentesis === 0) {
						parentesisExternos = false;
						if ((c < 'A' || c > 'Z') && (c < '0' || c > '9')) {
							let j = 0;
							while (j < MAX_IND && c !== OPERADORES[j].oper) j++;
							if (j !== MAX_IND && (OPERADORES[j].level < OPERADORES[indiceOperador].level ||
								(OPERADORES[j].right && OPERADORES[j].level === OPERADORES[indiceOperador].level))) {
								posicionOperador = i;
								indiceOperador = j;
								const nc = expr[i + 1];
								if ((c === '<' || c === '>' || c === '=') && (nc === '=' || nc === '>')) i++;
								else if ((c === '&' || c === '|') && (nc === '|' || nc === '&')) i++;
							}
						}
					}
				}
				c = expr[++i];
			}
			if (parentesisExternos) { p1++; p2--; }
		}
		p1obj.v = p1; p2obj.v = p2;
		return posicionOperador;
	}

	/* DeterminarTipo (tipo estático de una expresión, sin evaluar) */
	function determinarTipo(inter, expr, p1, p2) {
		if (p2 < p1) return tvClone(VT_DESCONOCIDO);
		const o1 = { v: p1 }, o2 = { v: p2 };
		const posOp = buscarOperador(expr, o1, o2);
		p1 = o1.v; p2 = o2.v;
		if (posOp === -1) {
			const c = expr[p1];
			if (c === "'" || c === '"') return tvClone(VT_CARACTER);
			else if ((c >= '0' && c <= '9') || c === '.' || c === '+' || c === '-') return tvClone(VT_NUMERICA);
			else if (expr.substring(p1, p2 + 1) === 'VERDADERO' || expr.substring(p1, p2 + 1) === 'FALSO') return tvClone(VT_LOGICA);
			else {
				const pp = expr.indexOf('(', p1);
				if (pp !== -1 && pp <= p2) {
					const func = inter.esFuncion(expr.substring(p1, pp));
					if (func) return tvClone(func.tipos[0]);
				}
				return inter.memoria.leerTipo(expr.substring(p1, p2 + 1));
			}
		} else {
			const op = expr[posOp];
			const p1b = posOp - 1, p2a = posOp + 1;
			switch (op) {
				case '|': case '&': case '~': case '=': case '<': case '>': case '!': return tvClone(VT_LOGICA);
				case '+': {
					let a1 = p1, b2 = p2;
					let t1 = determinarTipo(inter, expr, a1, p1b);
					let t2 = determinarTipo(inter, expr, p2a, b2);
					tvIntersect(t1, VT_CARACTER_O_NUMERICA); tvIntersect(t2, VT_CARACTER_O_NUMERICA);
					if (!tvIntersect(t1, t2) || !tvIntersect(t2, t1)) return tvClone(VT_ERROR);
					return t1;
				}
				case '-': case '*': case '/': case '^': case '%': return tvClone(VT_NUMERICA);
			}
		}
		return tvClone(VT_DESCONOCIDO);
	}

	/* AplicarTipo: aplica un tipo forzado a las variables de la expresión */
	function aplicarTipo(inter, expr, p1, p2, tipo) {
		if (p2 < p1) return true;
		const o1 = { v: p1 }, o2 = { v: p2 };
		const posOp = buscarOperador(expr, o1, o2);
		p1 = o1.v; p2 = o2.v;
		if (posOp === -1) {
			const sub = expr.substring(p1, p2 + 1);
			const c = sub[0];
			if (sub === 'VERDADERO' || sub === 'FALSO') return tipo.cb_log;
			if (c === '.' || (c >= '0' && c <= '9')) return tipo.cb_num;
			if (c === "'") return tipo.cb_car;
			const p = sub.indexOf('(');
			if (p !== -1) {
				const fname = sub.substring(0, p);
				const f = inter.esFuncion(fname, true);
				if (f) { const tvv = tvClone(f.tipos[0]); return tvIntersect(tvv, tipo); }
			}
			return inter.memoria.definirTipo(sub, tipo);
		} else {
			const op = expr[posOp];
			if (op === '=' || op === '<' || op === '>' || op === '~' || op === '!') return tipo.cb_log;
			const p1b = posOp - 1, p2a = posOp + 1;
			let a1 = p1, b2 = p2;
			const t1 = determinarTipo(inter, expr, a1, p1b);
			if (!tvEq(t1, tipo) && !aplicarTipo(inter, expr, a1, p1b, tipo)) return false;
			const t2 = determinarTipo(inter, expr, p2a, b2);
			if (!tvEq(t2, tipo) && !aplicarTipo(inter, expr, p2a, b2, tipo)) return false;
			return true;
		}
	}

	/* EvaluarFuncion: llamada a función predefinida o subproceso */
	async function evaluarFuncion(inter, func, argumentos, forcedTipo, forExpresion) {
		const err = (m, code) => inter.runtimeError(m, code);
		if (forExpresion && !tvIsOk(func.tipos[0])) {
			err('El subproceso (' + (func.id || '') + ') no devuelve ningún valor.', 278);
			return DataValue.error();
		}
		// contar argumentos
		let b = 0, ca = argumentos[1] === ')' ? 0 : 1;
		const l = argumentos.length - 1;
		if (ca === 1) { while ((b = buscarComa(argumentos, b + 1, l, ',')) > 0) ca++; }
		if (func.cant_arg !== ca) {
			err('Cantidad de argumentos incorrecta para el subproceso (' + (func.id || '') + ')', 279);
			return DataValue.error();
		}
		const argVals = [], argPasajes = [];
		b = 0;
		for (let i = 0; i < ca; i++) {
			let b2 = buscarComa(argumentos, b + 1, l, ',');
			if (b2 === -1) b2 = l;
			const p1 = b + 1, p2 = b2 - 1; b = b2;
			if (!aplicarTipo(inter, argumentos, p1, p2, func.tipos[i + 1])) {
				err('Tipo de dato incorrecto en el argumento ' + (i + 1) + ' (' + argumentos.substring(p1, p2 + 1) + ')', 280);
				return DataValue.error();
			}
			const argActual = argumentos.substring(p1, p2 + 1);
			if (esArreglo(inter, argActual)) { // arreglos siempre por referencia
				if (func.pasajes[i + 1] === 'valor' && func.func === null) {
					err('Los arreglos solo pueden pasarse a subprocesos/funciones por referencia (' + argActual + ')', 281);
					return DataValue.error();
				}
				argPasajes[i] = 'referencia'; argVals[i] = DataValue.str(argActual);
			} else if (func.pasajes[i + 1] === 'referencia') {
				if (!sirveParaReferencia(inter, argActual)) {
					err('No puede utilizar una expresión en un pasaje por referencia (' + argActual + ')', 268);
					return DataValue.error();
				}
				argPasajes[i] = 'referencia';
				let refName = argActual;
				if (refName.indexOf('(') !== -1) { const cd = await checkDims(inter, refName); if (cd === false) return DataValue.error(); refName = cd; }
				argVals[i] = DataValue.str(refName);
			} else {
				argPasajes[i] = 'valor';
				argVals[i] = await evaluar(inter, argumentos, p1, p2, func.tipos[i + 1]);
			}
		}
		let ret = DataValue.empty(tvClone(VT_DESCONOCIDO));
		if (!func.func && !inter.running) {
			// análisis estático (SynCheck): no ejecutar el cuerpo, solo tipar
			return DataValue.empty(tvClone(func.tipos[0]));
		}
		if (func.func) { // predefinida
			for (let i = 0; i < func.cant_arg; i++) {
				if (argVals[i].canBeString() && esArreglo(inter, argVals[i].asString())) {
					err('La función espera un único valor, pero recibe un arreglo (' + argVals[i].asString() + ')', 282);
					return DataValue.error();
				}
			}
			ret = func.func(argVals);
		} else { // subproceso del usuario
			const callerMemoria = inter.memoria;
			inter.memoria = new E.Memoria(inter, func);
			for (let i = 0; i < func.cant_arg; i++) {
				if (argPasajes[i] === 'valor') {
					inter.memoria.escribirValor(func.nombres[i + 1], argVals[i]);
					inter.memoria.definirTipo(func.nombres[i + 1], argVals[i].type);
					if (inter.lang.forceDefineVars && inter.running) inter.memoria.definirTipo(func.nombres[i + 1], argVals[i].type, argVals[i].type.rounded);
				} else {
					inter.memoria.agregarAlias(func.nombres[i + 1], argVals[i].asString(), callerMemoria);
				}
			}
			inter.callStack.push({ name: func.id, line: inter.currentUserLine });
			try {
				await inter.ejecutarRango(func.line_start + 1, func.line_end - 1);
			} catch (e) {
				inter.callStack.pop();
				inter.memoria = callerMemoria;
				throw e;
			}
			inter.callStack.pop();
			if (func.nombres[0].length) {
				ret = inter.memoria.leerValor(func.nombres[0]);
				ret.type = inter.memoria.leerTipo(func.nombres[0]);
			}
			inter.memoria = callerMemoria;
		}
		if (forcedTipo && !tvIntersect(ret.type, forcedTipo)) { /* tolerante como el original */ }
		return ret;
	}

	function esArreglo(inter, nombre) {
		return nombre.indexOf('(') === -1 && inter.memoria.existe(nombre) && !!inter.memoria.leerDims(nombre);
	}

	/* sirveParaReferencia: nombre o nombre(indices) */
	function sirveParaReferencia(inter, s) {
		let p = 0; const l = s.length; let parentesis = 0, inName = true;
		while (p < l) {
			if (s[p] === '(') {
				if (inName) { if (!checkVarLocal(inter, s.substring(0, p))) return false; inName = false; }
				parentesis++;
			} else if (s[p] === ')') parentesis--;
			else if (parentesis === 0 && !inName) return false;
			p++;
		}
		if (inName && !checkVarLocal(inter, s)) return false;
		return true;
	}
	function checkVarLocal(inter, str) {
		if (!str.length || !esLetra(str[0])) return false;
		for (let x = 0; x < str.length; x++) if (!esLetra(str[x]) && !(str[x] >= '0' && str[x] <= '9') && str[x] !== '_') return false;
		if (inter.esFuncion(str)) return false;
		if (palabraReservada(str)) return false;
		return true;
	}

	/* checkDims: valida subíndices. En análisis estático solo cuenta dimensiones
	   y evalúa sin chequear rangos (como el original); en ejecución valida todo. */
	async function checkDims(inter, strObj, opts) {
		opts = opts || {};
		const str = strObj.v !== undefined ? strObj.v : strObj;
		const pp = str.indexOf('(');
		const p2 = str.length - 1;
		const nombre = str.substring(0, pp);
		const adims = inter.memoria.leerDims(str);
		const err = (m, code) => inter.runtimeError(m, code);
		if (!adims) {
			if (!inter.running && inter.memoria.esArgumento(nombre)) return str; // argumento de subproceso: se verifica al invocar
			err('El identificador ' + str.substring(0, pp) + ' no corresponde a un arreglo o subproceso', 202);
			return false;
		}
		// contar dimensiones
		let b = pp, ca = 1;
		while ((b = buscarComa(str, b + 1, p2, ',')) > 0) ca++;
		if (adims[0] !== ca) {
			err('Cantidad de índices incorrecta para el arreglo (' + nombre + ')', inter.running ? (opts.countCode || 300) : (opts.staticCountCode || 299));
			return false;
		}
		if (!inter.running) {
			// análisis estático: evaluar índices sin chequear rangos ni enteridad
			let sb = pp;
			for (let i = 0; i < ca; i++) {
				const np2 = buscarComa(str, sb + 1, str.length, ',');
				const endIdx = np2 === -1 ? p2 : np2 - 1;
				const t = (await evaluar(inter, str, sb + 1, endIdx, opts.staticNumeric ? VT_NUMERICA : undefined)).type;
				if (!tvIsOk(t)) return false;
				if (opts.staticNumeric && !t.cb_num) {
					err('No coinciden los tipos.', opts.staticNumericCode || 154);
					return false;
				}
				sb = np2 === -1 ? p2 + 1 : np2;
			}
			return str; // sin canonicalizar (los índices no se evalúan en estático)
		}
		let nombreFinal = nombre + '(';
		let str2 = str.substring(0, str.length - 1) + ',';
		let ppi = pp;
		for (let i = 0; i < ca; i++) {
			const np = buscarComa(str2, ppi + 1, str2.length - 1, ',') - 1;
			const ret = await evaluar(inter, str2, ppi + 1, np, VT_NUMERICA);
			if (!ret.isOk()) return false;
			const idx = ret.asInt();
			if (Math.trunc(ret.asReal()) !== idx || ret.asReal() !== idx) {
				err('Subíndice no entero (' + ret.forUser() + ')', 301);
				return false;
			}
			if (inter.lang.baseZeroArrays) {
				if (idx < 0 || idx > adims[i + 1] - 1) { err('Subíndice (' + ret.forUser() + ') fuera de rango (0...' + (adims[i + 1] - 1) + ')', 302); return false; }
			} else {
				if (idx < 1 || idx > adims[i + 1]) { err('Subíndice (' + ret.forUser() + ') fuera de rango (1...' + adims[i + 1] + ')', 303); return false; }
			}
			nombreFinal += ret.forUser() + ',';
			ppi = np + 1;
		}
		nombreFinal = nombreFinal.substring(0, nombreFinal.length - 1) + ')';
		if (strObj.v !== undefined) strObj.v = nombreFinal;
		return nombreFinal;
	}

	/* Evaluar: núcleo recursivo */
	async function evaluar(inter, expr, p1, p2, forcedTipo) {
		const err = (m, code) => inter.runtimeError(m, code);
		const o1 = { v: p1 }, o2 = { v: p2 };
		const posOp = buscarOperador(expr, o1, o2);
		p1 = o1.v; p2 = o2.v;
		if (posOp !== -1 && expr[posOp] === ',') { err('Se esperaba solo una expresión', 284); return DataValue.error(); }
		if (posOp === -1) {
			if (p2 < p1) return DataValue.empty(forcedTipo ? tvClone(forcedTipo) : tvClone(VT_DESCONOCIDO));
			const c = expr[p1];
			if (c === "'" || c === '"') {
				return DataValue.str(expr.substring(p1 + 1, p2));
			} else if ((c >= '0' && c <= '9') || c === '.' || c === '-' || c === '+') {
				const v = parseFloat(expr.substring(p1, p2 + 1));
				return DataValue.real(isNaN(v) ? 0 : v);
			} else if (expr.substring(p1, p2 + 1) === 'VERDADERO' || expr.substring(p1, p2 + 1) === 'FALSO') {
				return DataValue.logic(expr.substring(p1, p2 + 1) === 'VERDADERO');
			} else {
				// buscar '(' saltando espacios: FOO1(2) o TRUNC (A/B)
				let pm = -1;
				for (let k = p1; k <= p2; k++) {
					const ch = expr[k];
					if (ch === ' ' || ch === '\t') continue;
					if (ch === '(') { pm = k; break; }
					// si es una letra/dígito/_, es parte del nombre; si es otra cosa, no hay paréntesis
					if (!(esLetra(ch) || (ch >= '0' && ch <= '9') || ch === '_')) break;
				}
				if (pm > p2) pm = -1;
				if (pm === -1) { // variable común
					const nombre = expr.substring(p1, p2 + 1);
					if (!inter.running && (palabraReservada(nombre) || nombre === inter.mainProcessName)) {
						err('Identificador no válido (' + nombre + ')', 285);
						return DataValue.error();
					}
					const func = inter.esFuncion(nombre);
					if (func) {
						if (func.cant_arg !== 0) { err('Faltan parámetros para la función (' + nombre + ')', 286); return DataValue.error(); }
						return await evaluarFuncion(inter, func, '()', forcedTipo, true);
					}
					if (inter.memoria.leerDims(nombre)) { err('Faltan subíndices para el arreglo (' + nombre + ')', 220); return DataValue.error(); }
					if (inter.lang.forceDefineVars && inter.running && !inter.memoria.estaDefinida(nombre)) { err('Variable no definida (' + nombre + ')', 210); return DataValue.error(); }
					if (inter.lang.forceInitVars && inter.running && !inter.memoria.estaInicializada(nombre)) { err('Variable no inicializada (' + nombre + ')', 215); return DataValue.error(); }
					return inter.memoria.leer(nombre);
				} else { // arreglo o función
					while (pm > p1 && (expr[pm - 1] === ' ' || expr[pm - 1] === '\t')) pm--;
					const nombre = expr.substring(p1, pm);
					const func = inter.esFuncion(nombre);
					if (func) {
						// el substring de argumentos puede empezar con espacios si los quité
						let argStart = pm;
						while (argStart <= p2 && expr[argStart] !== '(') argStart++;
						return await evaluarFuncion(inter, func, expr.substring(argStart, p2 + 1), forcedTipo, true);
					} else {
							if (palabraReservada(nombre)) { err('Identificador no válido (' + nombre + ')', 287); return DataValue.error(); }
						if (inter.lang.forceDefineVars && inter.running && !inter.memoria.estaDefinida(nombre)) { err('Variable no definida (' + nombre + ')', 209); return DataValue.error(); }
						let aux = expr.substring(p1, p2 + 1);
						const canon = await checkDims(inter, aux);
						if (canon !== false) {
							if (inter.lang.forceInitVars && inter.running && !inter.memoria.estaInicializada(canon)) {
								err('Posición no inicializada (' + canon + ')', 288);
								return DataValue.error();
							}
							return inter.memoria.leer(canon);
						}
						return DataValue.error();
					}
				}
			}
		} else {
			const op = expr[posOp], next = expr[posOp + 1];
			const p1a = p1; let p2a = posOp + 1;
			const p1b = posOp - 1, p2b = p2;
			if (next === '=' || next === '&' || next === '|' || next === '>') p2a++;
			const td1 = determinarTipo(inter, expr, p1a, p1b);
			const td2 = determinarTipo(inter, expr, p2a, p2b);
			if ((op !== '~' && !tvIsOk(td1)) || !tvIsOk(td2)) {
				if (op !== '~') await evaluar(inter, expr, p1a, p1b);
				await evaluar(inter, expr, p2a, p2b);
				return DataValue.error();
			}
			switch (op) {
				case '|': case '&': {
					if ((!tvEq(td1, VT_LOGICA) && !aplicarTipo(inter, expr, p1a, p1b, VT_LOGICA)) ||
						(!tvEq(td2, VT_LOGICA) && !aplicarTipo(inter, expr, p2a, p2b, VT_LOGICA))) {
						err('No coinciden los tipos (|/O, &/Y). Los operandos deben ser lógicos.', 289);
						return DataValue.error();
					}
					const s1 = await evaluar(inter, expr, p1a, p1b, VT_LOGICA);
					if (inter.running) {
						if (op === '|' && s1.asBool()) return DataValue.logic(true);
						if (op === '&' && !s1.asBool()) return DataValue.logic(false);
					}
					const s2 = await evaluar(inter, expr, p2a, p2b, VT_LOGICA);
					if (!s1.canBeLogic() || !s2.canBeLogic()) return DataValue.error();
					return DataValue.logic(op === '|' ? (s1.asBool() || s2.asBool()) : (s1.asBool() && s2.asBool()));
				}
				case '~': case '!': {
					if (op !== '!' || next !== '=') {
						if (p1a !== posOp) {
							const auxExp = expr.substring(0, posOp) + '(' + expr.substring(posOp, p2 + 1) + ')';
							return await evaluar(inter, auxExp, p1, p2 + 2, forcedTipo);
						}
						if (p2a > p2) err('Falta operando para la negación (~/NO).', 290);
						if (!tvEq(td2, VT_LOGICA) && !aplicarTipo(inter, expr, p2a, p2, VT_LOGICA)) {
							err('No coinciden los tipos (~ o NO). El operando debe ser lógico.', 291);
							return DataValue.error();
						}
						const s2 = await evaluar(inter, expr, p2a, p2b, VT_LOGICA);
						return DataValue.logic(!s2.asBool());
					}
					// cae a comparación <> (distinto)
					return await comparar(inter, '<', '>', expr, p1a, p1b, p2a, p2b, td1, td2, err);
				}
				case '<': case '>': case '=': {
					return await comparar(inter, op, next, expr, p1a, p1b, p2a, p2b, td1, td2, err);
				}
				case '+': {
					let t1 = tvClone(td1), t2 = tvClone(td2);
					if (tvCanBe(t1, VT_LOGICA) && !aplicarTipo(inter, expr, p1a, p1b, VT_CARACTER_O_NUMERICA)) {
						err('No coinciden los tipos (+). Los operandos deben ser numéricos o caracter.', 293);
						return DataValue.error();
					} else tvIntersect(t1, VT_CARACTER_O_NUMERICA);
					if (tvCanBe(t2, VT_LOGICA) && !aplicarTipo(inter, expr, p2a, p2b, VT_CARACTER_O_NUMERICA)) {
						err('No coinciden los tipos (+). Los operandos deben ser numéricos o caracter.', 294);
						return DataValue.error();
					} else tvIntersect(t2, VT_CARACTER_O_NUMERICA);
					if (!tvEq(t1, t2)) {
						const ot1 = tvClone(t1), ot2 = tvClone(t2);
						tvIntersect(t1, t2); tvIntersect(t2, ot1);
						if (!tvIsOk(t1) || !tvIsOk(t2) || (!tvEq(ot1, t1) && !aplicarTipo(inter, expr, p1a, p1b, t1)) || (!tvEq(ot2, t2) && !aplicarTipo(inter, expr, p2a, p2b, t2)) || !tvEq(t1, t2)) {
							err('No coinciden los tipos (+). Los operandos deben ser de igual tipo.', 295);
							return DataValue.error();
						}
					}
					let tipo;
					if (tvEq(t1, VT_NUMERICA) || tvEq(t2, VT_NUMERICA)) tipo = VT_NUMERICA;
					else if (tvEq(t1, VT_CARACTER) || tvEq(t2, VT_CARACTER)) tipo = VT_CARACTER;
					else tipo = VT_CARACTER_O_NUMERICA;
					const s1 = await evaluar(inter, expr, p1a, p1b, tipo);
					const s2 = await evaluar(inter, expr, p2a, p2b, tipo);
					if (!tvIntersect(s1.type, s2.type) || !tvIntersect(s2.type, s1.type)) {
						err('No coinciden los tipos (+). Los operandos deben ser de igual tipo.', 295);
						return DataValue.error();
					}
					if (tvEq(tipo, VT_CARACTER)) return DataValue.str(s1.asString() + s2.asString());
					return DataValue.real(s1.asReal() + s2.asReal());
				}
				case '-': case '*': case '/': case '^': case '%': {
					if ((!tvEq(td1, VT_NUMERICA) && !aplicarTipo(inter, expr, p1a, p1b, VT_NUMERICA)) ||
						(!tvEq(td2, VT_NUMERICA) && !aplicarTipo(inter, expr, p2a, p2b, VT_NUMERICA))) {
						err('No coinciden los tipos (+, -, *, /, ^, % o MOD). Los operandos deben ser numéricos.', 213);
						return DataValue.error();
					}
					const s1 = await evaluar(inter, expr, p1a, p1b, VT_NUMERICA);
					const s2 = await evaluar(inter, expr, p2a, p2b, VT_NUMERICA);
					if (!s1.canBeReal() || !s2.canBeReal()) return DataValue.error();
					let res = 0;
					const o1v = s1.asReal(), o2v = s2.asReal();
					if (op === '+') res = o1v + o2v;
					else if (op === '-') res = o1v - o2v;
					else if (op === '/') {
						if (o2v === 0) { if (inter.running) { err('División por cero', 296); return DataValue.error(); } res = 0; }
						else res = o1v / o2v;
					}
					else if (op === '*') res = o1v * o2v;
					else if (op === '%') {
						if (Math.floor(o2v) === 0) {
							if (inter.running) { err('El segundo operando para el operador MOD no puede ser cero', 316); return DataValue.error(); }
							res = 0;
						} else {
							if (o1v !== Math.floor(o1v) || o2v !== Math.floor(o2v)) {
								err('Los operandos para el operador MOD deben ser enteros', 298);
								return DataValue.error();
							}
							res = Math.trunc(o1v) % Math.trunc(o2v);
						}
					}
					else if (op === '^') res = Math.pow(o1v, o2v);
					return DataValue.real(res);
				}
			}
		}
		return DataValue.error();
	}

	/* comparaciones (=, <>, <, >, <=, >=) con epsilon difuso */
	async function comparar(inter, op, next, expr, p1a, p1b, p2a, p2b, td1in, td2in, err) {
		let td1 = tvClone(td1in), td2 = tvClone(td2in);
		let opReal = op, nextReal = next;
		if (op === '!' && next === '=') { opReal = '<'; nextReal = '>'; }
		if ((opReal === '<' || opReal === '>') && nextReal !== '>') {
			if (td1.cb_log) { tvIntersect(td1, VT_CARACTER_O_NUMERICA); aplicarTipo(inter, expr, p1a, p1b, VT_CARACTER_O_NUMERICA); }
			if (td2.cb_log) { tvIntersect(td2, VT_CARACTER_O_NUMERICA); aplicarTipo(inter, expr, p2a, p2b, VT_CARACTER_O_NUMERICA); }
			if (!tvIsOk(td1) || !tvIsOk(td2)) {
				err('No coinciden los tipos (<, >, <= o >=). Los operandos no deben ser lógicos.', 292);
				return DataValue.error();
			}
		}
		let t = tvClone(VT_DESCONOCIDO);
		if (!tvIsKnown(td1)) {
			if (tvIsKnown(td2)) { t = tvClone(td2); if (!aplicarTipo(inter, expr, p1a, p1b, td2)) return DataValue.error(); }
		} else {
			if (!tvIsKnown(td2)) { t = tvClone(td1); if (!aplicarTipo(inter, expr, p2a, p2b, td1)) return DataValue.error(); }
			else if (!tvEq(td1, td2)) {
				err('No coinciden los tipos (<, >, <=, >=, <> o =). No se puede comparar variables o expresiones de distinto tipo.', 207);
				return DataValue.error();
			}
		}
		const s1 = await evaluar(inter, expr, p1a, p1b, t);
		const s2 = await evaluar(inter, expr, p2a, p2b, t);
		if (!tvIsOk(s1.type) || !tvIsOk(s2.type)) return DataValue.error();
		tvIntersect(t, s1.type); tvIntersect(t, s2.type);
		if (t.cb_num) {
			if (opReal === '<') {
				if (nextReal === '>') { let diff = s1.asReal() - s2.asReal(); if (diff < 0) diff = -diff; return DataValue.logic(diff >= EPS); }
				else if (nextReal === '=') return DataValue.logic((s1.asReal() - EPS) <= s2.asReal());
				else return DataValue.logic((s1.asReal() + EPS) < s2.asReal());
			} else if (opReal === '>') {
				if (nextReal === '=') return DataValue.logic((s1.asReal() + EPS) >= s2.asReal());
				else return DataValue.logic((s1.asReal() - EPS) > s2.asReal());
			} else {
				let diff = s1.asReal() - s2.asReal(); if (diff < 0) diff = -diff;
				return DataValue.logic(diff < EPS);
			}
		} else if (tvEq(t, VT_LOGICA)) {
			if (opReal === '<' && nextReal === '>') return DataValue.logic(s1.asBool() !== s2.asBool());
			else if (opReal === '=') return DataValue.logic(s1.asBool() === s2.asBool());
			return DataValue.error();
		} else {
			const a = s1.asString(), b = s2.asString();
			if (opReal === '<') {
				if (nextReal === '>') return DataValue.logic(a !== b);
				else if (nextReal === '=') return DataValue.logic(a <= b);
				else return DataValue.logic(a < b);
			} else if (opReal === '>') {
				if (nextReal === '=') return DataValue.logic(a >= b);
				else return DataValue.logic(a > b);
			} else return DataValue.logic(a === b);
		}
	}

	/* Evaluar wrapper: expresión completa */
	async function evaluarExpr(inter, expr, forcedTipo) {
		const p1 = 0, p2 = expr.length - 1;
		return await evaluar(inter, expr, p1, p2, forcedTipo);
	}

	const API = { buscarOperador, determinarTipo, aplicarTipo, evaluar, evaluarExpr, evaluarFuncion, checkDims, sirveParaReferencia };
	if (typeof module !== 'undefined' && module.exports) module.exports = API;
	else window.PseudoEval = API;
})();
