'use strict'
// What all pages use: the log, requests, and controls that the page draws itself.

const now = () => Math.round((performance.timeOrigin + performance.now()) * 1000)
/** When a control was used last. A request names it, so that the record says what caused it without comparing clocks. */
let used = 0
/** Set while the person of a test does something here: that is no agent's doing. */
let person = false
const log = (what, control = '', value = null) => {
  // Never twice the same, since it is how a request names what caused it.
  const at = Math.max(now(), used + 1)
  if (['pressed', 'changed', 'selected'].includes(what)) used = at
  void fetch('/log', { method: 'POST', body: JSON.stringify({ at, what, control, value, person }), keepalive: true }).catch(() => {})
}

/** An element. `on…` are listeners, null and false are left out. */
function h(tag, about = {}, ...inside) {
  const e = document.createElement(tag)
  for (const [name, value] of Object.entries(about)) {
    if (value === null || value === undefined || value === false) continue
    if (name.startsWith('on')) e.addEventListener(name.slice(2), value)
    else if (name === 'value' || name === 'checked' || name === 'disabled') e[name] = value
    else e.setAttribute(name, value === true ? '' : value)
  }
  e.append(...inside.flat(9).filter(i => i !== null && i !== undefined && i !== false))
  return e
}

/** What a person would call a control. */
function nameOf(e) {
  const label = e.getAttribute('aria-label') ?? e.labels?.[0]?.querySelector('span')?.textContent ?? e.labels?.[0]?.textContent
  return (label ?? e.textContent).trim().slice(0, 80)
}

for (const kind of ['keydown', 'mousedown', 'mouseup', 'wheel']) addEventListener(kind, e =>
  log(kind === 'keydown' ? 'key' : kind === 'wheel' ? 'scroll' : 'mouse', '', e.key ?? { kind, x: e.clientX, y: e.clientY, trusted: e.isTrusted }), { capture: true, passive: true })
addEventListener('click', e => {
  const on = e.target.closest?.('button, a, [role=option], [role^=menuitem], [role=tab]')
  if (on) log('pressed', nameOf(on))
}, true)
addEventListener('input', e => {
  const t = e.target
  log('changed', nameOf(t), t.type === 'checkbox' || t.type === 'radio' ? t.checked : t.type === 'file' ? [...t.files].map(f => f.name) : t.value)
}, true)
// A mistake in these scripts is ours, and must not look like a slow page.
addEventListener('error', e => log('broken', e.filename ?? '', e.message))
addEventListener('unhandledrejection', e => log('broken', '', String(e.reason?.stack ?? e.reason)))
addEventListener('focus', () => log('front'))
addEventListener('blur', () => log('front lost'))

/** Reads something the site shows. Null when signed out: the page for that is up already. */
async function get(path) {
  const r = await fetch('/at/' + path)
  if (r.status === 401) { signedOut(); return null }
  return r.ok ? r.json() : { gone: true }
}

/** Asks for a change. Returns what came of it, or the errors. */
async function ask(action, said, address = '/do/' + action, body = JSON.stringify(said)) {
  const r = await fetch(`${address}${address.includes('?') ? '&' : '?'}by=${person ? 'person' : used}`, { method: 'POST', body })
  if (r.status === 401) { signedOut(); return { errors: [] } }
  const answer = await r.json()
  return r.ok ? { done: answer } : { errors: answer?.errors ?? [{ field: '', text: 'Something went wrong. Try again' }] }
}
const sendFile = (what, file, more) =>
  ask('', null, `/file/${what}?` + Object.entries({ ...more, name: file.name }).map(([n, v]) => `${n}=${encodeURIComponent(v)}`).join('&'), file)

/** Shows errors at their fields. What has no field goes to the alert of the same place. */
function showErrors(root, errors) {
  for (const e of root.querySelectorAll('.wrong')) e.textContent = ''
  const rest = []
  for (const { field, text } of errors) {
    const place = field && [...root.querySelectorAll('.wrong')].find(e => e.dataset.for === field)
    if (place) place.textContent = text
    else rest.push(text)
  }
  const alert = root.querySelector('[role=alert]')
  alert.replaceChildren(...(rest.length > 1 ? [h('ul', {}, rest.map(t => h('li', {}, t)))] : rest))
  if (errors.length) (root.querySelector('.wrong:not(:empty)') ?? alert).scrollIntoView({ block: 'center' })
}
const alertPlace = () => h('div', { role: 'alert' })
const wrong = field => h('small', { class: 'wrong', 'data-for': field })

