/* ============================================================
 * PseudoLab - Núcleo del intérprete PSeInt (parte 1)
 * Valores, memoria, utilidades léxicas y funciones predefinidas.
 * Semántica derivada del código fuente original de PSeInt
 * (pseint/SynCheck.cpp, new_evaluar.cpp, Ejecutar.cpp, DataValue.h)
 * ============================================================ */
'use strict';

const EPS = 1e-11; // _epsilon del evaluador original

/* ---------------- tipos (tipo_var del original) ---------------- */
function tv(log, num, car, rounded = false) {
	return { cb_log: !!log, cb_num: !!num, cb_car: !!car, rounded: !!rounded };
}
const VT_ERROR = { cb_log: false, cb_num: false, cb_car: false, rounded: false };
const VT_DESCONOCIDO = tv(true, true, true);
const VT_LOGICA = tv(true, false, false);
const VT_NUMERICA = tv(false, true, false);
const VT_NUMERICA_ENTERA = tv(false, true, false, true);
const VT_CARACTER = tv(false, false, true);
const VT_CARACTER_O_NUMERICA = tv(false, true, true);

function tvIntersect(a, b) { // set de 1 arg: muta siempre, devuelve si queda no-vacío
	a.cb_log = a.cb_log && b.cb_log;
	a.cb_num = a.cb_num && b.cb_num;
	a.cb_car = a.cb_car && b.cb_car;
	return (a.cb_log ? 1 : 0) + (a.cb_num ? 1 : 0) + (a.cb_car ? 1 : 0) !== 0;
}
function tvSet(a, b) { // set de 2 args (DefinirTipo implícito): solo muta si no se vacía
	const nl = a.cb_log && b.cb_log, nn = a.cb_num && b.cb_num, nc = a.cb_car && b.cb_car;
	if ((nl ? 1 : 0) + (nn ? 1 : 0) + (nc ? 1 : 0) === 0) return false;
	a.cb_log = nl; a.cb_num = nn; a.cb_car = nc;
	return true;
}
function tvIsOk(t) { return (t.cb_log ? 1 : 0) + (t.cb_num ? 1 : 0) + (t.cb_car ? 1 : 0) !== 0; }
function tvIsKnown(t) { return (t.cb_log ? 1 : 0) + (t.cb_num ? 1 : 0) + (t.cb_car ? 1 : 0) === 1; }
function tvEq(a, b) { return a.cb_log === b.cb_log && a.cb_num === b.cb_num && a.cb_car === b.cb_car; }
function tvCanBe(a, b) { return (a.cb_log && b.cb_log) || (a.cb_num && b.cb_num) || (a.cb_car && b.cb_car); }
function tvClone(t) { return { cb_log: t.cb_log, cb_num: t.cb_num, cb_car: t.cb_car, rounded: t.rounded }; }

/* ---------------- DataValue ---------------- */
class DataValue {
	constructor(type, value, kind) { // kind: 'none'|'real'|'int'|'string'|'bool'
		this.type = type || VT_DESCONOCIDO;
		this.kind = kind || 'none';
		this.value = value;
	}
	static empty(t) { return new DataValue(t, undefined, 'none'); }
	static real(d) { return new DataValue(tvClone(VT_NUMERICA), d, 'real'); }
	static intV(i) { return new DataValue(tvClone(VT_NUMERICA_ENTERA), i | 0, 'int'); }
	static logic(b) { return new DataValue(tvClone(VT_LOGICA), !!b, 'bool'); }
	static str(s) { return new DataValue(tvClone(VT_CARACTER), String(s), 'string'); }
	static error() { return new DataValue(tvClone(VT_ERROR), undefined, 'none'); }

	isOk() { return !(this.type.cb_log === false && this.type.cb_num === false && this.type.cb_car === false); }
	isEmpty() { return this.kind === 'none'; }
	canBeReal() { return this.type.cb_num; }
	canBeLogic() { return this.type.cb_log; }
	canBeString() { return this.type.cb_car; }

