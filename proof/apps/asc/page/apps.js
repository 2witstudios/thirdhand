'use strict'
// The list of apps, a new app, and the sidebar of one.

const STATES = {
  PREPARE_FOR_SUBMISSION: 'Prepare for Submission', READY_FOR_REVIEW: 'Ready for Review', WAITING_FOR_REVIEW: 'Waiting for Review', IN_REVIEW: 'In Review',
  REJECTED: 'Rejected', METADATA_REJECTED: 'Metadata Rejected', ACCEPTED: 'Accepted', APPROVED: 'Approved', DEVELOPER_REJECTED: 'Developer Rejected', PENDING_DEVELOPER_RELEASE: 'Pending Developer Release', READY_FOR_DISTRIBUTION: 'Ready for Distribution', REPLACED_WITH_NEW_VERSION: 'Replaced with New Version',
  UNRESOLVED_ISSUES: 'Unresolved Issues', COMPLETE: 'Completed',
}
const state = s => STATES[s] ?? s
const platform = p => ({ IOS: 'iOS', MAC_OS: 'macOS', TV_OS: 'tvOS', VISION_OS: 'visionOS' })[p] ?? p

function appsPage(about) {
  return h('div', {},
    h('div', { class: 'top' }, h('h1', {}, 'Apps'), about.may && menu('Add', [['app', 'New App'], ['bundle', 'New App Bundle']], null, what =>
      what === 'app' ? newApp(about) : dialog('New App Bundle', h('p', {}, 'This practice copy has no app bundles.'), [['Close', () => true]]))),
    h('ul', { 'aria-label': 'Apps' }, about.apps.map(a => {
      const last = a.versions.at(-1)
      return h('li', {}, h('a', { href: `/apps/${a.id}` }, a.name), ` ${a.bundle} · ${platform(last.platform)} ${last.versionString} ${state(last.appVersionState)}`)
    })))
}

function newApp(about) {
  const said = { platforms: [], language: '', access: '', people: [] }
  const toggle = (list, value, on) => { const i = list.indexOf(value); if (on && i < 0) list.push(value); if (!on && i >= 0) list.splice(i, 1) }
  const people = h('fieldset', { hidden: true }, h('legend', {}, 'Users'), about.people.map(p =>
    h('label', {}, h('input', { type: 'checkbox', onchange: e => toggle(said.people, p, e.target.checked) }), ` ${p}`)))
  const access = (value, text) => h('label', {}, h('input', { type: 'radio', name: 'access', onchange: () => { said.access = value; people.hidden = value !== 'limited' } }), ` ${text}`)
  const inside = h('form', { onsubmit: e => e.preventDefault() },
    h('fieldset', {}, h('legend', {}, 'Platforms'), about.platforms.map(([p, name]) =>
      h('label', {}, h('input', { type: 'checkbox', onchange: e => toggle(said.platforms, p, e.target.checked) }), ` ${name}`)), wrong('platforms')),
    field('Name', 'name', '', { max: 30, change: v => { said.name = v } }),
    h('div', { class: 'field' }, h('span', {}, 'Primary Language'), longList('Primary Language', about.languages, l => { said.language = l }), wrong('language')),
    h('label', { class: 'field' }, h('span', {}, 'Bundle ID'), h('select', { onchange: e => { said.bundle = e.target.value } },
      h('option', { value: '' }, 'Choose'), about.bundles.map(b => h('option', { value: b }, b)))), wrong('bundle'),
    field('SKU', 'sku', '', { change: v => { said.sku = v } }),
    h('fieldset', {}, h('legend', {}, 'User Access'), access('limited', 'Limited Access'), access('full', 'Full Access'), wrong('access')), people)
  dialog('New App', inside, [cancel, ['Create', async box => {
    const { done, errors } = await ask('new-app', said)
    if (errors) { showErrors(box, errors); return false }
    setTimeout(() => go(`/apps/${done.id}`))
    return true
  }, true]])
}

function sidebar(about, where, which) {
  const link = (path, text, current) => h('a', { href: `/apps/${about.app.id}/${path}`, 'aria-current': current ? 'page' : null }, text)
  const first = about.versions.findLast(v => v.editable) ?? about.versions.at(-1)
  return h('nav', { 'aria-label': about.app.name }, h('strong', {}, about.app.name),
    about.versions.filter(v => v.appVersionState !== 'REPLACED_WITH_NEW_VERSION').map(v =>
      link(`version/${v.id}`, `${platform(v.platform)} ${v.versionString} ${state(v.appVersionState)}`, where === 'version' && v.id === (which ?? first.id))),
    h('h2', {}, 'General'), link('info', 'App Information', where === 'info'), link('review', 'App Review', where === 'review'),
    h('h2', {}, 'Trust & Safety'), link('privacy', 'App Privacy', where === 'privacy'), link('compliance', 'App Compliance', where === 'compliance'))
}

/** The top of a page: its name, and Save for everything that was changed on it. */
function heading(title, save, ...more) {
  const button = save && h('button', { type: 'button', class: 'main save', disabled: true, onclick: async () => {
    button.textContent = 'Saving…'
    const errors = await save()
    button.textContent = 'Save'
    showErrors(document.querySelector('main'), errors ?? [])
    if (!errors) { setUnsaved(false); await route() }
  } }, 'Save')
  return [h('div', { class: 'top' }, h('h1', {}, title), more, button), alertPlace()]
}

/** Collects what is changed on a page, by the thing it belongs to. */
function changes() {
  const all = new Map()
  return {
    set: (kind, id, name, value, more = {}) => {
      const key = kind + id
      if (!all.has(key)) all.set(key, { kind, id, values: {}, ...more })
      all.get(key).values[name] = value
      setUnsaved(true)
    },
    save: async () => (await ask('texts', { changes: [...all.values()] })).errors,
  }
}