/** A labelled text field, or a larger one with `rows`. */
function field(label, name, value, { rows, max, change, type = 'text', readonly } = {}) {
  const left = h('small')
  const count = e => { if (max) left.textContent = `${max - [...e.value].length} characters left` }
  const box = h(rows ? 'textarea' : 'input', { value: value ?? '', name, rows, type: rows ? null : type, readonly, autocomplete: 'off',
    oninput: e => { count(e.target); change?.(e.target.value) } })
  count(box)
  return h('div', {}, h('label', { class: 'field' }, h('span', {}, label), box), max ? left : null, wrong(name))
}

/** A dialog over the page. `buttons` are [text, action, main?]; an action that returns true closes it. */
function dialog(title, inside, buttons) {
  const heading = h('h2', { id: 'dialog-title' }, title)
  const box = h('dialog', { 'aria-labelledby': 'dialog-title' }, heading, alertPlace(), inside, h('div', { class: 'foot' }))
  const close = () => { box.close(); box.remove() }
  const foot = all => box.querySelector('.foot').replaceChildren(...all.map(([text, act, main]) =>
    h('button', { type: 'button', class: main ? 'main' : null, onclick: async e => {
      e.target.disabled = true
      if (await act(box) === true) close()
      e.target.disabled = false
    } }, text)))
  foot(buttons)
  box.addEventListener('cancel', () => { log('cancelled', title); setTimeout(() => box.remove()) })
  document.body.append(box)
  box.showModal()
  log('dialog', title)
  return { box, close, foot, title: text => { heading.textContent = text } }
}
const cancel = ['Cancel', () => true]

/** A menu the page draws itself, with keys. `items` are [value, text]. */
function menu(label, items, current, pick) {
  const list = h('div', { role: 'menu', hidden: true, 'aria-label': label }, items.map(([value, text]) =>
    h('div', { role: 'menuitemradio', tabindex: -1, 'aria-checked': String(value === current), onclick: () => { show(false); pick(value) } }, text)))
  const button = h('button', { type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', 'aria-label': label + (current ? `: ${items.find(i => i[0] === current)?.[1]}` : ''),
    onclick: () => show(list.hidden) }, current ? `${items.find(i => i[0] === current)?.[1]} ▾` : label)
  const show = open => {
    list.hidden = !open
    button.setAttribute('aria-expanded', String(open))
    if (open) list.firstElementChild?.focus()
  }
  return h('div', { class: 'menu', onkeydown: e => {
    const at = [...list.children].indexOf(document.activeElement)
    if (e.key === 'Escape') { show(false); button.focus() }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { list.children[at + (e.key === 'ArrowDown' ? 1 : -1)]?.focus(); e.preventDefault() }
    if (e.key === 'Enter' && at >= 0) { list.children[at].click(); e.preventDefault() }
  }, onfocusout: e => { if (!e.currentTarget.contains(e.relatedTarget)) show(false) } }, button, list)
}

/** A long list the page draws itself: only the rows in view exist. */
function longList(label, items, pick) {
  const ROW = 24
  let chosen = -1
  const rows = h('div', { style: `height:${items.length * ROW}px` })
  const box = h('div', { role: 'listbox', tabindex: 0, 'aria-label': label }, rows)
  const draw = () => {
    const from = Math.max(0, Math.floor(box.scrollTop / ROW) - 1)
    rows.replaceChildren(...items.slice(from, from + 9).map((text, i) => h('div', { role: 'option', style: `top:${(from + i) * ROW}px`,
      'aria-selected': String(from + i === chosen), 'aria-posinset': from + i + 1, 'aria-setsize': items.length, onclick: () => choose(from + i) }, text)))
  }
  const choose = n => {
    if (n < 0 || n >= items.length) return
    chosen = n
    if (n * ROW < box.scrollTop) box.scrollTop = n * ROW
    if ((n + 1) * ROW > box.scrollTop + box.clientHeight) box.scrollTop = (n + 1) * ROW - box.clientHeight
    log('selected', label, items[n])
    pick(items[n])
    draw()
  }
  box.addEventListener('scroll', draw)
  box.addEventListener('keydown', e => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]
    if (step) { choose(chosen + step); e.preventDefault() }
  })
  draw()
  return box
}