	asBool() {
		if (this.kind === 'bool') return this.value;
		if (this.kind === 'string') { const s = this.value; return s.length > 0 && (s[0] === '1' || s[0].toUpperCase() === 'V'); }
		if (this.kind === 'real') return this.value === 1;
		if (this.kind === 'int') return this.value === 1;
		return false;
	}
	asReal() {
		if (this.kind === 'real') return this.value;
		if (this.kind === 'int') return this.value;
		if (this.kind === 'string') { const v = parseFloat(this.value); return isNaN(v) ? 0 : v; }
		return 0;
	}
	asInt() {
		if (this.kind === 'real') return Math.trunc(this.value);
		if (this.kind === 'int') return this.value;
		if (this.kind === 'string') { const v = parseInt(this.value, 10); return isNaN(v) ? 0 : v; }
		return 0;
	}
	asString() { return this.kind === 'string' ? this.value : ''; }
	forUser() { // DblToStr(d,true) + BoolToStr del original
		if (this.kind === 'none') { // variable sin valor: como el original (vacío salvo tipos conocidos)
			if (tvEq(this.type, VT_NUMERICA)) return '0';
			if (tvEq(this.type, VT_LOGICA)) return 'FALSO';
			return '';
		}
		if (tvEq(this.type, VT_NUMERICA) || tvEq(this.type, VT_NUMERICA_ENTERA)) return numToStr(this.asReal());
		if (tvEq(this.type, VT_LOGICA)) return this.asBool() ? 'VERDADERO' : 'FALSO';
		return this.asString();
	}
}

/* DblToStr(d, low=true): "%.10f" recortando ceros (salida al usuario) */
function numToStr(d) {
	if (!isFinite(d)) return d > 0 ? 'INF' : (d < 0 ? '-INF' : 'NAN');
	if (d === 0) return '0';
	let buf = d.toFixed(10); // igual que sprintf("%.10f")
	let i = buf.length;
	while (buf[i - 1] === '0') i--;
	if (buf[i - 1] === '.') i--;
	buf = buf.substring(0, i);
	if (buf === '-0') buf = '0';
	return buf;
}

/* ---------------- utilidades léxicas ---------------- */
let _allowAccents = true;
function setAllowAccents(v) { _allowAccents = !!v; }
function esLetra(c, incluirNumeros = false) {
	if (!c) return false;
	if (c >= 'A' && c <= 'Z') return true;
	if (c === '_') return true;
	if (incluirNumeros && c >= '0' && c <= '9') return true;
	// allow_accents: letras con acento, diéresis, Ñ
	if (_allowAccents && c.length === 1 && c.codePointAt(0) > 127 && /\p{L}/u.test(c) && c === c.toUpperCase()) return true;
	return false;
}
function toUpperEsp(s) { // toupper del original extendido a acentos/ñ
	return s.toUpperCase();
}
function parteDePalabra(c) { return esLetra(c) || c === '_' || (c >= '0' && c <= '9'); }
function firstWord(s) {
	let i = 0;
	while (i < s.length && esLetra(s[i], i !== 0)) i++;
	return s.substring(0, i);
}
function leftCompare(a, b) { return a.length >= b.length && a.substring(0, b.length) === b; }
function rightCompare(a, b) { return a.length >= b.length && a.substring(a.length - b.length) === b; }
function rightCompareFix(s, e) { // del SynCheck original
	let fix = e[0] === ' ';
	if (fix) e = e.substring(1);
	const le = e.length, ls = s.length;
	if (ls < le) return false;
	if (le === ls) { if (s === e) { if (fix) s.v = ' ' + s.v; return true; } return false; }
	if (s.substring(ls - le) !== e) return false;
	if (s[ls - le - 1] === ')') { s.insertAt(ls - le, ' '); }
	return s[ls - le - 1] === ' ' || s[ls - le - 1] === ')';
}
function fixAcentos(s) {
	return s.replace(/Ñ/g, 'N').replace(/Á/g, 'A').replace(/É/g, 'E')
		.replace(/Í/g, 'I').replace(/Ó/g, 'O').replace(/Ú/g, 'U').replace(/Ü/g, 'U');
}
/* trim de espacios (el original solo quita ' ') */
function trimEsp(str) {
	let ini = 0, last = str.length;
	while (ini < str.length && str[ini] === ' ') ini++;
	while (last > 0 && str[last - 1] === ' ') last--;
	return str.substring(ini, last);
}
/* BuscarComa del original: coma (o carácter) fuera de paréntesis y comillas */
function buscarComa(expr, p1, p2, coma) {
	let parentesis = 0;
	while (p1 <= p2) {
		const c = expr[p1];
		if (c === "'" || c === '"') {
			do { p1++; } while (p1 < p2 && expr[p1] !== "'" && expr[p1] !== '"');
		} else {
			if (c === '(' || c === '[') parentesis++;
			else if (parentesis && (c === ')' || c === ']')) parentesis--;
			else if (parentesis === 0 && c === coma) return p1;
		}
		p1++;
	}
	return -1;
}
/* PSeudoFind del original */
function pseudoFind(s, x, from = 0, to = -1) {
	if (to === -1) to = s.length;
	if (x === '"') x = "'"; else if (x === '[') x = '('; else if (x === ']') x = ')';
	let par = 0, com = false;
	for (let i = from; i < to; i++) {
		const c = s[i];
		if (c === "'" || c === '"') {
			if (x === "'") return i;
			com = !com;
		} else if (!com) {
			if (c === '(' || c === '[') { if (par === 0 && x === '(') return i; par++; }
			else if (c === ')' || c === ']') { if (par === 0 && x === ')') return i; par--; }
			else if (par === 0 && c === x) return i;
		}
	}
	return -1;
}

