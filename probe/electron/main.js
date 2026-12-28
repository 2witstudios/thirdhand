const { app, BrowserWindow } = require('electron')
app.whenReady().then(() => new BrowserWindow({ x: 20, y: 20, width: 640, height: 440 }).loadURL(process.argv[process.argv.length - 1]))
