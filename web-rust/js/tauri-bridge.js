/* ============================================================
 * PseudoLab — bridge de escritorio (Tauri)
 *
 * Expone `window.pseudolab` con la MISMA API que el preload de
 * Electron (app/js/app.js usa isElectron()/openFile/saveFile/
 * onOpenFilePath). Solo se activa cuando existe `window.__TAURI__`
 * (app.withGlobalTauri en tauri.conf.json); en la web no hace nada.
 *
 * Comandos Rust: open_psc / save_psc (src-tauri/src/main.rs).
 * ============================================================ */
(function () {
	'use strict';
	if (!window.__TAURI__ || !window.__TAURI__.core) return;

	const invoke = window.__TAURI__.core.invoke;

	window.pseudolab = {
		isTauri: true,
		isElectron: false,
		openFile: () => invoke('open_psc'),
		saveFile: (name, content, filePath) =>
			invoke('save_psc', { name: name, content: content, filePath: filePath || null }),
		// Arrastrar-y-soltar de archivos: sin equivalente aún en la app Tauri.
		onOpenFilePath: () => {},
	};
})();
