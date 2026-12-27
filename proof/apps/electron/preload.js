const { contextBridge, ipcRenderer } = require('electron')
contextBridge.exposeInMainWorld('proof', row => ipcRenderer.send('log', row))
