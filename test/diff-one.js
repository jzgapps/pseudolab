'use strict';
// Muestra diff línea por línea entre esperado y obtenido
const fs = require('fs');
const path = require('path');
const { Interpreter } = require('../app/js/engine-interp.js');
const { PSeIntError } = require('../app/js/engine-core.js');
const name = process.argv[2];
const TEST_DIR = path.join(__dirname, '..', 'pseint-src', 'test');
const src = fs.readFileSync(path.join(TEST_DIR, name + '.psc'), 'latin1');
const expected = fs.readFileSync(path.join(TEST_DIR, name + '.out'), 'latin1').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
const argPath = path.join(TEST_DIR, name + '.arg');
let inputs = [];
const lang = {};
const FLAGMAP = { integer_only_switch: 'integerOnlySwitch', force_define_vars: 'forceDefineVars', force_init_vars: 'forceInitVars', force_semicolon: 'forceSemicolon', base_zero_arrays: 'baseZeroArrays', allow_concatenation: 'allowConcatenation', allow_dinamyc_dimensions: 'allowDynamicDimensions', overload_equal: 'overloadEqual', coloquial_conditions: 'coloquialConditions', lazy_syntax: 'lazySyntax', word_operators: 'wordOperators', enable_user_functions: 'enableUserFunctions', enable_string_functions: 'enableStringFunctions', deduce_negative_for_step: 'deduceNegativeStep', allow_accents: 'allowAccents', allow_repeat_while: 'allowRepeatWhile', allow_for_each: 'allowForEach', protect_for_counter: 'protectForCounter' };
if (fs.existsSync(argPath)) {
	const raw = fs.readFileSync(argPath, 'utf8');
	const re = /--([a-z_]+)=("[^"]*"|[^\s]*)/g;
	let m;
	while ((m = re.exec(raw)) !== null) {
		const v = m[2];
		if (m[1] === 'input') inputs.push(v);
		else if (FLAGMAP[m[1]]) lang[FLAGMAP[m[1]]] = v === '1' || v === 'true';
	}
}
let out = '';
const holder = {};
const io = {
	output: (t) => { out += t; },
	input: async () => {
		if (!inputs.length) throw new PSeIntError('Sin entradas disponibles.', holder.inter ? holder.inter.currentUserLine : 0, false, 214);
		const v = inputs.shift(); out += v + '\n'; return v;
	},
	clear: () => { out += '***LimpiarPantalla***\n'; },
	esperarTecla: async () => { out += '***EsperarTecla***\n'; },
	sleep: async (ms) => { out += '***Esperar' + ms + '***\n'; }
};
const inter = new Interpreter(io, lang);
holder.inter = inter;
(async () => {
	try {
		await inter.load(src);
		if (inter.parseErrors && inter.parseErrors.length) {
			for (const pe of inter.parseErrors) out += `=== Line ${pe.linea}: SynError ${pe.code || 0}\n`;
		} else {
			await inter.run();
		}
	} catch (e) {
		if (e instanceof PSeIntError) out += `=== Line ${e.linea}: ${e.isSyntax ? 'SynError' : 'ExeError'} ${e.code || 0}\n`;
		else out += `=== Line 0: InternalError 0 [${e.message}]\n`;
	}
	out = out.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
	const esp = expected.split('\n');
	const obt = out.split('\n');
	const n = Math.max(esp.length, obt.length);
	for (let i = 0; i < n; i++) {
		const e = esp[i] !== undefined ? esp[i] : '<fin>';
		const o = obt[i] !== undefined ? obt[i] : '<fin>';
		console.log((e === o ? ' ' : '*') + ' ' + (i + 1) + ' ESP=' + JSON.stringify(e) + ' OBT=' + JSON.stringify(o));
	}
})();
