const { app, BrowserWindow } = require("electron")
app.whenReady().then(() => new BrowserWindow({ width: 1000, height: 800 }).loadURL(process.argv[process.argv.length - 1]))
