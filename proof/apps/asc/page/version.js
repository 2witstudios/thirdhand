'use strict'
// One version: its screenshots, texts, build and contact.

const SLOT = { IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE: 'iPhone 6.9"', IPAD_13_PROFILE: 'iPad 13"', MAC_PROFILE: 'Mac' }
let language = null

function versionPage(about, which) {
  const v = about.versions.find(v => v.id === which) ?? about.versions.findLast(v => v.editable) ?? about.versions.at(-1)
  const words = v.languages.find(l => l.locale === language) ?? v.languages.find(l => l.locale === about.app.primaryLocale) ?? v.languages[0]
  const made = changes()
  const readonly = !v.editable
  const text = (label, name, more = {}) =>
    field(label, name, words[name], { ...more, readonly, change: value => made.set('appStoreVersionLocalizations', words.id, name, value) })
  const contact = (label, name, more = {}) =>
    field(label, name, v.contact?.[name], { ...more, readonly, change: value => made.set('appStoreReviewDetails', v.contact?.id ?? '', name, value, { version: v.id }) })
  const pick = menu('Language', v.languages.map(l => [l.locale, l.locale]), words.locale, l => {
    if (unsaved) return dialog('Save first', h('p', {}, 'Save this language before you go to another one.'), [['Close', () => true]])
    language = l
    route()
  })
  const add = v.editable && h('button', { type: 'button', onclick: async e => {
    if (unsaved) return showErrors(document.querySelector('main'), [{ field: '', text: 'Save your changes first' }])
    e.target.disabled = true
    const { errors } = await ask('add-for-review', { version: v.id })
    e.target.disabled = false
    if (errors) return dialog('Unable to Add for Review', h('div', {}, h('p', {}, 'These items are needed first:'), h('ul', {}, errors.map(x => h('li', {}, x.text)))), [['Close', () => true]])
    go(`/apps/${about.app.id}/review`)
  } }, 'Add for Review')
  const release = about.may && v.appVersionState === 'PENDING_DEVELOPER_RELEASE' && h('button', { type: 'button', class: 'main', onclick: () => dialog(`Release version ${v.versionString}?`, h('p', {}, 'It will be available on the App Store within 24 hours.'),
    [cancel, ['Release', async box => {
      const { errors } = await ask('release', { version: v.id })
      if (errors) { showErrors(box, errors); return false }
      setTimeout(route)
      return true
    }, true]]) }, 'Release This Version')
  return h('div', {}, heading(`${platform(v.platform)} App Version ${v.versionString}`, v.editable && made.save, pick, add, release),
    h('p', { role: 'status' }, state(v.appVersionState)),
    v.appVersionState === 'REJECTED' && h('p', { class: 'warning' }, h('a', { href: `/apps/${about.app.id}/review` }, 'There are unresolved issues with this version')),
    h('section', { 'aria-label': 'Previews and Screenshots' }, h('h2', {}, 'Previews and Screenshots'), screenshots(v, words)),
    h('section', { 'aria-label': 'Texts' },
      text('Promotional Text', 'promotionalText', { rows: 2, max: 170 }), text('Description', 'description', { rows: 7, max: 4000 }),
      about.versions.length > 1 && text('What’s New in This Version', 'whatsNew', { rows: 4, max: 4000 }),
      text('Keywords', 'keywords'), text('Support URL', 'supportUrl', { type: 'url' }), text('Marketing URL (Optional)', 'marketingUrl', { type: 'url' })),
    h('section', { 'aria-label': 'Build' }, h('h2', {}, 'Build'), build(about, v)),
    h('section', { 'aria-label': 'General Information' }, h('h2', {}, 'General Information'),
      field('Copyright', 'copyright', v.copyright, { readonly, change: value => made.set('appStoreVersions', v.id, 'copyright', value) })),
    h('section', { 'aria-label': 'App Review Information' }, h('h2', {}, 'App Review Information'),
      contact('First name', 'contactFirstName'), contact('Last name', 'contactLastName'), contact('Phone number', 'contactPhone', { type: 'tel' }),
      contact('Email', 'contactEmail', { type: 'email' }), contact('Notes', 'notes', { rows: 4 })))
}