/* ---------------- funciones predefinidas ---------------- */
class Funcion {
	constructor(tipoRetorno, impl, ...tiposArg) {
		this.tipos = [tipoRetorno, ...tiposArg];
		this.cant_arg = tiposArg.length;
		this.func = impl;      // null => subproceso del usuario
		this.pasajes = new Array(this.cant_arg + 1).fill('desconocido');
		this.nombres = [''].concat(tiposArg.map(() => ''));
		this.line_start = -1; this.line_end = -1;
		this.id = '';
	}
	getTipo(i) { return this.tipos[i] || VT_ERROR; }
}

class PSeIntError extends Error {
	constructor(msg, linea, isSyntax = false, code = 0) { super(msg); this.linea = linea; this.isSyntax = isSyntax; this.code = code || 0; }
}

function makeBuiltins(inter) {
	const F = {};
	const err = (m, code) => inter.runtimeError(m, code);
	F['PI'] = new Funcion(VT_NUMERICA, () => DataValue.real(Math.PI));
	F['EULER'] = new Funcion(VT_NUMERICA, () => DataValue.real(2.7182818284590452353602874713527));
	F['RC'] = F['RAIZ'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asReal();
		if (x < 0) { if (inter.running) err('Raiz cuadrada de número negativo.', 147); return DataValue.empty(VT_NUMERICA); }
		return DataValue.real(Math.sqrt(x));
	}, VT_NUMERICA);
	F['ABS'] = new Funcion(VT_NUMERICA, (a) => { const d = a[0].asReal(); return DataValue.real(d < 0 ? -d : d); }, VT_NUMERICA);
	F['LN'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asReal();
		if (x <= 0) { if (inter.running) err('Logaritmo de 0 o negativo.', 148); return DataValue.empty(VT_NUMERICA); }
		return DataValue.real(Math.log(x));
	}, VT_NUMERICA);
	F['EXP'] = new Funcion(VT_NUMERICA, (a) => DataValue.real(Math.exp(a[0].asReal())), VT_NUMERICA);
	F['SEN'] = new Funcion(VT_NUMERICA, (a) => DataValue.real(Math.sin(a[0].asReal())), VT_NUMERICA);
	F['ASEN'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asReal();
		if (x < -1 || x > 1) { if (inter.running) err('Argumento inválido para la función ASEN (debe estar en [-1;+1]).', 312); return DataValue.empty(VT_NUMERICA); }
		return DataValue.real(Math.asin(x));
	}, VT_NUMERICA);
	F['ACOS'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asReal();
		if (x < -1 || x > 1) { if (inter.running) err('Argumento inválido para la función ACOS (debe estar en [-1;+1]).', 312); return DataValue.empty(VT_NUMERICA); }
		return DataValue.real(Math.acos(x));
	}, VT_NUMERICA);
	F['COS'] = new Funcion(VT_NUMERICA, (a) => DataValue.real(Math.cos(a[0].asReal())), VT_NUMERICA);
	F['TAN'] = new Funcion(VT_NUMERICA, (a) => DataValue.real(Math.tan(a[0].asReal())), VT_NUMERICA);
	F['ATAN'] = new Funcion(VT_NUMERICA, (a) => DataValue.real(Math.atan(a[0].asReal())), VT_NUMERICA);
	F['AZAR'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asInt();
		if (x <= 0) { if (inter.running) err('Azar de 0 o negativo.', 306); return DataValue.empty(VT_NUMERICA_ENTERA); }
		return DataValue.intV(Math.floor(Math.random() * x));
	}, VT_NUMERICA_ENTERA);
	F['ALEATORIO'] = new Funcion(VT_NUMERICA, (a) => {
		let x = a[0].asInt(), y = a[1].asInt();
		if (y < x) { const t = x; x = y; y = t; }
		return DataValue.intV(x + Math.floor(Math.random() * (y - x + 1)));
	}, VT_NUMERICA_ENTERA, VT_NUMERICA_ENTERA);
	F['TRUNC'] = new Funcion(VT_NUMERICA, (a) => {
		const dbl = a[0].asReal(); let i = Math.trunc(dbl);
		if ((i + 1) - dbl < 1e-11) i++; else if ((i - 1) - dbl > -1e-11) i--;
		return DataValue.intV(i);
	}, VT_NUMERICA);
	F['REDON'] = new Funcion(VT_NUMERICA, (a) => {
		const x = a[0].asReal(); return DataValue.intV(Math.trunc(x + (x < 0 ? -0.5 : 0.5)));
	}, VT_NUMERICA);
	F['LONGITUD'] = new Funcion(VT_NUMERICA, (a) => DataValue.intV(a[0].asString().length), VT_CARACTER);
	F['MAYUSCULAS'] = F['MAYÚSCULAS'] = new Funcion(VT_CARACTER, (a) => DataValue.str(a[0].asString().toUpperCase()), VT_CARACTER);
	F['MINUSCULAS'] = F['MINÚSCULAS'] = new Funcion(VT_CARACTER, (a) => DataValue.str(a[0].asString().toLowerCase()), VT_CARACTER);
	F['SUBCADENA'] = new Funcion(VT_CARACTER, (a) => {
		const s = a[0].asString(); const l = s.length;
		let f = a[1].asInt(), t = a[2].asInt();
		if (!inter.lang.baseZeroArrays) { f--; t--; }
		if (t > l - 1) t = l - 1;
		if (f < 0) f = 0;
		if (t < f) return DataValue.empty(VT_CARACTER);
		return DataValue.str(s.substring(f, t + 1));
	}, VT_CARACTER, VT_NUMERICA_ENTERA, VT_NUMERICA_ENTERA);
	F['CONCATENAR'] = new Funcion(VT_CARACTER, (a) => DataValue.str(a[0].asString() + a[1].asString()), VT_CARACTER, VT_CARACTER);
	const atof = (a) => {
		const s = a[0].asString();
		let punto = false; let j = 0;
		if (s.length && (s[0] === '+' || s[0] === '-')) j++;
		for (let i = j; i < s.length; i++) {
			if (!punto && s[i] === '.') punto = true;
			else if (s[i] < '0' || s[i] > '9') { err(`La cadena ("${s}") no representa un número.`, 311); return DataValue.empty(VT_NUMERICA); }
		}
		return DataValue.real(parseFloat(s) || 0);
	};
	F['CONVERTIRANUMERO'] = F['CONVERTIRANÚMERO'] = new Funcion(VT_NUMERICA, atof, VT_CARACTER);
	F['CONVERTIRATEXTO'] = new Funcion(VT_CARACTER, (a) => DataValue.str(a[0].forUser()), VT_NUMERICA);
	return F;
}

