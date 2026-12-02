/* ============================================================
 * PseudoLab - Interfaz web (usa el motor en js/engine-*.js)
 * Compatible con navegadores y con Electron (vía window.pseudolab)
 * ============================================================ */
(function () {
	'use strict';
	const $ = (id) => document.getElementById(id);
	const editor = $('editor'), highlightCode = $('highlight-code'),
		highlight = $('highlight'), gutter = $('gutter'),
		consoleBox = $('console'), consoleInput = $('console-input'),
		inputRow = $('input-row'), errorsBar = $('errors-bar'),
		statusEl = $('status'), cursorPos = $('cursor-pos'),
		varsBox = $('vars'), fileLabel = $('file-label'),
		btnRun = $('btn-run'), btnStop = $('btn-stop'), btnKey = $('btn-key');

	const Interp = window.PseudoInterpreter;
	let currentFile = 'sin título.psc';
	let currentPath = null;
	let running = false;
	let inter = null;

	const DEFAULT_CODE = 'Algoritmo sin_titulo\n\tEscribir "Hola mundo";\nFinAlgoritmo\n';

	/* ---------------- resaltado ---------------- */
	const KEYWORDS = ('proceso algoritmo finproceso finalgoritmo funcion función finfuncion finfunción ' +
		'subproceso subalgoritmo finsubproceso finsubalgoritmo definir como dimension dimensión ' +
		'si entonces sino finsi mientras hacer finmientras repetir hasta que finpara para con paso desde cada ' +
		'segun segun hacer finsegun opcion opción caso de otro modo ' +
		'escribir imprimir mostrar informar leer borrar limpiar pantalla borrarpantalla limpiarpantalla ' +
		'esperar tecla esperartecla segundos segundo milisegundos milisegundo sinsaltar sinbajar sin saltar sin bajar ' +
		'y o no mod es son verdadero falso').split(' ');
	const KEYSET = {};
	KEYWORDS.forEach((k) => { KEYSET[k] = 1; });
	const FUNCS = ('rc raiz abs ln exp sen asen acos cos tan atan azar aleatorio trunc redon pi euler ' +
		'longitud subcadena mayusculas mayúsculas minusculas minúsculas concatenar convertiranumero ' +
		'convertiranúmero convertiratexto').split(' ');
	const FUNCSET = {};
	FUNCS.forEach((f) => { FUNCSET[f] = 1; });

	function esc(s) { return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;'); }

	function highlightCode_fn() {
		const src = editor.value;
		let out = '', i = 0;
		const n = src.length;
		while (i < n) {
			const c = src[i];
			if (c === '/' && src[i + 1] === '/') {
				let j = i;
				while (j < n && src[j] !== '\n') j++;
				out += '<span class="c">' + esc(src.slice(i, j)) + '</span>';
				i = j;
			} else if (c === '"' || c === "'") {
				let j = i + 1;
				while (j < n && src[j] !== c && src[j] !== '\n') j++;
				if (j < n && src[j] === c) j++;
				out += '<span class="s">' + esc(src.slice(i, j)) + '</span>';
				i = j;
			} else if (/[A-Za-zÁÉÍÓÚÜÑáéíóúüñ_]/.test(c)) {
				let j = i;
				while (j < n && /[A-Za-zÁÉÍÓÚÜÑáéíóúüñ_0-9]/.test(src[j])) j++;
				const w = src.slice(i, j), wl = w.toLowerCase();
				if (KEYSET[wl]) out += '<span class="k">' + esc(w) + '</span>';
				else if (FUNCSET[wl]) out += '<span class="f">' + esc(w) + '</span>';
				else out += esc(w);
				i = j;
			} else if (/[0-9]/.test(c) || (c === '.' && /[0-9]/.test(src[i + 1] || ''))) {
				let j = i;
				while (j < n && /[0-9.]/.test(src[j])) j++;
				out += '<span class="n">' + esc(src.slice(i, j)) + '</span>';
				i = j;
			} else {
				out += esc(c);
				i++;
			}
		}
		highlightCode.innerHTML = out + '\n';
		const lines = src.split('\n').length;
		const g = [];
		for (let k = 1; k <= lines; k++) g.push(k);
		gutter.textContent = g.join('\n');
		syncScroll();
	}
	function syncScroll() {
		highlight.scrollTop = editor.scrollTop;
		highlight.scrollLeft = editor.scrollLeft;
		gutter.scrollTop = editor.scrollTop;
	}
	function updateCursor() {
		const v = editor.value.slice(0, editor.selectionStart).split('\n');
		cursorPos.textContent = 'Línea ' + v.length + ', Col ' + (v[v.length - 1].length + 1);
	}
	editor.addEventListener('input', () => { highlightCode_fn(); updateCursor(); clearErrors(); setStatus('Editado (sin guardar).'); });
	editor.addEventListener('scroll', syncScroll);
	editor.addEventListener('keyup', updateCursor);
	editor.addEventListener('click', updateCursor);
	editor.addEventListener('keydown', (e) => {
		if (e.key === 'Tab') {
			e.preventDefault();
			const s = editor.selectionStart, en = editor.selectionEnd;
			editor.setRangeText('\t', s, en, 'end');
			highlightCode_fn();
		}
	});
	// Atajos globales (funcionan aunque el foco no esté en el editor)
	document.addEventListener('keydown', (e) => {
		if (e.key === 'F9') { e.preventDefault(); runCode(); return; }
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); saveFile(); return; }
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'o') { e.preventDefault(); openFile(); return; }
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') { e.preventDefault(); newFile(); return; }
	});

	/* ---------------- consola / IO ---------------- */
	function printOut(text, cls) {
		const span = document.createElement('span');
		if (cls === 'error') span.className = 'out-error';
		else if (cls === 'info') span.className = 'out-info';
		span.textContent = text;
		consoleBox.appendChild(span);
		consoleBox.scrollTop = consoleBox.scrollHeight;
	}
	function setStatus(t) { statusEl.textContent = t; }

	let inputResolve = null, keyResolve = null;
	consoleInput.addEventListener('keydown', (e) => {
		if (e.key === 'Enter' && inputResolve) {
			const v = consoleInput.value;
			consoleInput.value = '';
			printOut(v + '\n');
			inputRow.hidden = true;
			const r = inputResolve; inputResolve = null;
			r(v);
		}
	});
	btnKey.addEventListener('click', () => {
		if (keyResolve) {
			btnKey.hidden = true;
			printOut('[tecla]\n', 'info');
			const r = keyResolve; keyResolve = null;
			r();
		}
	});
	document.addEventListener('keydown', (e) => {
		if (keyResolve && running && document.activeElement !== consoleInput && document.activeElement !== editor) {
			btnKey.hidden = true;
			const r = keyResolve; keyResolve = null;
			r();
		}
	});

	function makeIO() {
		return {
			output: (t) => printOut(t),
			input: () => new Promise((res) => {
				inputRow.hidden = false;
				consoleInput.focus();
				inputResolve = res;
			}),
			clear: () => { consoleBox.textContent = ''; },
			esperarTecla: () => new Promise((res) => {
				btnKey.hidden = false;
				printOut('(pulse una tecla o el botón)…\n', 'info');
				keyResolve = res;
				btnKey.focus();
			}),
			sleep: (ms) => new Promise((res) => setTimeout(res, Math.min(ms, 60000)))
		};
	}

	function typeName(t) {
		if (!t) return '';
		if (t.cb_num && !t.cb_car && !t.cb_log) return t.rounded ? 'Entero' : 'Numérico';
		if (t.cb_car && !t.cb_num && !t.cb_log) return 'Caracter';
		if (t.cb_log && !t.cb_num && !t.cb_car) return 'Lógico';
		return '?';
	}
	function escHtml(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;'); }
	function refreshVars() {
		if (!inter || !inter.memoria) { varsBox.innerHTML = '<em>Sin ejecución.</em>'; return; }
		const scopes = [];
		scopes.push({ name: inter.callStack.length ? inter.callStack[inter.callStack.length - 1].name : (inter.mainProcessName || 'proceso'), mem: inter.memoria });
		let html = '';
		for (const sc of scopes) {
			const snap = sc.mem.snapshot();
			if (!snap.length) continue;
			html += '<div><b>' + escHtml(sc.name) + '</b><table>';
			for (const v of snap) {
				if (v.array) {
					html += '<tr><td class="arr">' + escHtml(v.name) + '</td><td></td></tr>';
					for (const e of v.elements) {
						html += '<tr><td>&nbsp;&nbsp;' + escHtml(e.name) + '</td><td>' + escHtml(e.value === null ? '?' : e.value) + '</td></tr>';
					}
				} else {
					html += '<tr><td>' + escHtml(v.name) + ' <small>(' + typeName(v.type) + ')</small></td><td>' + escHtml(v.value === null ? '?' : v.value) + '</td></tr>';
				}
			}
			html += '</table></div>';
		}
		varsBox.innerHTML = html || '<em>Sin variables.</em>';
	}

	function clearErrors() { errorsBar.hidden = true; errorsBar.textContent = ''; }
	function showErrors(list) {
		errorsBar.textContent = '';
		for (const e of list) {
			const div = document.createElement('div');
			div.innerHTML = '<span class="err-line">Línea ' + e.linea + '</span>: ERROR ' + (e.code || '') + ' ' + esc(e.message || '');
			div.querySelector('.err-line').addEventListener('click', () => gotoLine(e.linea));
			errorsBar.appendChild(div);
		}
		errorsBar.hidden = false;
	}
	function gotoLine(n) {
		const lines = editor.value.split('\n');
		let pos = 0;
		for (let i = 0; i < Math.min(n - 1, lines.length); i++) pos += lines[i].length + 1;
		editor.focus();
		editor.setSelectionRange(pos, pos + (lines[n - 1] || '').length);
		updateCursor();
	}

	async function runCode() {
		if (running) return;
		clearErrors();
		consoleBox.textContent = '';
		varsBox.innerHTML = '<em>Ejecutando…</em>';
		btnRun.disabled = true;
		btnStop.disabled = false;
		running = true;
		setStatus('Ejecutando…');
		const src = editor.value;
		inter = new Interp.Interpreter(makeIO());
		inter.onLine = () => { /* resaltar línea actual (throttle simple) */ };
		try {
			await inter.load(src);
			if (inter.parseErrors && inter.parseErrors.length) {
				showErrors(inter.parseErrors.map((e) => ({ linea: e.linea, code: e.code, message: '' })));
				setStatus('Errores de sintaxis: ' + inter.parseErrors.length + '.');
			} else {
				await inter.run();
				setStatus('Ejecución finalizada.');
			}
		} catch (e) {
			if (e && e.linea !== undefined) {
				showErrors([{ linea: e.linea, code: e.code || '', message: (e.message || '').replace(/^ERROR: /, '') }]);
				setStatus((e.isSyntax ? 'Error de sintaxis' : 'Error de ejecución') + ' en línea ' + e.linea + '.');
				printOut('\n*** ' + (e.isSyntax ? 'Error de sintaxis' : 'Error de ejecución') + ' en línea ' + e.linea + ': ' + (e.message || '').replace(/^ERROR: /, '') + ' ***\n', 'error');
				if (e.callStack && e.callStack.length) {
					for (const f of e.callStack) printOut('...dentro del subproceso ' + f.name + '.\n', 'error');
				}
			} else {
				printOut('\n*** Error interno: ' + (e && e.message) + ' ***\n', 'error');
				setStatus('Error interno.');
			}
		} finally {
			running = false;
			if (inter) inter.halted = true;
			inputResolve = null; keyResolve = null;
			inputRow.hidden = true; btnKey.hidden = true;
			btnRun.disabled = false;
			btnStop.disabled = true;
			try { refreshVars(); } catch (_) { /* noop */ }
		}
	}
	btnRun.addEventListener('click', runCode);
	function stopExecution() {
		if (!running || !inter) return;
		inter.halted = true;
		// liberar promesas pendientes (Leer/EsperarTecla) para que la ejecución
		// se desenrolle hasta el finally y el menú vuelva a habilitarse
		if (inputResolve) {
			const r = inputResolve; inputResolve = null;
			inputRow.hidden = true;
			consoleInput.value = '';
			r('');
		}
		if (keyResolve) {
			const r = keyResolve; keyResolve = null;
			btnKey.hidden = true;
			r();
		}
		setStatus('Deteniendo…');
	}
	btnStop.addEventListener('click', stopExecution);
	$('btn-clear').addEventListener('click', () => { consoleBox.textContent = ''; });

	/* ---------------- archivos .psc ---------------- */
	function isElectron() { return !!(window.pseudolab && window.pseudolab.isElectron); }
	// nativo = Electron o Tauri (ambos exponen window.pseudolab con
	// openFile/saveFile; ver app/js/app.js rama Electron y web-rust/js/tauri-bridge.js)
	function hasNative() { return !!(window.pseudolab && (window.pseudolab.isElectron || window.pseudolab.isTauri)); }
	function setFile(name, filePath) {
		currentFile = name;
		if (filePath !== undefined) currentPath = filePath;
		fileLabel.textContent = name;
	}

	function newFile() {
		if (running) return;
		editor.value = DEFAULT_CODE;
		highlightCode_fn(); updateCursor(); clearErrors();
		setFile('sin título.psc', null);
		setStatus('Nuevo archivo.');
	}
	async function openFile() {
		if (running) return;
		try {
			if (hasNative()) {
				const r = await window.pseudolab.openFile();
				if (r) { editor.value = r.content; setFile(r.name, r.filePath || null); }
			} else {
				$('file-input').click();
				return;
			}
		} catch (e) { setStatus('No se pudo abrir: ' + e.message); return; }
		highlightCode_fn(); updateCursor(); clearErrors();
		setStatus('Archivo abierto.');
	}
	$('file-input').addEventListener('change', (e) => {
		const f = e.target.files[0];
		if (!f) return;
		const rd = new FileReader();
		rd.onload = () => {
			editor.value = String(rd.result || '');
			setFile(f.name);
			highlightCode_fn(); updateCursor(); clearErrors();
			setStatus('Archivo abierto.');
		};
		rd.readAsText(f, 'UTF-8');
		e.target.value = '';
	});
	async function saveFile() {
		const content = editor.value;
		try {
			if (hasNative()) {
				const r = await window.pseudolab.saveFile(currentFile, content, currentPath);
				if (r) { setFile(r.name, r.filePath); setStatus('Guardado.'); }
			} else {
				const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
				const a = document.createElement('a');
				a.href = URL.createObjectURL(blob);
				a.download = currentFile.endsWith('.psc') ? currentFile : currentFile + '.psc';
				document.body.appendChild(a);
				a.click();
				setTimeout(() => { URL.revokeObjectURL(a.href); a.remove(); }, 500);
				setStatus('Descargado.');
			}
		} catch (e) { setStatus('No se pudo guardar: ' + e.message); }
	}
	$('btn-new').addEventListener('click', newFile);
	$('btn-open').addEventListener('click', openFile);
	$('btn-save').addEventListener('click', saveFile);

	/* ---------------- ejemplos ---------------- */
	const EXAMPLES = {
		'Hola mundo': 'Algoritmo HolaMundo\n\tEscribir "Hola mundo";\nFinAlgoritmo\n',
		'Promedio': 'Algoritmo Promedio\n\tDefinir n, i Como Entero;\n\tDefinir suma, x Como Real;\n\tEscribir "Cantidad de datos:";\n\tLeer n;\n\tsuma <- 0;\n\tPara i <- 1 Hasta n Hacer\n\t\tEscribir "Dato ", i, ":";\n\t\tLeer x;\n\t\tsuma <- suma + x;\n\tFinPara\n\tEscribir "El promedio es: ", suma/n;\nFinAlgoritmo\n',
		'Factorial (función)': 'Funcion f <- Factorial(n)\n\tSi n <= 1 Entonces\n\t\tf <- 1;\n\tSino\n\t\tf <- n * Factorial(n-1);\n\tFinSi\nFinFuncion\n\nAlgoritmo Principal\n\tDefinir n Como Entero;\n\tEscribir "n:";\n\tLeer n;\n\tEscribir "Factorial: ", Factorial(n);\nFinAlgoritmo\n',
		'Primos (arreglos)': 'Algoritmo Primos\n\tDimension p[100];\n\tDefinir n, i, j, c Como Entero;\n\tEscribir "Cuantos primos?";\n\tLeer n;\n\tc <- 0; i <- 2;\n\tMientras c < n Hacer\n\t\tDefinir esPrimo Como Logico;\n\t\tesPrimo <- Verdadero;\n\t\tPara j <- 2 Hasta trunc(raiz(i))+1 Hacer\n\t\t\tSi i % j = 0 Entonces\n\t\t\t\tesPrimo <- Falso;\n\t\t\tFinSi\n\t\tFinPara\n\t\tSi esPrimo Entonces\n\t\t\tc <- c + 1;\n\t\t\tp[c] <- i;\n\t\tFinSi\n\t\ti <- i + 1;\n\tFinMientras\n\tPara i <- 1 Hasta c Hacer\n\t\tEscribir p[i], " " Sin Saltar;\n\tFinPara\n\tEscribir "";\nFinAlgoritmo\n',
		'Segun y Para Cada': 'Algoritmo Menu\n\tDimension v[3];\n\tv[1] <- "uno"; v[2] <- "dos"; v[3] <- "tres";\n\tPara Cada e De v Hacer\n\t\tEscribir e;\n\tFinPara\n\tDefinir op Como Entero;\n\tEscribir "Opción (1-3):";\n\tLeer op;\n\tSegun op Hacer\n\t\t1: Escribir "Elegiste uno";\n\t\t2,3: Escribir "Elegiste dos o tres";\n\t\tDe Otro Modo:\n\t\t\tEscribir "Opción inválida";\n\tFinSegun\nFinAlgoritmo\n',
		'Condiciones coloquiales': 'Algoritmo Coloquial\n\tDefinir x Como Entero;\n\tEscribir "Ingrese un número:";\n\tLeer x;\n\tSi x Es Par Entonces\n\t\tEscribir "Es par";\n\tSino\n\t\tEscribir "Es impar";\n\tFinSi\n\tSi x Es Mayor Que 10 Y x Es Menor Que 100 Entonces\n\t\tEscribir "Tiene dos cifras";\n\tFinSi\n\tSi x No Es Multiplo De 5 Entonces\n\t\tEscribir "No es múltiplo de 5";\n\tFinSi\nFinAlgoritmo\n'
	};
	const selEx = $('sel-example');
	Object.keys(EXAMPLES).forEach((k) => {
		const o = document.createElement('option');
		o.value = k; o.textContent = k;
		selEx.appendChild(o);
	});
	selEx.addEventListener('change', () => {
		if (running || !selEx.value) return;
		editor.value = EXAMPLES[selEx.value];
		setFile(selEx.value.toLowerCase().replace(/[^a-z0-9]+/g, '_') + '.psc', null);
		highlightCode_fn(); updateCursor(); clearErrors();
		setStatus('Ejemplo cargado.');
		selEx.value = '';
	});

	/* ---------------- ayuda ---------------- */
	$('help-body').innerHTML = [
		'<h3>Estructura básica</h3>',
		'<pre>Algoritmo nombre\n\t// instrucciones\nFinAlgoritmo</pre>',
		'<p>También valen <code>Proceso/FinProceso</code>, <code>SubProceso/SubAlgoritmo/Función</code> y <code>FinSubProceso/FinFuncion</code>. Los archivos usan la extensión <code>.psc</code> y son intercambiables con PSeInt.</p>',
		'<h3>Variables</h3>',
		'<pre>Definir x Como Entero; // Entero, Real, Caracter, Logico\nx &lt;- 5; // asignar (también := )\nDimension v[10]; // arreglos base 1\nLeer x; // leer de consola</pre>',
		'<h3>Salida</h3>',
		'<pre>Escribir "Hola ", nombre; // con salto\nEscribir "a" Sin Saltar; // sin salto\nEsperar 2 Segundos; // Esperar N Milisegundos\nEsperar Tecla; // pausa\nBorrar Pantalla;</pre>',
		'<h3>Control</h3>',
		'<pre>Si cond Entonces ... Sino ... FinSi\nMientras cond Hacer ... FinMientras\nRepetir ... Hasta Que cond\nPara i&lt;-1 Hasta 10 [Con Paso 2] Hacer ... FinPara\nPara Cada e De arreglo Hacer ... FinPara\nSegun x Hacer\n\t1,2: ...\n\tDe Otro Modo: ...\nFinSegun</pre>',
		'<h3>Expresiones</h3>',
		'<p>Operadores: <code>+ - * / ^ % MOD</code>, relacionales <code>= &lt; &gt; &lt;= &gt;= &lt;&gt;</code>, lógicos <code>Y O NO</code> (también <code>&amp; | ~</code>). Comparaciones numéricas con tolerancia como PSeInt. Condiciones coloquiales: <code>X Es Par/Impar/Positivo/Cero/Multiplo De N/Divisible Por N/Mayor Que/Menor Que/Igual A/Distinto De/Entero</code> y <code>No Es ...</code>.</p>',
		'<h3>Funciones predefinidas</h3>',
		'<p><code>RC/RAIZ ABS LN EXP SEN ASEN COS ACOS TAN ATAN AZAR(n) ALEATORIO(a,b) TRUNC REDON PI EULER LONGITUD SUBCADENA MAYUSCULAS MINUSCULAS CONCATENAR CONVERTIRANUMERO CONVERTIRATEXTO</code></p>',
		'<h3>Subprocesos</h3>',
		'<pre>Funcion r &lt;- Doble(x Por Valor)\n\tr &lt;- 2*x;\nFinFuncion\nSubProceso Saludar(n Por Referencia)\n\tEscribir "Hola ", n;\nFinSubProceso</pre>',
		'<p>Los arreglos siempre se pasan por referencia. Comentarios con <code>//</code>. Insensible a mayúsculas y tildes en palabras clave.</p>'
	].join('');
	$('btn-help').addEventListener('click', () => { $('help-modal').hidden = false; });
	$('btn-help-close').addEventListener('click', () => { $('help-modal').hidden = true; });
	$('help-modal').addEventListener('click', (e) => { if (e.target.id === 'help-modal') $('help-modal').hidden = true; });

	/* ---------------- inicio ---------------- */
	editor.value = DEFAULT_CODE;
	highlightCode_fn(); updateCursor();
	setFile('sin título.psc', null);
	if (window.pseudolab && window.pseudolab.isElectron) {
		setStatus('PseudoLab listo (escritorio).');
		window.pseudolab.onOpenFilePath(async (fp) => {
			try {
				const r = await window.pseudolab.openFilePath(fp);
				if (r && !r.error) {
					editor.value = r.content;
					setFile(r.name, r.filePath || null);
					highlightCode_fn(); updateCursor(); clearErrors();
					setStatus('Archivo abierto.');
				} else if (r && r.error) {
					setStatus('No se pudo abrir: ' + r.error);
				}
			} catch (e) { setStatus('No se pudo abrir: ' + e.message); }
		});
	} else if (window.pseudolab && window.pseudolab.isTauri) {
		setStatus('PseudoLab listo (escritorio, motor Rust/WASM).');
	}
})();
