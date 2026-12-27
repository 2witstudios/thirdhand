'use strict'
// App Review: what is sent, what came back, and the answer to it.

function reviewPage(about, which) {
  const one = about.submissions.find(s => s.id === which)
  if (one) return submissionPage(about, one)
  const open = about.submissions.filter(s => s.state !== 'COMPLETE')
  const row = s => h('li', {}, `${names(about, s)}: ${state(s.state)} `,
    h('a', { href: `/apps/${about.app.id}/review/${s.id}` }, s.state === 'UNRESOLVED_ISSUES' ? 'Resolve' : 'View'))
  return h('div', {}, heading('App Review'),
    h('section', { 'aria-label': 'In Progress' }, h('h2', {}, 'In Progress'), open.length ? h('ul', {}, open.map(row)) : h('p', {}, 'Nothing is in progress.')),
    h('section', { 'aria-label': 'Completed' }, h('h2', {}, 'Completed'), h('ul', {}, about.submissions.filter(s => s.state === 'COMPLETE').map(row))))
}

const names = (about, s) => s.versions.map(id => about.versions.find(v => v.id === id)).map(v => `${platform(v.platform)} ${v.versionString}`).join(', ') || 'No items'

function submissionPage(about, s) {
  const act = (action, title, text, button) => dialog(title, h('p', {}, text), [cancel, [button, async box => {
    const { errors } = await ask(action, { submission: s.id })
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }, true]])
  const send = { READY_FOR_REVIEW: 'Submit for Review', UNRESOLVED_ISSUES: 'Resubmit to App Review' }[s.state]
  const canRemove = ['READY_FOR_REVIEW', 'WAITING_FOR_REVIEW', 'IN_REVIEW'].includes(s.state)
  return h('div', {}, heading(`Submission: ${names(about, s)}`, null,
    canRemove && h('button', { type: 'button', onclick: () => act('remove-from-review', 'Remove from review?', 'If you submit it again, it waits from the beginning.', 'Remove') }, 'Remove'),
    send && h('button', { type: 'button', class: 'main', onclick: async e => {
      e.target.disabled = true
      const { errors } = await ask('submit', { submission: s.id })
      e.target.disabled = false
      if (errors) showErrors(document.querySelector('main'), errors)
      else route()
    } }, send)),
    h('p', { role: 'status' }, state(s.state)), items(about, s), h('section', { 'aria-label': 'Messages' }, h('h2', {}, 'Messages'), messages(about, s)))
}

/** What is in it. Something rejected is edited and added again, or removed for good. */
function items(about, s) {
  const act = async (action, item) => {
    const { errors } = await ask(action, { submission: s.id, item })
    if (errors) showErrors(document.querySelector('main'), errors)
    else route()
  }
  const row = i => {
    const v = about.versions.find(v => v.id === i.version)
    const name = v ? `${platform(v.platform)} ${v.versionString}` : `In-App Event ${i.name}`
    const open = s.state === 'UNRESOLVED_ISSUES' && i.state === 'REJECTED'
    const marked = s.state === 'UNRESOLVED_ISSUES' && i.state === 'READY_FOR_REVIEW'
    return h('li', { 'aria-label': name }, `${name}: ${state(i.state)} `, marked && h('button', { type: 'button', onclick: () => act('edit-item', i.id) }, 'Edit'),
      open && v && h('a', { href: `/apps/${about.app.id}/version/${v.id}` }, 'Edit'),
      open && h('button', { type: 'button', onclick: () => act('add-for-review', i.id) }, 'Add for Review'),
      open && h('button', { type: 'button', onclick: () => dialog(`Remove ${name}?`, h('p', {}, 'It can’t be added to this submission again.'), [cancel, ['Remove', () => { setTimeout(() => act('remove-item', i.id)); return true }, true]]) }, 'Remove Item'))
  }
  return h('section', { 'aria-label': 'Items' }, h('h2', {}, 'Items'), h('ul', {}, s.items.map(row)))
}

/** The thread comes after the rest. A long message is cut until someone asks for all of it. */
function messages(about, s) {
  const place = h('div', {}, loading())
  const load = async () => {
    const all = await get(`messages/${s.id}`)
    if (!all) return
    const one = m => {
      const long = m.text.length > 300
      const text = h('div', {}, long ? `${m.text.slice(0, 300)}…` : m.text)
      const more = long && h('button', { type: 'button', 'aria-expanded': 'false', onclick: () => { text.textContent = m.text; more.remove(); log('read', 'message', m.id) } }, 'Show More')
      return h('article', { class: 'message', 'aria-label': `Message from ${m.from}` }, h('strong', {}, m.from), text, more, m.files.map(f => h('p', {}, `Attachment: ${f}`)))
    }
    place.replaceChildren(...(all.length ? all.map(one) : [h('p', {}, 'No messages')]),
      about.may && s.state === 'UNRESOLVED_ISSUES' ? h('button', { type: 'button', onclick: () => reply(s, load) }, s.draft ? 'Continue Reply to App Review' : 'Reply to App Review') : '')
    log('loaded', 'messages', all.length)
  }
  load()
  return place
}

function reply(s, after) {
  const said = { submission: s.id, text: s.draft, files: [] }
  const list = h('ul', { 'aria-label': 'Attached' })
  const drop = well('Attach File', null, true, async file => {
    const answer = await sendFile('attachment', file, { submission: s.id })
    if (answer.done) { said.files.push(answer.done.id); list.append(h('li', {}, file.name)) }
    return answer
  })
  const { box } = dialog('Reply to App Review', h('div', {}, field('Reply', 'text', s.draft, { rows: 8, max: 4000, change: v => { said.text = v } }), drop.place, list), [cancel, ['Save Draft', async box => {
    const { errors } = await ask('reply-draft', said)
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }], ['Reply', async box => {
    if (drop.busy()) { showErrors(box, [{ field: '', text: 'Wait until the files are uploaded' }]); return false }
    const { errors } = await ask('reply', said)
    if (errors) { showErrors(box, errors); return false }
    s.draft = ''
    after()
    return true
  }, true]])
  drop.listen(errors => showErrors(box, errors))
}
