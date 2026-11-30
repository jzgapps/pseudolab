/* Corre un solo test y responde PASS o FAIL con diff */
'use strict';
const fs = require('fs');
const path = require('path');
const { Interpreter } = require('../app/js/engine-interp.js');
const { PSeIntError } = require('../app/js/engine-core.js');

const name = process.argv[2];
const TEST_DIR = path.join(__dirname, '..', 'pseint-src', 'test');
const pscPath = path.join(TEST_DIR, name + '.psc');
const src = fs.readFileSync(pscPath, 'latin1');
const expected = fs.readFileSync(path.join(TEST_DIR, name + '.out'), 'latin1').replace(/\r\n/g, '\n').replace(/\r/g, '\n');
const argPath = path.join(TEST_DIR, name + '.arg');
let inputs = [];
const lang = {};
const FLAGMAP = {
	integer_only_switch: 'integerOnlySwitch', force_define_vars: 'forceDefineVars',
	force_init_vars: 'forceInitVars', force_semicolon: 'forceSemicolon',
	base_zero_arrays: 'baseZeroArrays', allow_concatenation: 'allowConcatenation',
	allow_dinamyc_dimensions: 'allowDynamicDimensions', overload_equal: 'overloadEqual',
	coloquial_conditions: 'coloquialConditions', lazy_syntax: 'lazySyntax',
	word_operators: 'wordOperators', enable_user_functions: 'enableUserFunctions',
	enable_string_functions: 'enableStringFunctions', deduce_negative_for_step: 'deduceNegativeStep',
	allow_accents: 'allowAccents', allow_repeat_while: 'allowRepeatWhile',
	allow_for_each: 'allowForEach', protect_for_counter: 'protectForCounter'
};
if (fs.existsSync(argPath)) {
	const raw = fs.readFileSync(argPath, 'utf8');
	const re = /--([a-z_]+)=("[^"]*"|[^\s]*)/g;
	let m;
	while ((m = re.exec(raw)) !== null) {
		const v = m[2]; // las comillas son literales (el shell no las quita en expansiones sin comillas)
		if (m[1] === 'input') inputs.push(v);
		else if (FLAGMAP[m[1]]) lang[FLAGMAP[m[1]]] = v === '1' || v === 'true';
	}
}
let out = '';
const io = {
	output: (t) => { out += t; },
	input: async () => { const v = inputs.length ? inputs.shift() : '0'; out += v + '\n'; return v; },
	clear: () => { out += '***LimpiarPantalla***\n'; },
	esperarTecla: async () => { out += '***EsperarTecla***\n'; },
	sleep: async (ms) => { out += '***Esperar' + ms + '***\n'; }
};
const holder = {};
const io2 = {
	output: io.output,
	input: async () => {
		if (!inputs.length) {
			const e = new PSeIntError('Sin entradas disponibles.', holder.inter ? holder.inter.currentUserLine : 0, false, 214);
			throw e;
		}
		const v = inputs.shift(); out += v + '\n'; return v;
	},
	clear: io.clear,
	esperarTecla: io.esperarTecla,
	sleep: io.sleep
};
const inter = new Interpreter(io2, lang);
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
		else { out += `=== Line 0: InternalError 0\n`; }
	}
	out = out.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
	if (out === expected) console.log('PASS');
	else console.log('FAIL ' + name + ' :: esperado=' + JSON.stringify(expected.slice(0, 200)) + ' obtenido=' + JSON.stringify(out.slice(0, 200)));
})();
