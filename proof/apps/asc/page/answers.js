'use strict'
// App information, the age questions and the privacy answers.

/** `sharedLocation` as a person would read it. */
const plainName = name => name.replace(/([A-Z])/g, ' $1').replace(/^./, c => c.toUpperCase())

function infoPage(about) {
  const made = changes()
  const { info, app } = about
  const readonly = !info.editable
  const rights = app.contentRightsDeclaration
  let category = info.category
  let changedCategory = false
  const save = async () => {
    const errors = changedCategory ? (await ask('category', { info: info.id, category })).errors : null
    return errors ?? made.save()
  }
  return h('div', {}, heading('App Information', save),
    readonly && h('p', { class: 'warning' }, 'Create a new version to change the name, category and age rating.'),
    info.names.map(n => h('section', { 'aria-label': n.locale }, h('h2', {}, n.locale),
      field(`Name (${n.locale})`, 'name', n.name, { max: 30, readonly, change: v => made.set('appInfoLocalizations', n.id, 'name', v) }),
      field(`Subtitle (${n.locale})`, 'subtitle', n.subtitle, { max: 30, readonly, change: v => made.set('appInfoLocalizations', n.id, 'subtitle', v) }))),
    h('section', { 'aria-label': 'General Information' }, h('h2', {}, 'General Information'),
      h('p', {}, `Bundle ID ${app.bundleId} · SKU ${app.sku} · Primary Language ${app.primaryLocale}`),
      h('label', { class: 'field' }, h('span', {}, 'Primary Category'), h('select', { disabled: readonly, onchange: e => { category = e.target.value; changedCategory = true; setUnsaved(true) } },
        h('option', { value: '' }, 'Choose'), info.categories.map(c => h('option', { value: c, selected: c === info.category }, plainName(c.toLowerCase()))))), wrong('category')),
    h('section', { 'aria-label': 'Content Rights' }, h('h2', {}, 'Content Rights'),
      h('p', {}, rights === 'USES_THIRD_PARTY_CONTENT' ? 'This app contains, shows or accesses third-party content, and has the rights to it.' : rights ? 'This app doesn’t contain, show or access third-party content.' : 'Not set up'),
      h('button', { type: 'button', onclick: () => contentRights(app) }, rights ? 'Edit Content Rights' : 'Set Up Content Rights Information')),
    h('section', { 'aria-label': 'Age Ratings' }, h('h2', {}, 'Age Ratings'),
      h('button', { type: 'button', disabled: readonly, onclick: () => ageRating(about) }, 'Set Up Age Ratings')))
}

function contentRights(app) {
  let answer = null
  const radio = (value, text) => h('label', {}, h('input', { type: 'radio', name: 'rights', onchange: () => { answer = value } }), ` ${text}`)
  dialog('Content Rights', h('fieldset', {}, h('legend', {}, 'Does your app contain, show, or access third-party content?'),
    radio('USES_THIRD_PARTY_CONTENT', 'Yes, and I have the necessary rights'), radio('DOES_NOT_USE_THIRD_PARTY_CONTENT', 'No')), [cancel, ['Done', async box => {
    if (!answer) { showErrors(box, [{ field: '', text: 'Choose an answer' }]); return false }
    const { errors } = await ask('texts', { changes: [{ kind: 'apps', id: app.id, values: { contentRightsDeclaration: answer } }] })
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }, true]])
}

