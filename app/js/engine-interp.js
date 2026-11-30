/* ============================================================
 * PseudoLab - Ejecutor (Ejecutar.cpp del PSeInt original)
 * Intérprete paso a paso con soporte async para Leer/Esperar.
 * ============================================================ */
'use strict';

(function () {
	const E = (typeof module !== 'undefined' && module.exports) ? require('./engine-core.js') : window.PseudoCore;
	const P = (typeof module !== 'undefined' && module.exports) ? require('./engine-parser.js') : window.PseudoParser;
	const V = (typeof module !== 'undefined' && module.exports) ? require('./engine-eval.js') : window.PseudoEval;

	const { tvClone, VT_LOGICA, VT_NUMERICA, VT_CARACTER, VT_DESCONOCIDO, VT_NUMERICA_ENTERA,
		tvSet, tvIntersect, tvIsOk, tvEq, tvCanBe, DataValue, Memoria, makeBuiltins, guestTipo, palabraReservada,
		firstWord, leftCompare, rightCompare, buscarComa, pseudoFind, trimEsp, PSeIntError } = E;
	const { IT } = P;

	class Interpreter {
		constructor(io, lang) {
			this.io = io; // {output(text,cls), input(prompt)->Promise<string>, clear(), esperarTecla()->Promise, sleep(ms)->Promise}
			this.lang = Object.assign({
				forceDefineVars: false, forceInitVars: false, forceSemicolon: false,
				baseZeroArrays: false, allowConcatenation: true, allowDynamicDimensions: true,
				overloadEqual: false, coloquialConditions: true, lazySyntax: true,
				wordOperators: true, enableUserFunctions: true, enableStringFunctions: true,
				integerOnlySwitch: false, deduceNegativeStep: true, allowAccents: true,
				allowRepeatWhile: true, allowForEach: true, protectForCounter: false
			}, lang || {});
			E.setAllowAccents(this.lang.allowAccents);
			this.builtins = makeBuiltins(this);
			this.subprocesos = new Map();
			this.mainProcessName = null;
			this.globalMemoria = new Memoria(this, null);
			this.memoria = this.globalMemoria;
			this.running = false;
			this.programa = null;
			this.currentLine = 0;
			this.currentUserLine = 0;
			this.callStack = [];
			this.halted = false;
			this.onLine = null; // hook para resaltar la línea actual
		}

		esFuncion(nombre, includeMain) {
			if (!includeMain && nombre === this.mainProcessName) return null;
			const f = this.subprocesos.get(nombre);
			if (f) return f;
			return this.builtins[nombre] || null;
		}

		runtimeError(msg, code) {
			const err = new PSeIntError('ERROR: ' + msg, this.currentUserLine, false, code || 0);
			err.callStack = this.callStack.slice();
			throw err;
		}

		/* Evaluación estática durante el parseo (EvaluarSC del original):
		   infiere tipos sin ejecutar; los errores se reportan como sintaxis. */
		async evaluarEstatico(expr, forcedTipo, userLine) {
			try {
				const ret = await V.evaluarExpr(this, expr, forcedTipo);
				// si no hubo nada raro, aplica el tipo a las variables (como el original)
				if (forcedTipo && !E.tvEq(forcedTipo, E.VT_DESCONOCIDO) && ret.isOk()) {
					try { V.aplicarTipo(this, expr, 0, expr.length - 1, forcedTipo); } catch (_) { /* ignorar */ }
				}
				return ret;
			} catch (e) {
				if (e instanceof PSeIntError && !e.isSyntax) throw new PSeIntError(e.message.replace(/^ERROR: /, ''), userLine, true, e.code || 0);
				throw e;
			}
		}

		/* ---------- preparación ---------- */
		async load(source) {
			this.memoria = this.globalMemoria = new Memoria(this, null);
			this.subprocesos = new Map();
			this.mainProcessName = null;
			this.callStack = [];
			this.halted = false;
			this.parseErrors = [];
			this.programa = await P.parse(this, source);
			// limpiar el análisis estático antes de ejecutar (como el original)
			this.globalMemoria.reset();
			for (const [, f] of this.subprocesos) { if (f.memoria) f.memoria.reset(); }
			// localizar proceso principal
			for (let i = 0; i < this.programa.lines.length; i++) {
				if (this.programa.lines[i].type === IT.PROCESO) {
					const nombre = P.extraerNombreDeSubProceso(this.programa.lines[i].text.substring(8));
					this.mainFunc = this.subprocesos.get(nombre);
					if (this.mainFunc && this.mainFunc.id === this.mainProcessName) { this.mainFunc.line_start = i; break; }
				}
			}
			if (!this.mainFunc && !(this.parseErrors && this.parseErrors.length)) {
				throw new PSeIntError('No hay un proceso/algoritmo principal.', 1, true, 273);
			}
			// si hay errores de parseo (incluido el 273), no se ejecuta; mainFunc puede quedar nulo
		}

		/* ---------- ejecución completa ---------- */
		async run() {
			this.running = true;
			this.memoria = this.mainFunc.memoria; // reutiliza la memoria del parseo (tipos inferidos, como el original)
			try {
				await this.ejecutarRango(this.mainFunc.line_start + 1, this.mainFunc.line_end - 1);
			} finally {
				this.running = false;
			}
		}

		_mark(line) {
			this.currentLine = line;
			this.currentUserLine = this.programa.lines[line] ? this.programa.lines[line].userLine : 0;
			if (this.onLine) this.onLine(this.currentUserLine);
			if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
		}

		async ejecutarRango(from, to) {
			for (let line = from; line <= to; line++) {
				if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
				const node = this.programa.lines[line];
				if (!node) continue;
				this._mark(line);
				const t = node.type;
				if (t === IT.NULL || t === IT.ENTONCES || t === IT.SINO || t === IT.OPCION || t === IT.DEOTROMODO) continue;
				if (t === IT.ESCRIBIR || t === IT.ESCRIBIRNL) await this.execEscribir(node, t === IT.ESCRIBIR);
				else if (t === IT.LEER) await this.execLeer(node);
				else if (t === IT.ASIGNAR) await this.execAsignar(node);
				else if (t === IT.DIMENSION) await this.execDimension(node);
				else if (t === IT.DEFINIR) this.execDefinir(node);
				else if (t === IT.BORRARPANTALLA) { this.io.clear(); }
				else if (t === IT.ESPERARTECLA) { await this.io.esperarTecla(); }
				else if (t === IT.ESPERAR) await this.execEsperar(node);
				else if (t === IT.INVOCAR) await this.execInvocar(node);
				else if (t === IT.SI) { line = await this.execSi(line) - 1; continue; }
				else if (t === IT.MIENTRAS) { line = await this.execMientras(line) - 1; continue; }
				else if (t === IT.REPETIR) { line = await this.execRepetir(line) - 1; continue; }
				else if (t === IT.PARA) { line = await this.execPara(line) - 1; continue; }
				else if (t === IT.PARACADA) { line = await this.execParaCada(line) - 1; continue; }
				else if (t === IT.SEGUN) { line = await this.execSegun(line) - 1; continue; }
				else if (t === IT.FINSI || t === IT.FINMIENTRAS || t === IT.FINPARA || t === IT.FINSEGUN ||
					t === IT.HASTAQUE || t === IT.MIENTRASQUE || t === IT.FINPROCESO || t === IT.FINSUBPROCESO) {
					// manejados por la estructura padre; si aparecen aquí se ignoran
				}
			}
		}

		/* ---------- ESCRIBIR ---------- */
		async execEscribir(node, saltar) {
			let cadena = node.text.startsWith('ESCRIBIR_SIN_SALTAR ') ? node.text.substring(20) : node.text.substring(9); // quitar ESCRIBIR_
			cadena = cadena.substring(0, cadena.length - 1); // quitar ;
			// separar parámetros por comas al nivel 0
			let i = 0;
			while (i < cadena.length) {
				let parLevel = 0;
				let start = i;
				while (i < cadena.length) {
					const c = cadena[i];
					if (c === "'") { i++; while (i < cadena.length && cadena[i] !== "'") i++; i++; continue; }
					if (c === '(') parLevel++;
					else if (c === ')') parLevel--;
					else if (parLevel === 0 && c === ',') break;
					i++;
				}
				const expr = cadena.substring(start, i);
				i++; // saltar coma
				if (expr.trim() === '') break;
				const res = await V.evaluarExpr(this, expr);
				if (res.isOk()) this.io.output(res.forUser(), 'output');
			}
			if (saltar) this.io.output('\n', 'output');
		}

		/* ---------- LEER ---------- */
		async execLeer(node) {
			let cadena = node.text.substring(5);
			cadena = cadena.substring(0, cadena.length - 1); // quitar ;
			let i = 0;
			while (i < cadena.length) {
				let parLevel = 0, start = i;
				while (i < cadena.length) {
					const c = cadena[i];
					if (c === "'") { i++; while (i < cadena.length && cadena[i] !== "'") i++; i++; continue; }
					if (c === '(') parLevel++;
					else if (c === ')') parLevel--;
					else if (parLevel === 0 && c === ',') break;
					i++;
				}
				let aux2 = cadena.substring(start, i);
				i++;
				if (aux2.trim() === '') break;
				if (this.lang.forceDefineVars && !this.memoria.estaDefinida(aux2))
					this.runtimeError('Variable no definida (' + aux2 + ').', 208);
				let tipo = this.memoria.leerTipo(aux2);
				const dims = this.memoria.leerDims(aux2);
				const pp = aux2.indexOf('(');
				if (dims && pp === -1) this.runtimeError('Faltan subíndices para el arreglo (' + aux2 + ').', 200);
				else if (!dims && pp !== -1) this.runtimeError('La variable (' + aux2.substring(0, pp) + ') no es un arreglo.', 201);
				if (dims) {
					const canon = await V.checkDims(this, aux2);
					if (canon === false) return;
					aux2 = canon;
				}
				if (tipo.readOnly) this.runtimeError('No se puede modificar la variable ' + aux2, 322);
				this.io.output('> ', 'input-prompt');
				let aux1 = await this.io.input();
				aux1 = String(aux1).replace(/[\r\n]+$/, '');
				const auxUp = aux1.toUpperCase();
				if (auxUp === 'VERDADERO' || auxUp === 'FALSO') aux1 = auxUp;
				if (tvEq(tipo, VT_LOGICA) && aux1.length === 1 && (aux1[0].toUpperCase() === 'F' || aux1[0] === '0')) aux1 = 'FALSO';
				if (tvEq(tipo, VT_LOGICA) && aux1.length === 1 && (aux1[0].toUpperCase() === 'V' || aux1[0] === '1')) aux1 = 'VERDADERO';
				const tipo2 = guestTipo(aux1);
				if (!tvIntersect(tipo, tipo2)) this.runtimeError('No coinciden los tipos (' + aux2 + ').', 120);
				else if (tvEq(tipo, VT_NUMERICA_ENTERA) && tipo.rounded && aux1.indexOf('.') !== -1)
					this.runtimeError('No coinciden los tipos (' + aux2 + '), el valor ingresado debe ser un entero.', 313);
				this.memoria.definirTipo(aux2, tipo);
				// convertir al tipo
				let val;
				if (tipo.cb_num && !tipo.cb_car && !tipo.cb_log) val = DataValue.real(parseFloat(aux1) || 0);
				else if (tipo.cb_log && !tipo.cb_num && !tipo.cb_car) val = DataValue.logic(aux1 === 'VERDADERO');
				else if (tipo.cb_car && !tipo.cb_num && !tipo.cb_log) val = DataValue.str(aux1);
				else if (aux1 === 'VERDADERO' || aux1 === 'FALSO') val = new DataValue(tvClone({ cb_log: true, cb_num: false, cb_car: true }), aux1 === 'VERDADERO', 'bool');
				else if (guestTipo(aux1).cb_num && !guestTipo(aux1).cb_car) val = new DataValue(tvClone({ cb_log: false, cb_num: true, cb_car: true }), parseFloat(aux1), 'real');
				else val = new DataValue(tvClone({ cb_log: false, cb_num: false, cb_car: true }), aux1, 'string');
				this.memoria.escribirValor(aux2, val);
			}
		}

		/* ---------- ASIGNAR ---------- */
		async execAsignar(node) {
			const cadena = node.text.substring(8); // quitar "ASIGNAR "
			const tmp1 = cadena.indexOf('<-');
			let aux1 = cadena.substring(0, tmp1);
			// aux2: quitar flecha, ; y paréntesis extras
			let aux2 = cadena.substring(tmp1 + 3); // quita "<-(" inicial
			// quitar el paréntesis final añadido por el parser y el ;
			let depth = 1, end = 0;
			for (end = 0; end < aux2.length; end++) {
				const c = aux2[end];
				if (c === "'") { end++; while (end < aux2.length && aux2[end] !== "'") end++; continue; }
				if (c === '(') depth++;
				else if (c === ')') { depth--; if (depth === 0) break; }
			}
			aux2 = aux2.substring(0, end);
			// quitar un ; residual al final (proviene del cierre de instrucción)
			if (aux2.endsWith(';')) aux2 = aux2.substring(0, aux2.length - 1);
			if (this.lang.forceDefineVars && !this.memoria.estaDefinida(aux1))
				this.runtimeError('La variable (' + aux1 + ') no está definida.', 211);
			if (this.memoria.leerDims(aux1)) {
				if (aux1.indexOf('(') === -1) this.runtimeError('Faltan subíndices para el arreglo (' + aux1 + ').', 200);
				const canon = await V.checkDims(this, aux1);
				if (canon === false) return;
				aux1 = canon;
			} else if (aux1.indexOf('(') !== -1) {
				this.runtimeError('La variable (' + aux1.substring(0, aux1.indexOf('(')) + ') no es un arreglo.', 201);
			}
			const result = await V.evaluarExpr(this, aux2);
			if (!result.isOk()) return;
			const tipoAux1 = this.memoria.leerTipo(aux1);
			if (!tvCanBe(tipoAux1, result.type)) this.runtimeError('No coinciden los tipos.', 125);
			if (tipoAux1.readOnly) this.runtimeError('No se puede modificar la variable ' + aux1, 322);
			if (tvEq(tipoAux1, VT_NUMERICA_ENTERA) && tipoAux1.rounded && result.asInt() !== result.asReal())
				this.runtimeError('No coinciden los tipos, el valor a asignar debe ser un entero.', 314);
			result.type.rounded = false;
			this.memoria.definirTipo(aux1, result.type);
			this.memoria.escribirValor(aux1, result);
		}

		/* ---------- DIMENSION ---------- */
		async execDimension(node) {
			let cadena = node.text;
			do {
				let otro = '';
				cadena = cadena.substring(10); // quitar "DIMENSION "
				const posPar = cadena.indexOf('(');
				const name = cadena.substring(0, posPar);
				let aux2 = cadena.substring(name.length + 1); // "3);"
				aux2 = aux2.substring(0, aux2.length - 2); // quita ");" final -> "3"
				// separar este arreglo del siguiente (buscar ")" de nivel 0)
				let anidParent = 0, cantDims = 0;
				for (let i = 0; i < aux2.length; i++) {
					while (i < aux2.length && !(anidParent === 0 && (aux2[i] === ',' || aux2[i] === ')'))) {
						if (aux2[i] === '(') anidParent++;
						else if (aux2[i] === ')') anidParent--;
						i++;
					}
					if (aux2[i] === ')') {
						otro = aux2.substring(i + 2);
						otro = 'DIMENSION ' + otro + ');';
						aux2 = aux2.substring(0, i) + ',';
						cantDims++;
						break;
					}
					cantDims++;
				}
				const dim = new Array(cantDims + 1); dim[0] = cantDims;
				let last = 0, numIdx = 0; anidParent = 0;
				for (let i = 0; i <= aux2.length; i++) {
					if (i === aux2.length || (anidParent === 0 && aux2[i] === ',')) {
						const exprIdx = aux2.substring(last, i);
						const index = await V.evaluarExpr(this, exprIdx);
						if (!index.canBeReal()) this.runtimeError('No coinciden los tipos.', 122);
						dim[++numIdx] = index.asInt();
						if (dim[numIdx] <= 0) this.runtimeError('Las dimensiones deben ser mayores a 0.', 274);
						last = i + 1;
						if (numIdx >= cantDims) break;
					} else {
						if (aux2[i] === '(') anidParent++;
						else if (aux2[i] === ')') anidParent--;
					}
				}
				if (this.memoria.haSidoUsada(name) || this.memoria.leerDims(name)) this.runtimeError('Identificador en uso.', 123);
				this.memoria.agregarArreglo(name, dim);
				cadena = otro;
			} while (cadena.length);
		}

		/* ---------- DEFINIR ---------- */
		execDefinir(node) {
			let cadena = node.text.substring(8); // quitar "DEFINIR "
			let tipo = VT_DESCONOCIDO, rounded = false;
			if (rightCompare(cadena, ' COMO LOGICO;')) { tipo = VT_LOGICA; cadena = cadena.substring(0, cadena.length - 13); }
			else if (rightCompare(cadena, ' COMO REAL;')) { tipo = VT_NUMERICA; cadena = cadena.substring(0, cadena.length - 11); }
			else if (rightCompare(cadena, ' COMO ENTERO;')) { tipo = VT_NUMERICA_ENTERA; rounded = true; cadena = cadena.substring(0, cadena.length - 13); }
			else if (rightCompare(cadena, ' COMO CARACTER;')) { tipo = VT_CARACTER; cadena = cadena.substring(0, cadena.length - 15); }
			// separar nombres por coma
			let tmp1 = 0, tmp2 = 0;
			while (tmp2 < cadena.length) {
				while (tmp2 < cadena.length && !(tmp1 === 0 && cadena[tmp2] === ',')) {
					tmp2++;
					if (cadena[tmp2] === '(') tmp1++;
					if (cadena[tmp2] === ')') tmp1--;
				}
				const aux2 = cadena.substring(0, tmp2);
				cadena = cadena.substring(tmp2 + 1);
				tmp2 = 0; tmp1 = 0;
				if (this.memoria.estaDefinida(aux2) || this.memoria.estaInicializada(aux2))
					this.runtimeError('La variable (' + aux2 + ') ya estaba definida.', 124);
				this.memoria.definirTipo(aux2, tipo, rounded);
			}
		}

		/* ---------- ESPERAR ---------- */
		async execEsperar(node) {
			let aux2 = node.text.substring(8); // quitar "ESPERAR "
			let factor = 1;
			if (rightCompare(aux2, ' SEGUNDO;')) { factor = 1000; aux2 = aux2.substring(0, aux2.length - 9); }
			else if (rightCompare(aux2, ' SEGUNDOS;')) { factor = 1000; aux2 = aux2.substring(0, aux2.length - 10); }
			else if (rightCompare(aux2, ' MILISEGUNDO;')) { factor = 1; aux2 = aux2.substring(0, aux2.length - 13); }
			else if (rightCompare(aux2, ' MILISEGUNDOS;')) { factor = 1; aux2 = aux2.substring(0, aux2.length - 14); }
			const time = await V.evaluarExpr(this, aux2);
			if (!time.canBeReal()) this.runtimeError('La longitud del intervalo debe ser numérica.', 219);
			await this.io.sleep(time.asInt() * factor);
		}

		/* ---------- INVOCAR ---------- */
		async execInvocar(node) {
			let llamada = node.text.substring(8); // quitar "INVOCAR "
			llamada = llamada.substring(0, llamada.length - 1); // quitar ;
			const p = llamada.indexOf('(');
			if (p === -1) await V.evaluarFuncion(this, this.esFuncion(llamada), '()', null, false);
			else await V.evaluarFuncion(this, this.esFuncion(llamada.substring(0, p)), llamada.substring(p), null, false);
		}

		/* ---------- búsqueda de límites de estructuras ---------- */
		findMatching(line, openTypes, closeType, midTypes) {
			let anid = 0, mid = -1;
			let l = line + 1;
			while (l < this.programa.lines.length) {
				const t = this.programa.lines[l].type;
				if (anid === 0 && t === closeType) return { end: l, mid };
				if (anid === 0 && midTypes && midTypes.indexOf(t) !== -1 && mid === -1) mid = l;
				if (openTypes.indexOf(t) !== -1) anid++;
				else if (t === closeType) anid--;
				l++;
			}
			return { end: this.programa.lines.length - 1, mid };
		}

		/* ---------- SI ---------- */
		async execSi(line) {
			const cadena = this.programa.lines[line].text.substring(3);
			const condition = (await V.evaluarExpr(this, cadena, VT_LOGICA)).asBool();
			const { end: lineFinsi, mid: lineSino } = this.findMatching(line, [IT.SI], IT.FINSI, [IT.SINO]);
			if (condition) {
				const limite = (lineSino === -1) ? lineFinsi : lineSino;
				await this.ejecutarRango(line + 2, limite - 1); // saltar ENTONCES
			} else if (lineSino !== -1) {
				await this.ejecutarRango(lineSino + 1, lineFinsi - 1);
			}
			return lineFinsi + 1;
		}

		/* ---------- MIENTRAS ---------- */
		async execMientras(line) {
			let cadena = this.programa.lines[line].text.substring(9);
			cadena = cadena.substring(0, cadena.length - 6); // quitar _HACER
			const { end: lineFin } = this.findMatching(line, [IT.MIENTRAS], IT.FINMIENTRAS);
			let condition = (await V.evaluarExpr(this, cadena, VT_LOGICA)).asBool();
			while (condition) {
				if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
				await this.ejecutarRango(line + 1, lineFin - 1);
				this._mark(line);
				condition = (await V.evaluarExpr(this, cadena, VT_LOGICA)).asBool();
			}
			return lineFin + 1;
		}

		/* ---------- REPETIR ... HASTA QUE / MIENTRAS QUE ---------- */
		async execRepetir(line) {
			let lineHasta = line + 1, anid = 0;
			while (lineHasta < this.programa.lines.length) {
				const t = this.programa.lines[lineHasta].type;
				if (anid === 0 && (t === IT.HASTAQUE || t === IT.MIENTRASQUE)) break;
				if (t === IT.REPETIR) anid++;
				else if (t === IT.HASTAQUE || t === IT.MIENTRASQUE) anid--;
				lineHasta++;
			}
			const hastaNode = this.programa.lines[lineHasta];
			let cadena, valorVerdad;
			if (hastaNode.type === IT.HASTAQUE) { cadena = hastaNode.text.substring(10); valorVerdad = false; }
			else { cadena = hastaNode.text.substring(13); valorVerdad = true; }
			let continuar = true;
			while (continuar) {
				if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
				await this.ejecutarRango(line + 1, lineHasta - 1);
				this._mark(lineHasta);
				continuar = (await V.evaluarExpr(this, cadena, VT_LOGICA)).asBool() === valorVerdad;
			}
			return lineHasta + 1;
		}

		/* ---------- PARA ---------- */
		async execPara(line) {
			let cadena = this.programa.lines[line].text.substring(5);
			cadena = cadena.substring(0, cadena.length - 6); // quitar _HACER
			const tmp1 = cadena.indexOf(' HASTA ');
			const aux1 = cadena.substring(0, tmp1);
			let resto = cadena.substring(tmp1 + 7);
			const posFlecha = aux1.indexOf('<-');
			const contador = aux1.substring(0, posFlecha);
			let exprIni = aux1.substring(posFlecha + 2);
			// quitar paréntesis añadidos por el parser
			if (exprIni.startsWith('(') && exprIni.endsWith(')')) exprIni = exprIni.substring(1, exprIni.length - 1);
			this.memoria.definirTipo(contador, VT_NUMERICA);
			if (this.lang.protectForCounter) this.memoria.setReadOnly(contador, true);
			const resIni = await V.evaluarExpr(this, exprIni, VT_NUMERICA);
			if (!resIni.canBeReal()) this.runtimeError('No coinciden los tipos.', 126);
			let resPaso, positivo, resFin;
			const posPaso = resto.indexOf(' CON PASO ');
			if (posPaso !== -1) {
				let exprFin = resto.substring(0, posPaso);
				if (rightCompare(exprFin, ' HACER')) exprFin = exprFin.substring(0, exprFin.length - 6);
				resFin = await V.evaluarExpr(this, exprFin, VT_NUMERICA);
				const exprPaso = resto.substring(posPaso + 10);
				resPaso = await V.evaluarExpr(this, exprPaso, VT_NUMERICA);
				positivo = resPaso.asReal() >= 0;
			} else {
				resFin = await V.evaluarExpr(this, resto, VT_NUMERICA);
				if (this.lang.deduceNegativeStep && resIni.asReal() > resFin.asReal()) { positivo = false; resPaso = DataValue.intV(-1); }
				else { positivo = true; resPaso = DataValue.intV(1); }
			}
			const { end: lineFin } = this.findMatching(line, [IT.PARA, IT.PARACADA], IT.FINPARA);
			this.memoria.escribirValor(contador, resIni);
			do {
				const resCont = await V.evaluarExpr(this, contador, VT_NUMERICA);
				if (positivo ? (resCont.asReal() > resFin.asReal()) : (resCont.asReal() < resFin.asReal())) break;
				if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
				await this.ejecutarRango(line + 1, lineFin - 1);
				this._mark(line);
				const resCont2 = await V.evaluarExpr(this, contador, VT_NUMERICA);
				this.memoria.escribirValor(contador, DataValue.real(resCont2.asReal() + resPaso.asReal()));
			} while (true);
			if (this.lang.protectForCounter) {
				this.memoria.setReadOnly(contador, false);
				this.memoria.desinicializar(contador);
			}
			return lineFin + 1;
		}

		/* ---------- PARA CADA ---------- */
		async execParaCada(line) {
			let cadena = this.programa.lines[line].text.substring(9);
			cadena = cadena.substring(0, cadena.length - 6); // _HACER
			const tmp1 = cadena.indexOf(' ');
			const tmp2 = cadena.indexOf(' ', tmp1 + 4);
			const aux1 = cadena.substring(0, tmp1); // elemento
			const aux2 = cadena.substring(tmp1 + 4, tmp2 === -1 ? cadena.length : tmp2); // arreglo
			const { end: lineFin } = this.findMatching(line, [IT.PARA, IT.PARACADA], IT.FINPARA);
			const dims = this.memoria.leerDims(aux2);
			if (!dims) this.runtimeError('La variable (' + aux2 + ') no es un arreglo.', 276);
			let nelems = 1;
			for (let i = 1; i <= dims[0]; i++) nelems *= dims[i];
			const base = this.lang.baseZeroArrays ? 0 : 1;
			for (let i = 0; i < nelems; i++) {
				if (this.halted) throw new PSeIntError('Ejecución interrumpida por el usuario.', this.currentUserLine, false);
				let elemento = ')';
				let naux = 1;
				for (let j = dims[0]; j > 0; j--) {
					elemento = ',' + (base + (Math.floor(i / naux) % dims[j])) + elemento;
					naux *= dims[j];
				}
				elemento = aux2 + '(' + elemento.substring(1);
				if (!this.memoria.definirTipo(aux1, this.memoria.leerTipo(elemento)))
					this.runtimeError('No coinciden los tipos.', 277);
				this.memoria.escribirValor(aux1, this.memoria.leerValor(elemento));
				await this.ejecutarRango(line + 1, lineFin - 1);
				this.memoria.definirTipo(elemento, this.memoria.leerTipo(aux1));
				this.memoria.escribirValor(elemento, this.memoria.leerValor(aux1));
			}
			this.memoria.desinicializar(aux1);
			return lineFin + 1;
		}

		/* ---------- SEGUN ---------- */
		async execSegun(line) {
			const texto = this.programa.lines[line].text;
			const exprControl = texto.substring(6, texto.length - 6); // sacar SEGUN y _HACER
			const valControl = await V.evaluarExpr(this, exprControl, { cb_log: false, cb_num: true, cb_car: true, rounded: false });
			if (!valControl.canBeReal() && !valControl.canBeString())
				this.runtimeError('La expresión del SEGUN debe ser de tipo numérica o caracter.', 205);
			const { end: lineFin } = this.findMatching(line, [IT.SEGUN], IT.FINSEGUN);
			let lineOpcion = line, encontrado = false, anid = 0;
			while (!encontrado && ++lineOpcion < lineFin) {
				const t = this.programa.lines[lineOpcion].type;
				if (t === IT.SEGUN) anid++;
				else if (t === IT.FINSEGUN) anid--;
				else if ((t === IT.OPCION || t === IT.DEOTROMODO) && anid === 0) {
					if (t === IT.DEOTROMODO) { encontrado = true; break; }
					let posiblesValores = this.programa.lines[lineOpcion].text.substring(7); // quitar OPCION_
					posiblesValores = posiblesValores.substring(0, posiblesValores.length - 1) + ','; // ':' -> ','
					let posFin = posiblesValores.indexOf(',');
					while (posFin !== -1) {
						const exprOpcion = posiblesValores.substring(0, posFin);
						posiblesValores = posiblesValores.substring(posFin + 1);
						this._mark(lineOpcion); // el original posiciona el error en la opción
						// verificación de tipo previa (como el original): la opción debe ser numérica o cadena
						const valOpcion = await V.evaluarExpr(this, exprOpcion, { cb_log: false, cb_num: true, cb_car: true, rounded: false });
						if (!valOpcion.canBeReal() && (this.lang.integerOnlySwitch || !valOpcion.canBeString()))
							this.runtimeError('No coinciden los tipos.', 127);
						const cmp = await V.evaluarExpr(this, '(' + exprControl + ')=(' + exprOpcion + ')');
						if (cmp.asBool()) { encontrado = true; break; }
						posFin = posiblesValores.indexOf(',');
					}
				}
			}
			if (encontrado) {
				let lineFinOpcion = lineOpcion + 1; anid = 0;
				while (lineFinOpcion < this.programa.lines.length) {
					const t = this.programa.lines[lineFinOpcion].type;
					if (anid === 0 && (t === IT.FINSEGUN || t === IT.OPCION || t === IT.DEOTROMODO)) break;
					if (t === IT.SEGUN) anid++;
					else if (t === IT.FINSEGUN) anid--;
					lineFinOpcion++;
				}
				await this.ejecutarRango(lineOpcion + 1, lineFinOpcion - 1);
			}
			return lineFin + 1;
		}
	}

	const API = { Interpreter };
	if (typeof module !== 'undefined' && module.exports) module.exports = API;
	else window.PseudoInterpreter = API;
})();