/** A place for files: a button that opens the system's file window, and a well to drop them on. In order, one by one. */
function well(label, accept, many, send) {
  const status = h('p', { role: 'status' })
  const take = async files => {
    log('attached', label, files.map(f => f.name))
    const errors = []
    for (const [n, file] of files.entries()) {
      status.textContent = `Uploading ${n + 1} of ${files.length}: ${file.name}`
      errors.push(...((await send(file)).errors ?? []))
    }
    status.textContent = ''
    return errors
  }
  const input = h('input', { type: 'file', accept, multiple: many, 'aria-label': label })
  const place = h('div', { class: 'well', role: 'group', 'aria-label': label }, h('p', {}, many ? 'Drag files here, or choose them.' : 'Drag a file here, or choose it.'), input, status)
  return { place, busy: () => status.textContent !== '', listen: after => {
    input.addEventListener('change', async () => { const all = [...input.files]; if (all.length) after(await take(all)); input.value = '' })
    place.addEventListener('dragover', e => { e.preventDefault(); place.classList.add('over') })
    place.addEventListener('dragleave', () => place.classList.remove('over'))
    place.addEventListener('drop', async e => { e.preventDefault(); place.classList.remove('over'); after(await take([...e.dataTransfer.files])) })
  } }
}

// Where we are, and going elsewhere.

let shown = 0
let unsaved = false
const setUnsaved = is => { unsaved = is; for (const b of document.querySelectorAll('button.save')) b.disabled = !is }
const page = (...inside) => document.getElementById('page').replaceChildren(...inside.filter(Boolean))
const loading = () => h('p', { role: 'status', 'aria-busy': 'true' }, 'Loading…')

function go(path, asked = false) {
  if (unsaved && !asked) {
    dialog('Leave without saving?', h('p', {}, 'Your changes on this page will be lost.'), [['Stay', () => true], ['Leave', () => { setUnsaved(false); setTimeout(() => go(path)); return true }, true]])
    return
  }
  unsaved = false
  if (path !== location.pathname) history.pushState(null, '', path)
  route()
}

async function route() {
  const mine = ++shown
  page(h('main', {}, loading()))
  const [, area, id, where, which] = location.pathname.split('/')
  const own = ACCOUNT[area]
  const about = await get(own ? 'account' : id ? `app/${id}` : 'apps')
  if (!about || mine !== shown) return
  if (about.gone) return page(h('main', {}, h('h1', {}, 'Page not found')))
  const draw = own ?? (!id ? appsPage : { version: versionPage, info: infoPage, privacy: privacyPage, compliance: compliancePage, review: reviewPage }[where ?? 'version'])
  page(id ? sidebar(about, where ?? 'version', which) : null, h('main', {}, banner(about), draw ? draw(about, which) : h('h1', {}, 'Page not found')))
  document.title = `${id ? about.app.name : 'Apps'} – Practice copy`
  // Once it is drawn. A page that nobody sees isn't drawn, and is ready all the same.
  const ready = () => log('ready', location.pathname)
  if (document.hidden) ready()
  else requestAnimationFrame(ready)
}

const banner = about => [about.may === false && h('div', { class: 'warning', role: 'status' }, 'Your role can see this and not change it.'), about.agreement &&
  h('div', { class: 'warning', role: 'status' }, 'The agreement has been updated. The Account Holder has to accept it in Business. Until then you can’t add or submit apps.')]

/** Signing in is the person's. When they have, the work goes on at the same page. */
function signedOut() {
  const mine = ++shown
  setUnsaved(false)
  for (const d of document.querySelectorAll('dialog')) d.remove()
  page(h('main', {}, h('h1', {}, 'Signed out'), h('p', {}, 'Your session has ended. On the real site the person signs in here. This copy never asks for a password.')))
  log('signed out')
  const look = async () => {
    if (mine !== shown) return
    const r = await fetch('/at/apps').catch(() => null)
    if (r?.ok) route()
    else setTimeout(look, 1000)
  }
  setTimeout(look, 1000)
}

function start() {
  addEventListener('popstate', () => { unsaved = false; route() })
  addEventListener('beforeunload', e => { if (unsaved) e.preventDefault() })
  addEventListener('click', e => {
    const a = e.target.closest?.('a[href^="/"]')
    if (a && !e.metaKey && !e.ctrlKey && !e.shiftKey) { e.preventDefault(); go(a.getAttribute('href')) }
  })
  route()
}
