const { app, BrowserWindow } = require("electron");
app.whenReady().then(() => {
  console.log(process.versions.electron, process.versions.chrome);
  const window = new BrowserWindow({ width: 700, height: 500, show: false });
  window.loadURL(process.argv.at(-1));
  window.once("ready-to-show", () => window.showInactive());
});
