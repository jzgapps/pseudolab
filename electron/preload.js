/* PseudoLab - puente seguro entre la app web y Electron */
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('pseudolab', {
	isElectron: true,
	openFile: () => ipcRenderer.invoke('open-file'),
	openFilePath: (fp) => ipcRenderer.invoke('open-file-path', fp),
	saveFile: (name, content, filePath) => ipcRenderer.invoke('save-file', name, content, filePath || null),
	onOpenFilePath: (cb) => ipcRenderer.on('open-file-path', (event, fp) => cb(fp))
});
