/* ============================================================
 * PseudoLab — adaptador del motor Rust/WASM (pseudolab-wasm)
 *
 * Expone `window.PseudoInterpreter` con la MISMA interfaz que
 * engine-interp.js, de modo que app.js funciona sin cambios:
 *
 *   new Interpreter(io)      io = {output, input, clear, esperarTecla, sleep}
 *   await inter.load(src)    → rellena inter.parseErrors (o lanza error 273)
 *   await inter.run()        → ejecuta; lanza errores con {linea, code,
 *                              message, isSyntax, callStack}
 *   inter.halted = true      → detiene en el próximo punto de control
 *   inter.memoria.snapshot() → panel de variables
 *   inter.callStack / mainProcessName / onLine
 *
 * El motor WASM es síncrono y se detiene cuando necesita una entrada
 * (Leer / Esperar Tecla / Esperar). Este adaptador recolecta la entrada
 * con el UI y vuelve a ejecutar el programa desde el inicio con las
 * entradas precargadas (replay determinista: el PRNG del core tiene
 * semilla fija, así que la salida reproducida es idéntica). Solo se
 * muestran los eventos de salida NUEVOS (los ya emitidos no se repiten).
 * ============================================================ */
(function () {
	'use strict';

	/* ---------- carga diferida del wasm ---------- */
	// Navegador: URLs explícitas resueltas contra el documento (el glue vive
	// en js/, junto a este script). Node (tests): __PSL_WASM_BASE__ (dir
	// file:// terminado en /) + __PSL_WASM_BYTES__ para evitar fetch().
	let modPromise = null;
	function wasmModule() {
		if (!modPromise) {
			const nodeBase = (typeof globalThis !== 'undefined' && globalThis.__PSL_WASM_BASE__) || null;
			const glue = nodeBase
				? nodeBase + 'pseudolab_wasm.js'
				: new URL('js/pseudolab_wasm.js', document.baseURI).href;
			const wasm = nodeBase
				? null
				: new URL('js/pseudolab_wasm_bg.wasm', document.baseURI).href;
			modPromise = import(glue).then(async (m) => {
				await m.default({ module_or_path: globalThis.__PSL_WASM_BYTES__ || wasm });
				return m;
			});
		}
		return modPromise;
	}

	/* ---------- codificación latin1 / UTF-8 ---------- */
	function encodeSrc(str) {
		let utf8 = false;
		for (let i = 0; i < str.length; i++) {
			if (str.charCodeAt(i) > 255) { utf8 = true; break; }
		}
		if (!utf8) {
			const b = new Uint8Array(str.length);
			for (let i = 0; i < str.length; i++) b[i] = str.charCodeAt(i);
			return { bytes: b, utf8: false };
		}
		return { bytes: new TextEncoder().encode(str), utf8: true };
	}

	function decode(bytes, utf8) {
		if (utf8) return new TextDecoder('utf-8').decode(bytes);
		let out = '';
		const CHUNK = 0x8000;
		for (let i = 0; i < bytes.length; i += CHUNK) {
			out += String.fromCharCode.apply(null, bytes.subarray(i, i + CHUNK));
		}
		return out;
	}

	/* ---------- errores con la forma que app.js espera ---------- */
	function makeError(err) {
		const e = new Error(err && err.msg ? decodeStr(err.msg) : 'Error');
		e.linea = err ? err.linea : 0;
		e.code = err ? err.code : 0;
		e.isSyntax = !!(err && err.is_syntax);
		e.callStack = (err && err.call_stack ? err.call_stack : []).map((n) => ({ name: n }));
		return e;
	}
	// los strings que llegan del wasm ya vienen como String de JS (JSON.parse
	// decodifica UTF-8); decodeStr solo se usa si vinieran como bytes crudos.
	function decodeStr(x) { return typeof x === 'string' ? x : String(x); }

	function interruptError(line) {
		const e = new Error('Ejecución interrumpida por el usuario.');
		e.linea = line || 0;
		e.code = 0;
		e.isSyntax = false;
		e.callStack = [];
		return e;
	}

	/* ---------- Interpreter (misma interfaz que engine-interp.js) ---------- */
	class Interpreter {
		constructor(io, opts) {
			this.io = io;
			this.opts = opts || {};
			this.flags = this.opts.flags || {};
			this.parseErrors = [];
			this.callStack = [];
			this.mainProcessName = null;
			this.currentUserLine = 0;
			this.running = false;
			this.halted = false;
			this.onLine = null;
			this.memoria = { snapshot: () => [] };
			this._src = null;
			this._utf8 = false;
			this._tokens = [];
			this._delivered = 0;
			this._vars = [];
		}

		async load(src) {
			const enc = encodeSrc(src);
			this._src = enc.bytes;
			this._utf8 = enc.utf8;
			this.parseErrors = [];
			this.callStack = [];
			this.mainProcessName = null;
			this.currentUserLine = 0;
			this.halted = false;
			this._tokens = [];
			this._delivered = 0;
			this._vars = [];
			this.memoria = { snapshot: () => this._vars };

			const mod = await wasmModule();
			const res = JSON.parse(mod.parse(this._src, this._utf8, JSON.stringify(this.flags)));
			if (res.fatal) throw makeError(res.fatal);
			this.parseErrors = res.errors || [];
		}

		async run() {
			if (!this._src) throw new Error('load() no llamado');
			const mod = await wasmModule();
			this.running = true;
			this._tokens = [];
			this._delivered = 0;
			try {
				for (;;) {
					if (this.halted) throw interruptError(this.currentUserLine);
					const res = JSON.parse(mod.run(this._src, this._utf8, JSON.stringify(this.flags), JSON.stringify(this._tokens)));

					// emitir SOLO los eventos nuevos (los previos ya se mostraron)
					const evs = res.events || [];
					for (let i = this._delivered; i < evs.length; i++) {
						const ev = evs[i];
						if (ev[0] === 'clear') this.io.clear();
						else this.io.output(ev[1], ev[2]);
					}
					this._delivered = evs.length;
					if (res.vars) this._vars = res.vars;
					this.memoria = { snapshot: () => this._vars };
					this.callStack = (res.stack || []).map((n) => ({ name: n }));
					this.mainProcessName = res.main || null;
					if (typeof res.line === 'number' && res.line > 0) {
						this.currentUserLine = res.line;
						if (this.onLine) this.onLine(res.line);
					}

					switch (res.status) {
						case 'done':
							return;
						case 'need_input': {
							const v = await this.io.input();
							if (this.halted) throw interruptError(this.currentUserLine);
							this._tokens.push(String(v));
							break;
						}
						case 'need_key': {
							await this.io.esperarTecla();
							if (this.halted) throw interruptError(this.currentUserLine);
							this._tokens.push({ k: 'key' });
							break;
						}
						case 'sleep': {
							await this.io.sleep(typeof res.ms === 'number' ? res.ms : 0);
							if (this.halted) throw interruptError(this.currentUserLine);
							this._tokens.push({ k: 'sleep' });
							break;
						}
						case 'parse_error':
							throw makeError((res.errors && res.errors[0]) || null);
						case 'error':
							throw makeError(res.error);
						default:
							throw new Error('Estado desconocido del motor: ' + res.status);
					}
				}
			} finally {
				this.running = false;
			}
		}
	}

	window.PseudoInterpreter = { Interpreter };
})();