/* ---------------- Memoria (ámbito de variables) ---------------- */
class Memoria {
	constructor(inter, func = null) {
		this.inter = inter;
		this.func = func;       // null => proceso principal
		this.info = new Map();  // nombre -> {type:tipo_var, dims:int[]|null, defined, readOnly}
		this.values = new Map(); // nombreCompleto -> DataValue
		this.aliases = new Map(); // nombre -> {mem, ref}
	}
	static quitarIndices(n) { const p = n.indexOf('('); return p === -1 ? n : n.substring(0, p); }
	_resolve(nombre) { // resuelve alias recursivamente (como el original)
		let mem = this, nom = nombre;
		const seen = new Set();
		while (true) {
			const base = Memoria.quitarIndices(nom);
			const al = mem.aliases.get(base);
			if (!al) return { mem, nombre: nom };
			if (seen.has(al)) return { mem, nombre: nom }; // ciclo: no seguir
			seen.add(al);
			let ref = al.ref;
			if (nom !== base) { // acceso con índices a través de alias
				const rbase = Memoria.quitarIndices(ref);
				ref = rbase + nom.substring(base.length);
			}
			mem = al.mem; nom = ref;
		}
	}
	existe(nombre) { const r = this._resolve(Memoria.quitarIndices(nombre)); return r.mem.info.has(Memoria.quitarIndices(r.nombre)); }
	leerDims(nombre) {
		// si es función predefinida, no es arreglo
		if (this.inter.builtins[Memoria.quitarIndices(nombre)]) return null;
		// como el original: si es alias a una POSICIÓN (con índices), no es un arreglo
		const base = Memoria.quitarIndices(nombre);
		if (this.aliases.has(base)) {
			const al = this.aliases.get(base);
			if (al.ref.indexOf('(') !== -1) return null;
			return al.mem.leerDims(al.ref);
		}
		const inf = this.info.get(base);
		return inf && inf.dims ? inf.dims : null;
	}
	leerTipo(nombre) {
		const r = this._resolve(nombre);
		const inf = r.mem.info.get(Memoria.quitarIndices(r.nombre));
		if (inf) { const t = tvClone(inf.type); t.readOnly = inf.readOnly; return t; }
		return tvClone(VT_DESCONOCIDO);
	}
	definirTipo(nombre, tipo, rounded) {
		const nom = Memoria.quitarIndices(nombre);
		const r = this._resolve(nom);
		let inf = r.mem.info.get(Memoria.quitarIndices(r.nombre));
		if (!inf) { inf = { type: tvClone(VT_DESCONOCIDO), dims: null, defined: false, readOnly: false, used: false }; r.mem.info.set(Memoria.quitarIndices(r.nombre), inf); }
		let ok;
		if (rounded !== undefined) { inf.type = tvClone(tipo); inf.type.rounded = rounded; inf.defined = true; ok = true; }
		else ok = tvSet(inf.type, tipo);
		inf.enabled = true;
		return ok;
	}
	estaDefinida(nombre) { const r = this._resolve(nombre); const inf = r.mem.info.get(Memoria.quitarIndices(r.nombre)); return !!inf && !!inf.defined; }
	estaInicializada(nombre) { const r = this._resolve(nombre); return r.mem.values.has(r.nombre); }
	esArgumento(nombre) {
		const nom = Memoria.quitarIndices(nombre);
		if (this.func) return this.func.nombres.indexOf(nom) > 0;
		return false;
	}
	haSidoUsada(nombre) { const r = this._resolve(nombre); const inf = r.mem.info.get(Memoria.quitarIndices(r.nombre)); return !!inf && !!inf.used; }
	setReadOnly(nombre, v) { const r = this._resolve(nombre); const inf = r.mem.info.get(Memoria.quitarIndices(r.nombre)); if (inf) inf.readOnly = v; }
	desinicializar(nombre) { const r = this._resolve(nombre); r.mem.values.delete(r.nombre); }
	agregarAlias(nombre, ref, memRef) { this.aliases.set(Memoria.quitarIndices(nombre), { mem: memRef, ref }); }
	agregarArreglo(nombre, dims) {
		const r = this._resolve(nombre);
		const nom = Memoria.quitarIndices(r.nombre);
		let inf = r.mem.info.get(nom);
		if (!inf) { inf = { type: tvClone(VT_DESCONOCIDO), dims: null, defined: false, readOnly: false, used: false }; r.mem.info.set(nom, inf); }
		inf.dims = dims.slice();
	}
	leerValor(nombre) {
		const r = this._resolve(nombre);
		let v = r.mem.values.get(r.nombre);
		if (v === undefined) {
			const nom = Memoria.quitarIndices(r.nombre);
			const inf = r.mem.info.get(nom);
			v = DataValue.empty(inf ? tvClone(inf.type) : tvClone(VT_DESCONOCIDO));
			r.mem.values.set(r.nombre, v); // operator[] crea la entrada (como el original)
			if (inf) inf.used = true;
		}
		return v;
	}
	leer(nombre) { const v = this.leerValor(nombre); const c = new DataValue(tvClone(v.type), v.value, v.kind); c.type = this.leerTipo(nombre); return c; }
	escribirValor(nombre, valor) {
		const r = this._resolve(nombre);
		const nom = Memoria.quitarIndices(r.nombre);
		let inf = r.mem.info.get(nom);
		if (!inf) { inf = { type: tvClone(VT_DESCONOCIDO), dims: null, defined: false, readOnly: false, used: false }; r.mem.info.set(nom, inf); }
		inf.used = true;
		r.mem.values.set(r.nombre, new DataValue(tvClone(valor.type), valor.value, valor.kind));
	}
	reset() { // como FakeReset/tipo_var::reset del original: limpia flags/dims/valores, CONSERVA los tipos inferidos
		for (const [, inf] of this.info) {
			inf.readOnly = false;
			inf.defined = false;
			inf.used = false;
			inf.enabled = false;
			inf.dims = null;
		}
		this.values.clear();
	}
	/* snapshot de variables para el panel (árbol de scopes) */
	snapshot() {
		const out = [];
		for (const [nom, inf] of this.info) {
			if (nom === '') continue;
			if (inf.dims) {
				const elems = [];
				const total = inf.dims.slice(1).reduce((a, b) => a * b, 1);
				const base = this.inter.lang.baseZeroArrays ? 0 : 1;
				for (let i = 0; i < total; i++) {
					let idx = [], naux = 1;
					for (let j = inf.dims[0]; j > 0; j--) { idx.unshift(base + Math.floor(i / naux) % inf.dims[j]); naux *= inf.dims[j]; }
					const key = nom + '(' + idx.join(',') + ')';
					const v = this.values.get(key);
					elems.push({ name: key, value: v && !v.isEmpty() ? v.forUser() : null, type: v ? v.type : inf.type });
				}
				out.push({ name: nom + '[' + inf.dims.slice(1).join(',') + ']', array: true, elements: elems });
			} else {
				const v = this.values.get(nom);
				out.push({ name: nom, value: v && !v.isEmpty() ? v.forUser() : null, type: v ? v.type : inf.type });
			}
		}
		return out;
	}
}

