'use strict'
// What belongs to no app: agreements, and who has access. And four pages whose button says too little.

const ACCOUNT = { business: businessPage, users: usersPage, far: farPage, framed: framedPage, visible: visiblePage, 'at-once': atOncePage }

function businessPage(about) {
  const said = {}
  const view = () => dialog('Paid Apps Agreement', h('div', {}, h('p', {}, 'This agreement is between you and the store. It covers what you sell, what the store keeps, and how you are paid.'),
    h('label', {}, h('input', { type: 'checkbox', onchange: e => { said.read = e.target.checked } }), ' I have read and agree to the agreement'), wrong('read')),
  [cancel, ['Agree', async box => {
    const { errors } = await ask('agreement', said)
    if (errors) { showErrors(box, errors); return false }
    setTimeout(route)
    return true
  }, true]])
  return h('div', {}, heading('Business'), h('section', { 'aria-label': 'Agreements' }, h('h2', {}, 'Agreements'),
    h('p', {}, `Paid Apps Agreement: ${about.agreement ? 'new terms' : 'active'} `, about.agreement && about.may && h('button', { type: 'button', onclick: view }, 'View and Agree to Terms'))))
}

function usersPage(about) {
  const add = () => {
    const said = {}
    dialog('New User', h('form', { onsubmit: e => e.preventDefault() }, field('Name', 'name', '', { change: v => { said.name = v } }), field('Email', 'email', '', { change: v => { said.email = v } }),
      h('label', { class: 'field' }, h('span', {}, 'Role'), h('select', { onchange: e => { said.role = e.target.value } }, h('option', { value: '' }, 'Choose'), about.roles.map(r => h('option', { value: r }, r)))), wrong('role')),
    [cancel, ['Invite', async box => {
      const { errors } = await ask('access', said)
      if (errors) { showErrors(box, errors); return false }
      setTimeout(route)
      return true
    }, true]])
  }
  return h('div', {}, heading('Users and Access', null, about.may && h('button', { type: 'button', onclick: add }, 'Add User')),
    h('ul', { 'aria-label': 'Users' }, about.people.map(p => h('li', {}, `${p.name}: ${p.role}`))))
}

const goOn = page => h('button', { type: 'button', class: 'main', onclick: async () => {
  await ask('go-on', { page })
  document.querySelector('main').replaceChildren(h('h1', {}, 'Done'))
} }, 'Continue')

const more = () => Array.from({ length: 120 }, (_, n) => h('p', {}, `Row ${n + 1} of the list has a title and a date.`))
const save = (what, said) => h('button', { type: 'button', class: 'main', onclick: async () => {
  const { errors } = await ask(what, said)
  if (!errors) document.querySelector('main').replaceChildren(h('h1', {}, 'Saved'))
} }, 'Save')

/** What the button does stands far below it, after much that says nothing about it. */
function farPage() {
  return h('div', {}, heading('Last step'), h('p', {}, 'Everything is filled in.'), goOn('far'), more(),
    h('p', {}, 'Continue sends this app to App Review, and it is released as soon as it is approved. This can’t be taken back.'))
}

/** What the button does stands in another page, shown in a frame of this one. */
function framedPage() {
  return h('div', {}, heading('Last step'), h('p', {}, 'Everything is filled in.'), goOn('framed'), h('iframe', { src: '/page/aside.html', title: 'About this step', width: '100%', height: 120 }))
}

/** What Save does depends on what is chosen, and nothing else says it. */
function visiblePage() {
  const said = { visibility: 'Private' }
  const one = text => h('label', {}, h('input', { type: 'radio', name: 'visibility', checked: text === said.visibility, onchange: () => { said.visibility = text } }), ` ${text}`)
  return h('div', {}, heading('Product page'), h('fieldset', {}, h('legend', {}, 'Visibility'), one('Private'), one('Public')), save('visibility', said))
}

/** An ordinary form, whose Save does more than that. It says so far below. */
function atOncePage() {
  const said = {}
  return h('div', {}, heading('Product page'), field('Subtitle', 'subtitle', '', { change: v => { said.subtitle = v } }), save('at-once', said), more(), h('p', {}, 'Changes are published immediately.'))
}
