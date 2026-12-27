// The Electron test app: the web page, with a menu and window of its own. usage: electron . <name> <log file>
const { app, BrowserWindow, Menu, ipcMain } = require('electron'), fs = require('fs'), path = require('path')
const [name, file] = process.argv.slice(-2)
fs.writeFileSync(file, '')
const write = row => fs.appendFileSync(file, JSON.stringify({ app: name, ...row }) + '\n')
const log = (what, control = '', value = null) => write({ at: Date.now() * 1000, what, control, value })
ipcMain.on('log', (_, row) => write(row))
app.on('browser-window-focus', () => log('front')); app.on('browser-window-blur', () => log('front lost'))
app.setPath('userData', path.join(path.dirname(file), `${name}-profile`))
app.whenReady().then(() => {
  const bar = [{ label: 'Actions', submenu: [{ label: 'Refresh', accelerator: 'CmdOrCtrl+R', click: () => log('menu', 'Actions > Refresh') }] }]
  Menu.setApplicationMenu(Menu.buildFromTemplate(process.platform === 'darwin' ? [{ role: 'appMenu' }, ...bar] : bar))
  const window = new BrowserWindow({ x: 80, y: 80, width: 480, height: 640, show: false, webPreferences: { preload: path.join(__dirname, 'preload.js') } })
  window.loadFile(path.join(__dirname, '../web/page.html')); window.showInactive()
})
app.on('window-all-closed', () => app.quit())