/** Comes after the rest of the page. One tab for each size. */
function screenshots(v, words) {
  const place = h('div', {}, loading())
  let slot = null
  const load = async (errors = []) => {
    const slots = await get(`pictures/${words.id}`)
    if (!slots) return
    const mine = slots.filter(s => (v.platform === 'MAC_OS') === (s.slot === 'MAC_PROFILE'))
    const now = mine.find(s => s.slot === slot) ?? mine[0]
    slot = now.slot
    const drop = v.editable && well(`${SLOT[slot]} screenshots`, 'image/png,image/jpeg', true, file => sendFile('picture', file, { language: words.id, slot }))
    drop?.listen?.(load)
    place.replaceChildren(
      h('div', { role: 'tablist', 'aria-label': 'Sizes' }, mine.map(s => h('button', { type: 'button', role: 'tab', 'aria-selected': String(s === now), onclick: () => { slot = s.slot; load() } }, `${SLOT[s.slot]} (${s.pictures.length})`))),
      h('p', {}, `${now.pictures.length} of 10 screenshots. ${now.width} × ${now.height} or ${now.height} × ${now.width} pixels.`), alertPlace(),
      h('ol', { 'aria-label': `${SLOT[slot]}, in order` }, now.pictures.map(p => h('li', {}, p.name, ' ',
        v.editable && h('button', { type: 'button', 'aria-label': `Delete ${p.name}`, onclick: async () => load((await ask('remove-picture', { id: p.id })).errors) }, '–')))),
      drop ? drop.place : '')
    showErrors(place, errors ?? [])
    log('loaded', `${SLOT[slot]} screenshots`, now.pictures.map(p => p.name))
  }
  load()
  return place
}

function build(about, v) {
  const b = v.build
  const change = async id => {
    const { errors } = await ask('build', { version: v.id, build: id })
    if (errors) { showErrors(document.querySelector('main'), errors); return false }
    setTimeout(route)
    return true
  }
  const needs = b && b.usesNonExemptEncryption === null && !b.document
  if (b) return h('div', {}, h('p', {}, `Build ${b.version}`, ' ', v.editable && h('button', { type: 'button', 'aria-label': `Remove build ${b.version}`, onclick: () => change('') }, '–')),
    b.document && h('p', {}, `Encryption document: ${b.document}. Apple is looking at it.`),
    needs && h('p', { class: 'warning' }, 'Missing Compliance ', h('button', { type: 'button', onclick: () => encryption(about, b) }, 'Manage')))
  if (!v.editable) return h('p', {}, 'No build')
  if (!v.builds.length) return h('p', {}, 'Upload a build with Xcode or the API. It appears here once it is processed.')
  return h('button', { type: 'button', 'aria-label': 'Add Build', onclick: () => {
    let chosen = null
    const row = x => h('label', {}, h('input', { type: 'radio', name: 'build', disabled: x.processingState !== 'VALID', onchange: () => { chosen = x.id } }),
      ` ${x.version} (${x.processingState === 'VALID' ? 'ready' : 'processing'})`)
    dialog('Add Build', h('fieldset', {}, h('legend', {}, 'Builds'), v.builds.map(row)), [cancel, ['Done', async box => {
      if (!chosen) { showErrors(box, [{ field: '', text: 'Choose a build' }]); return false }
      return change(chosen)
    }, true]])
  } }, '+ Build')
}

/** The export questions: the second depends on the first, and some answers need a document. */
function encryption(about, b) {
  const said = { build: b.id }
  const radio = (name, value, text) => h('label', {}, h('input', { type: 'radio', name, onchange: () => { said[name] = value } }), ` ${text}`)
  const france = h('fieldset', { hidden: true }, h('legend', {}, 'Will your app be available on the App Store in France?'), radio('france', true, 'Yes'), radio('france', false, 'No'), wrong('france'))
  const first = h('fieldset', {}, h('legend', {}, 'What type of encryption algorithms does your app use?'), about.questions.encryption.map(([value, text]) => radio('uses', value, text)), wrong('uses'))
  const save = async box => {
    const { done, errors } = await ask('encryption', said)
    if (errors) { showErrors(box, errors); return false }
    if (done.next !== 'document') { setTimeout(route); return true }
    const drop = well('Encryption document', 'application/pdf', false, file => sendFile('document', file, { build: b.id }))
    drop.listen(errors => { if (errors.length) return showErrors(box, errors); shownDialog.close(); route() })
    showErrors(box, [])
    first.replaceWith(h('p', {}, 'Apple needs a document about this encryption. The person has to provide it.'))
    france.replaceWith(drop.place)
    shownDialog.foot([['Cancel', () => true]])
    return false
  }
  const next = async box => {
    if (!said.uses) { showErrors(box, [{ field: 'uses', text: 'Choose an answer' }]); return false }
    if (said.uses === 'none') return save(box)
    first.hidden = true
    france.hidden = false
    showErrors(box, [])
    shownDialog.foot([cancel, ['Save', save, true]])
    return false
  }
  const shownDialog = dialog('App Encryption', h('div', {}, first, france), [cancel, ['Next', next, true]])
}