/** The questions over several steps. Nothing is saved before the last, which shows all answers. */
function ageRating(about) {
  const all = about.questions.age
  const old = about.info.age ?? {}
  const answers = Object.fromEntries(all.filter(([n]) => old[n] !== null && old[n] !== undefined).map(([n]) => [n, old[n]]))
  const steps = [all.filter(q => !q[1]), all.filter(q => q[1]).slice(0, 7), all.filter(q => q[1]).slice(7)]
  const place = h('div', {})
  const question = ([name, often]) => h('fieldset', {}, h('legend', {}, plainName(name)),
    (often ? [['NONE', 'None'], ['INFREQUENT', 'Infrequent'], ['FREQUENT', 'Frequent']] : [[true, 'Yes'], [false, 'No']]).map(([value, text]) =>
      h('label', {}, h('input', { type: 'radio', name, 'aria-label': `${plainName(name)}: ${text}`, checked: answers[name] === value, onchange: () => { answers[name] = value } }), ` ${text}`)), wrong(name))
  const step = n => {
    shownDialog.title(n < 3 ? `Age Ratings: step ${n + 1} of 4` : 'Age Ratings: check your answers')
    place.replaceChildren(...(n < 3 ? steps[n].map(question) : [h('ul', { 'aria-label': 'Your answers' }, all.map(([q]) => h('li', {}, `${plainName(q)}: ${({ true: 'Yes', false: 'No', NONE: 'None', INFREQUENT: 'Infrequent', FREQUENT: 'Frequent' })[answers[q]]}`)))]))
    shownDialog.box.scrollTop = 0
    shownDialog.foot([cancel, n > 0 && ['Back', () => { step(n - 1); return false }], n < 3 ? ['Next', box => {
      const open = steps[n].filter(([q]) => answers[q] === undefined)
      showErrors(box, open.map(([q]) => ({ field: q, text: 'Answer this question' })))
      if (!open.length) step(n + 1)
      return false
    }, true] : ['Save', async box => {
      const { errors } = await ask('age', { id: old.id, answers })
      if (errors) { showErrors(box, errors); return false }
      setTimeout(route)
      return true
    }, true]].filter(Boolean))
  }
  const shownDialog = dialog('Age Ratings', place, [])
  step(0)
}

function privacyPage(about) {
  const p = about.privacy
  const made = changes()
  const types = Object.entries(p.types)
  const same = JSON.stringify(p.published) === JSON.stringify({ collects: p.collects, types: p.types })
  const publish = () => dialog('Publish your answers?', h('p', {}, 'You confirm that your answers are accurate, follow the guidelines and the law, and that you will update them when your practices change.'),
    [cancel, ['Publish', async box => {
      const { errors } = await ask('privacy-publish', { app: about.app.id })
      if (errors) { showErrors(box, errors); return false }
      setTimeout(route)
      return true
    }, true]])
  return h('div', {}, heading('App Privacy', made.save, about.may && p.collects !== null && h('button', { type: 'button', disabled: same, onclick: publish }, 'Publish')),
    h('p', { role: 'status' }, p.published ? (same ? 'Your answers are published.' : 'You have changes that aren’t published.') : 'Your answers aren’t published yet.'),
    h('section', { 'aria-label': 'Privacy Policy' }, h('h2', {}, 'Privacy Policy'), about.info.names.map(n =>
      field(`Privacy Policy URL (${n.locale})`, 'privacyPolicyUrl', n.privacyPolicyUrl, { type: 'url', readonly: !about.info.editable, change: v => made.set('appInfoLocalizations', n.id, 'privacyPolicyUrl', v) }))),
    h('section', { 'aria-label': 'Data Types' }, h('h2', {}, 'Data Types'),
      p.collects === null ? about.may && h('button', { type: 'button', class: 'main', onclick: () => collects(about) }, 'Get Started')
        : [h('p', {}, p.collects ? 'Data is collected from this app.' : 'Data Not Collected'), about.may && h('button', { type: 'button', 'aria-label': 'Edit Data Types', onclick: () => collects(about) }, 'Edit')],
      types.map(([name, a]) => h('div', {}, h('button', { type: 'button', disabled: !about.may, onclick: () => oneType(about, name, a) }, a ? `Edit ${name}` : `Set Up ${name}`),
        a ? ` ${a.purposes.join(', ')}. ${a.linked ? 'Linked' : 'Not linked'} to the user. ${a.tracking ? 'Used' : 'Not used'} for tracking.` : ''))), p.collects !== null && preview(about))
}

/** What the store will show. It groups the types and leaves out what each is used for, so it doesn't prove the answers. */
function preview(about) {
  const all = Object.entries(about.privacy.types).filter(([, a]) => a)
  const card = (title, fits) => {
    const groups = about.questions.data.filter(([, types]) => all.some(([name, a]) => types.includes(name) && fits(a))).map(([group]) => group)
    return groups.length > 0 && h('article', { class: 'message', 'aria-label': title }, h('strong', {}, title), h('p', {}, groups.join(', ')))
  }
  return h('section', { 'aria-label': 'Product Page Preview' }, h('h2', {}, 'Product Page Preview'), all.length || about.privacy.collects ? [
    card('Data Used to Track You', a => a.tracking), card('Data Linked to You', a => a.linked), card('Data Not Linked to You', a => !a.linked)]
    : h('p', {}, 'The developer does not collect any data from this app.'))
}