/* GuestTipo: tipo estimado de un dato ingresado por teclado */
function guestTipo(str) {
	if (str.length === 0) return tvClone(VT_DESCONOCIDO);
	if (str === 'VERDADERO' || str === 'FALSO') return { cb_log: true, cb_num: false, cb_car: true, rounded: false }; // vt_caracter_o_logica
	let ret = tv(false, true, true); // vt_caracter_o_numerica
	let punto = false;
	for (let x = 0; x < str.length; x++) {
		if (str[x] === '.') {
			if (punto) { ret = tv(false, false, true); break; }
			punto = true;
		} else if (str[x] < '0' || str[x] > '9') {
			if (x !== 0 || (str[x] !== '-' && str[x] !== '+')) { ret = tv(false, false, true); break; }
		}
	}
	return ret;
}

/* palabra reservada (del PalabraReservada original) */
function palabraReservada(s) {
	return ['Y', 'O', 'NO', 'MOD', 'LEER', 'ESCRIBIR', 'MIENTRAS', 'HACER', 'SEGUN', 'VERDADERO', 'FALSO',
		'PARA', 'REPETIR', 'SI', 'SINO', 'ENTONCES', 'DIMENSION', 'PROCESO', 'FINSI', 'FINPARA', 'FINSEGUN',
		'FINPROCESO', 'FINMIENTRAS', 'HASTA', 'DEFINIR', 'COMO', 'FIN', 'IMPRIMIR', 'BORRAR', 'LIMPIAR',
		'PANTALLA', 'BORRARPANTALLA', 'LIMPIARPANTALLA', 'SIN', 'BAJAR', 'SINBAJAR', 'SALTAR', 'SINSALTAR'].indexOf(s) !== -1;
}

const PseudoCore = { EPS, tv, VT_ERROR, VT_DESCONOCIDO, VT_LOGICA, VT_NUMERICA, VT_CARACTER, VT_NUMERICA_ENTERA, VT_CARACTER_O_NUMERICA, tvSet, tvIntersect, tvIsOk, tvIsKnown, tvEq, tvCanBe, tvClone, DataValue, numToStr, esLetra, setAllowAccents, toUpperEsp, parteDePalabra, firstWord, leftCompare, rightCompare, rightCompareFix, fixAcentos, trimEsp, buscarComa, pseudoFind, Funcion, PSeIntError, makeBuiltins, Memoria, guestTipo, palabraReservada };
if (typeof module !== 'undefined' && module.exports) module.exports = PseudoCore;
else if (typeof window !== 'undefined') window.PseudoCore = PseudoCore;
