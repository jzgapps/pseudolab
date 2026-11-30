/* PseudoLab - proceso principal de Electron */
const { app, BrowserWindow, dialog, ipcMain } = require('electron');
const path = require('path');
const fs = require('fs');

let mainWindow = null;
let pendingFile = null;

// Abrir .psc con doble clic (Windows)
if (process.platform === 'win32') {
	const arg = process.argv.slice(1).find((a) => a.toLowerCase().endsWith('.psc'));
	if (arg) pendingFile = arg;
}
const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
	app.quit();
} else {
	app.on('second-instance', (event, argv) => {
		const f = argv.slice(1).find((a) => a.toLowerCase().endsWith('.psc'));
		if (f && mainWindow) {
			mainWindow.webContents.send('open-file-path', f);
			if (mainWindow.isMinimized()) mainWindow.restore();
			mainWindow.focus();
		}
		if (f) pendingFile = f;
	});
}

function createWindow() {
	mainWindow = new BrowserWindow({
		width: 1200,
		height: 800,
		minWidth: 800,
		minHeight: 600,
		title: 'PseudoLab',
		icon: path.join(__dirname, 'icon.ico'),
		autoHideMenuBar: true,
		webPreferences: {
			preload: path.join(__dirname, 'preload.js'),
			contextIsolation: true,
			nodeIntegration: false
		}
	});
	mainWindow.loadFile(path.join(__dirname, 'app', 'index.html'));
	mainWindow.webContents.on('did-finish-load', () => {
		if (pendingFile) {
			mainWindow.webContents.send('open-file-path', pendingFile);
			pendingFile = null;
		}
	});
	mainWindow.on('closed', () => { mainWindow = null; });
}

app.whenReady().then(createWindow);
app.on('window-all-closed', () => {
	if (process.platform !== 'darwin') app.quit();
});
app.on('activate', () => {
	if (BrowserWindow.getAllWindows().length === 0) createWindow();
});

// Abrir archivo .psc
ipcMain.handle('open-file', async () => {
	const r = await dialog.showOpenDialog(mainWindow, {
		title: 'Abrir pseudocódigo',
		filters: [{ name: 'PSeInt (*.psc)', extensions: ['psc'] }, { name: 'Todos', extensions: ['*'] }],
		properties: ['openFile']
	});
	if (r.canceled || !r.filePaths.length) return null;
	const fp = r.filePaths[0];
	const content = fs.readFileSync(fp, 'utf8');
	return { name: path.basename(fp), filePath: fp, content };
});

// Abrir por ruta (doble clic / arrastrar)
ipcMain.handle('open-file-path', async (event, fp) => {
	try {
		const content = fs.readFileSync(fp, 'utf8');
		return { name: path.basename(fp), filePath: fp, content };
	} catch (e) {
		return { error: String(e.message || e) };
	}
});

// Guardar archivo .psc
ipcMain.handle('save-file', async (event, currentName, content, currentPath) => {
	let fp = currentPath;
	if (!fp) {
		const r = await dialog.showSaveDialog(mainWindow, {
			title: 'Guardar pseudocódigo',
			defaultPath: currentName && currentName.endsWith('.psc') ? currentName : 'sin_titulo.psc',
			filters: [{ name: 'PSeInt (*.psc)', extensions: ['psc'] }]
		});
		if (r.canceled || !r.filePath) return null;
		fp = r.filePath;
		if (!fp.toLowerCase().endsWith('.psc')) fp += '.psc';
	}
	fs.writeFileSync(fp, content, 'utf8');
	return { name: path.basename(fp), filePath: fp };
});
