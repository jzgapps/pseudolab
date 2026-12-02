/* Compone site/ = app/ (versión JS) + rust/ (versión Rust/WASM).
 * Usado por Pages (localmente igual que en CI) y por Tauri (frontendDist).
 *   node scripts/build-site.mjs
 */
'use strict';
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const site = path.join(root, 'site');

fs.rmSync(site, { recursive: true, force: true });
fs.mkdirSync(site, { recursive: true });
fs.cpSync(path.join(root, 'app'), path.join(site, 'app'), { recursive: true });
fs.cpSync(path.join(root, 'web-rust'), path.join(site, 'rust'), { recursive: true });
console.log('site/ listo: app/ (JS) + rust/ (Rust/WASM)');