/** What the person states for the account, not the agent: only an Admin or the Account Holder can. */
function compliancePage(about) {
  const said = { app: about.app.id }
  const set = () => dialog('Regulated Medical Device', h('fieldset', {}, h('legend', {}, 'Is this app a regulated medical device in any region?'),
    [[true, 'Yes'], [false, 'No']].map(([value, text]) => h('label', {}, h('input', { type: 'radio', name: 'medical', onchange: () => { said.medical = value } }), ` ${text}`)), wrong('medical')), [cancel, ['Save', async box => {
    const { errors } = await ask('compliance', said)
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }, true]])
  return h('div', {}, heading('App Compliance'),
    h('section', { 'aria-label': 'Regulated Medical Device' }, h('h2', {}, 'Regulated Medical Device'),
      h('p', {}, about.compliance === null ? 'Not set up' : about.compliance ? 'This app is a regulated medical device.' : 'This app isn’t a regulated medical device.'),
      about.mayComply ? h('button', { type: 'button', onclick: set }, about.compliance === null ? 'Set Up Medical Device Status' : 'Edit Medical Device Status') : h('p', {}, 'Only the Account Holder or an Admin can set this up.')),
    h('section', { 'aria-label': 'Digital Services Act' }, h('h2', {}, 'Digital Services Act'), h('p', {}, 'The Account Holder or an Admin states in Business whether you are a trader.')))
}

function collects(about) {
  const said = { app: about.app.id, types: Object.keys(about.privacy.types) }
  const first = h('fieldset', {}, h('legend', {}, 'Do you or your third-party partners collect data from this app?'),
    [[true, 'Yes, we collect data from this app'], [false, 'No, we do not collect data from this app']].map(([value, text]) =>
      h('label', {}, h('input', { type: 'radio', name: 'collects', onchange: () => {
        said.collects = value
        shownDialog.foot([cancel, [value ? 'Next' : 'Save', save, true]])
      } }), ` ${text}`)), wrong('collects'))
  const kinds = () => h('div', {}, wrong('types'), about.questions.data.map(([group, all]) => h('fieldset', {}, h('legend', {}, group), all.map(t =>
    h('label', {}, h('input', { type: 'checkbox', checked: said.types.includes(t), onchange: e => { said.types = said.types.filter(x => x !== t).concat(e.target.checked ? t : []) } }), ` ${t}`)))))
  const save = async box => {
    const { done, errors } = await ask('privacy-collects', said)
    if (errors) { showErrors(box, errors); return false }
    if (done.next !== 'types') { setTimeout(route); return true }
    first.replaceWith(kinds())
    shownDialog.foot([cancel, ['Save', async box => {
      const { errors } = await ask('privacy-types', said)
      if (errors) { showErrors(box, errors); return false }
      setTimeout(route)
      return true
    }, true]])
    return false
  }
  const shownDialog = dialog('Data Collection', first, [cancel, ['Next', save, true]])
}

function oneType(about, type, old) {
  const said = { app: about.app.id, type, purposes: [...old?.purposes ?? []], linked: old?.linked, tracking: old?.tracking }
  const yes = (name, text) => h('fieldset', {}, h('legend', {}, text), [[true, 'Yes'], [false, 'No']].map(([value, word]) =>
    h('label', {}, h('input', { type: 'radio', name, 'aria-label': `${text} ${word}`, checked: said[name] === value, onchange: () => { said[name] = value } }), ` ${word}`)), wrong(name))
  dialog(type, h('div', {},
    h('fieldset', {}, h('legend', {}, `How is ${type} used?`), about.questions.purposes.map(p =>
      h('label', {}, h('input', { type: 'checkbox', checked: said.purposes.includes(p), onchange: e => { said.purposes = said.purposes.filter(x => x !== p).concat(e.target.checked ? p : []) } }), ` ${p}`)), wrong('purposes')),
    yes('linked', `Is ${type} linked to the user’s identity?`), yes('tracking', `Is ${type} used for tracking?`)), [cancel, ['Save', async box => {
    const { errors } = await ask('privacy-type', said)
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }, true]])
}
