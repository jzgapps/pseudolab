'use strict';
const { Interpreter } = require('../app/js/engine-interp.js');
const inter = new Interpreter({ output: t => process.stdout.write('OUT:' + JSON.stringify(t) + '\n'), input: async () => '0', clear: () => {}, esperarTecla: async () => {}, sleep: async () => {} });
inter.load('SubAlgoritmo x<-foo1(a)\n x <- 2*a;\nFinSubAlgoritmo\nAlgoritmo Main\n escribir foo1(2);\nFinAlgoritmo');
console.log('mainFunc line_start:', inter.mainFunc.line_start, 'line_end:', inter.mainFunc.line_end);
(async () => {
	try { await inter.run(); } catch (e) { console.log('ERR:', e.message); }
})();
