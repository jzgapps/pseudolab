/* Compone el sitio publicable (Pages y Tauri):
 *   site/       → versión JS en la raíz (index.html, css/, js/, favicon.png)
 *   site/rust/  → versión Rust/WASM autocontenida (index.html, js/ + copias
 *                 de css/, favicon.png y js/app.js de la versión JS)
 * Tauri usa frontendDist=site/rust (solo la versión Rust).
 *   node scripts/build-site.js
 */
'use strict';
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const site = path.join(root, 'site');

fs.rmSync(site, { recursive: true, force: true });
fs.mkdirSync(site, { recursive: true });

// raíz = versión JS (igual que el despliegue histórico de Pages)
for (const item of fs.readdirSync(path.join(root, 'app'))) {
	fs.cpSync(path.join(root, 'app', item), path.join(site, item), { recursive: true });
}

// /rust = versión Rust/WASM (copiada de web-rust/)
fs.cpSync(path.join(root, 'web-rust'), path.join(site, 'rust'), { recursive: true });

// autocontenido: assets compartidos de la UI dentro de /rust
const rustDir = path.join(site, 'rust');
fs.cpSync(path.join(root, 'app', 'css'), path.join(rustDir, 'css'), { recursive: true });
fs.copyFileSync(path.join(root, 'app', 'favicon.png'), path.join(rustDir, 'favicon.png'));
fs.copyFileSync(path.join(root, 'app', 'js', 'app.js'), path.join(rustDir, 'js', 'app.js'));

console.log('site/ listo: raíz (JS) + rust/ (Rust/WASM autocontenido)');
