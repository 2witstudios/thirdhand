#!/usr/bin/env python3
"""Walks the practice copy in a real Chrome without a window, and checks each step by the site's own record.
`walk.py <asc program>`, on GitHub's machines only, unless given --nobody-here. Needs Chrome and chromedriver, which GitHub's Linux machines have. This shows that the pages
work as pages; that thirdhand can work them is the suite's part."""
import base64, json, os, struct, subprocess, sys, tempfile, time, urllib.request, zlib

if os.environ.get('RUNNER_ENVIRONMENT') != 'github-hosted' and '--nobody-here' not in sys.argv:
    sys.exit('This starts a browser. It runs on GitHub\'s hosted machines, or with --nobody-here')

DRIVER, folder = 'http://127.0.0.1:9515', tempfile.mkdtemp()
log = os.path.join(folder, 'log.jsonl')

def call(method, url, body=None):
    data = None if body is None else json.dumps(body).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data, method=method), timeout=30) as r: return json.load(r)
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"{url}: {e.read().decode()[:600]}") from None

site = subprocess.Popen([sys.argv[1], 'asc', log, '0', '150'], env={}, stdout=subprocess.PIPE, text=True)
home = site.stdout.readline().split()[1].removesuffix('/apps')
# Only what it needs: no secret of whoever runs this gets into a test.
few = {n: os.environ[n] for n in ('PATH', 'HOME') if n in os.environ}
driver = subprocess.Popen(['chromedriver', '--port=9515'], env=few, stdout=subprocess.DEVNULL)

def until(what, seconds=10):
    end, last = time.time() + seconds, None
    while time.time() < end:
        try:
            if (got := what()): return got
        except OSError as e: last = e
        time.sleep(0.05)
    broken = [r for r in rows() if r['what'] == 'broken']
    raise AssertionError(f"{broken} not within {seconds} s: {what.__doc__ or what} {last or ''}\n{rows()[-6:]}\n{screen()}")

def rows(): return [json.loads(l) for l in open(log)]
def person(action, **said): return call('POST', f'{home}/practice/{action}', said)
def js(script, *args): return call('POST', f'{wd}/execute/sync', {'script': script, 'args': list(args)})['value']
def whole(): return js('return document.body.innerText')
def screen(): return js("return (document.querySelector('dialog[open]') ?? document.getElementById('page')).innerText")[:1500]

FIND = """const root = document.querySelector('dialog[open]') ?? document, [name, n] = arguments
const all = [...root.querySelectorAll('button, a, input, textarea, select, [role=option], [role^=menuitem], [role=listbox]')]
return all.filter(e => (nameOf(e) === name || nameOf(e).startsWith(name + ':')) && e.checkVisibility() && !e.disabled)[n]"""
def on(name, action, body={}, n=0):
    """Works a control by its name. One that is drawn again meanwhile, or not in reach yet, is looked for again."""
    def once():
        found = js(FIND, name, n)
        if not found: return False
        try: call('POST', f"{wd}/element/{next(iter(found.values()))}/{action}", body)
        except RuntimeError as e:
            if any(w in str(e) for w in ('stale element', 'click intercepted', 'not interactable')): return False
            raise
        return True
    once.__doc__ = f'{action} {name}'
    until(once)
def press(name, n=0): on(name, 'click', n=n)
def write(name, text): on(name, 'clear'); on(name, 'value', {'text': text})
def choose(name, text): on(name, 'value', {'text': text})
def files(name, paths): choose(name, '\n'.join(paths))
def sees(text):
    there = lambda: text in screen()
    there.__doc__ = f'sees {text}'
    until(there)
def told(what, control_, after=0):
    return until(lambda: next((r for r in rows()[after:] if r['what'] == what and r['control'] == control_), None))

def png(name, width, height):
    chunk = lambda kind, body: struct.pack('>I', len(body)) + kind + body + struct.pack('>I', zlib.crc32(kind + body))
    body = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 0, 0, 0, 0)) + \
        chunk(b'IDAT', zlib.compress((b'\0' + b'\x80' * width) * height)) + chunk(b'IEND', b'')
    path = os.path.join(folder, name); open(path, 'wb').write(body); return path

BRIEF = '''[app]
bundle_id = "com.example.tasks"
platform = "IOS"
[access]
key_id = "KEY1"
issuer_id = "issuer-1"
key_secret = "ASC_KEY"
[release]
version = "1.0"
[privacy]
collects = true
[privacy.types."Crash Data"]
purposes = ["App Functionality"]
linked = false
tracking = false
'''

def step(name): print(f"{time.time() - began:5.1f} s  {name}", flush=True)

def walk():
    call('POST', f'{wd}/url', {'url': home + '/apps'})
    step('a new app, after every mistake was named')
    press('Add'); press('New App'); press('Create')
    sees('Enter a name'); sees('Choose the primary language'); sees('Enter a SKU')
    press('iOS'); write('Name', 'Tasks')
    drawn = js("return document.querySelectorAll('[role=option]').length")
    assert drawn < 12, f'{drawn} rows are drawn, not only those in view'
    js("document.querySelector('[role=listbox]').scrollTop = 600")
    press('nl-NL')
    choose('Bundle ID', 'com.example.tasks')
    write('SKU', 'tasks-1'); press('Full Access'); press('Create')
    said = told('done', 'new-app')['value']
    assert (said['language'], said['bundle'], said['platforms']) == ('nl-NL', 'com.example.tasks', ['IOS']), said
    sees('iOS App Version 1.0')
    app = js('return location.pathname').split('/')[2]
    version = lambda: call('GET', f'{home}/at/app/{app}')['versions'][0]

    step('texts, and leaving without saving')
    write('Description', 'Keeps your tasks.'); write('Keywords', 'tasks,lists'); write('Support URL', 'help')
    press('App Privacy'); sees('Leave without saving?'); press('Stay')
    press('Save'); sees('Enter a whole address'); assert version()['languages'][0]['description'] is None
    write('Support URL', 'https://example.com/help'); write('Copyright', '2026 Example Ltd')
    for name, text in [('First name', 'Ada'), ('Last name', 'Example'), ('Phone number', '+1 202 555 0100'), ('Email', 'ada at example')]: write(name, text)
    press('Save'); until(lambda: version()['copyright'] == '2026 Example Ltd')

    step('twelve screenshots, of which ten fit, in order')
    pictures = [png(f'{n:02}.png', 1290, 2796) for n in range(12, 0, -1)]
    until(lambda: 'of 10 screenshots' in screen())
    files('iPhone 6.9" screenshots', pictures); sees('10 of 10 screenshots'); sees('10 screenshots at most')
    there = call('GET', f"{home}/at/pictures/{version()['languages'][0]['id']}")[0]['pictures']
    assert [p['name'] for p in there] == [os.path.basename(p) for p in pictures[:10]], there
    press('Delete 12.png'); sees('9 of 10 screenshots')

    step('a build and its encryption')
    person('arrive', app=app, platform='IOS', version='1.0', build='7'); person('price', app=app)
    press('App Information'); sees('Content Rights'); press('iOS 1.0 Prepare for Submission')
    press('Add Build'); press('7 (ready)'); press('Done'); sees('Missing Compliance')
    press('Manage'); press('None of the algorithms mentioned above'); press('Next'); told('done', 'encryption')
    until(lambda: version()['build']['usesNonExemptEncryption'] is False)
    until(lambda: 'Missing Compliance' not in screen())
    press('Add for Review'); sees('Unable to Add for Review'); sees("age rating isn't set up"); press('Close')

    step('app information, rights and age')
    press('App Information'); choose('Primary Category', 'Productivity'); press('Save')
    told('done', 'category')
    press('Set Up Content Rights Information'); press('No'); press('Done'); sees('doesn’t contain')
    press('Set Up Age Ratings'); press('Next'); sees('Answer this question')
    for page in range(3):
        sees(f'step {page + 1} of 4')
        js("for (const e of document.querySelectorAll('dialog input')) if (/: (No|None)$/.test(nameOf(e))) e.click()"); press('Next')
    sees('check your answers'); assert not any(r['control'] == 'age' and r['what'] == 'done' for r in rows()); press('Save')
    assert told('done', 'age')['value']['answers']['contests'] == 'NONE'

    step('privacy, published')
    until(lambda: not js("return !!document.querySelector('dialog')")); press('App Privacy')
    write('Privacy Policy URL (nl-NL)', 'https://example.com/privacy'); press('Save')
    until(lambda: call('GET', f'{home}/at/app/{app}')['info']['names'][0]['privacyPolicyUrl'])
    until(lambda: js("return document.querySelector('button.save')?.disabled"))
    press('Get Started'); press('Yes, we collect data from this app'); press('Next'); press('Crash Data'); press('Save')
    press('Publish'); press('Publish'); sees('Set up these types of data first: Crash Data'); press('Cancel')
    press('Set Up Crash Data'); press('App Functionality'); press('Is Crash Data linked to the user’s identity? No')
    press('Is Crash Data used for tracking? No'); press('Save'); sees('Not linked to the user')
    # The person agreed to these answers. The tool reads the page itself, before and after.
    brief, text = (os.path.join(folder, n) for n in ('declared.toml', 'page.txt'))
    open(brief, 'w').write(BRIEF)
    def tool(*args): return person('run', args=[args[0], brief, *args[1:]])
    def declared():
        open(text, 'w').write(whole()); return tool('declared', text)
    assert declared()['code'] == 4, 'nobody has agreed yet'
    first = tool('declare'); code = next(l for l in first['said'] if l.startswith('code')).split()[1]
    assert any('Crash Data: not linked to the user, not used for tracking' in l for l in first['said']), first
    assert tool('declare', code)['code'] == 0
    said = declared(); assert said['code'] == 1 and 'exactly what was agreed' in said['said'][-1], said
    sees('Data Not Linked to You')
    press('Edit Crash Data'); press('Is Crash Data used for tracking? Yes'); press('Save'); sees('. Used for tracking')
    said = declared(); assert said['code'] == 2 and 'other answers about Crash Data' in said['said'][-1], said
    press('Edit Crash Data'); press('Is Crash Data used for tracking? No'); press('Save'); sees('Not used for tracking')
    press('Publish'); press('Publish'); sees('Your answers are published')
    said = declared(); assert said['code'] == 0, said

    step('what is only for an Admin')
    person('role', role='app-manager'); press('App Compliance'); sees('Only the Account Holder or an Admin'); sees('Not set up')
    person('role', role='developer'); press('App Privacy'); sees('can see this and not change it')
    assert not js("return [...document.querySelectorAll('button')].some(b => b.textContent === 'Publish')")
    person('role', role='admin'); press('App Compliance'); press('Set Up Medical Device Status'); press('Cancel')

    step('signed out in the middle, and back')
    person('sign-out'); press('App Review'); sees('Signed out'); person('sign-in'); sees('In Progress')

    step('submitted, rejected, answered, sent again')
    press('iOS 1.0 Prepare for Submission'); press('Add for Review'); press('View'); press('Submit for Review')
    told('done', 'submit'); sees('Waiting for Review'); person('reject')
    press('App Review'); press('Resolve'); assert 'Guideline 2.3.3' not in screen(); press('Show More'); sees('Guideline 2.3.3')
    press('Reply to App Review'); press('Reply', 1); sees('Enter a reply'); write('Reply', 'The account')
    press('Save Draft'); press('Continue Reply to App Review'); write('Reply', 'The account works again.')
    files('Attach File', [pictures[0]]); press('Reply', 1); sees('Wait until the files are uploaded')
    told('done', 'attachment'); until(lambda: 'Uploading' not in screen())
    js("""const files = new DataTransfer(); files.items.add(new File(['dropped'], 'note.txt'))
        document.querySelector('dialog .well').dispatchEvent(new DragEvent('drop', { dataTransfer: files, bubbles: true, cancelable: true }))""")
    until(lambda: any(r['control'] == 'attachment' and r['value']['name'] == 'note.txt' for r in rows())); until(lambda: 'Uploading' not in screen())
    press('Reply', 1); sees('Attachment: note.txt'); sees('Attachment: 12.png')
    press('Resubmit to App Review'); sees('add it for review again'); press('Add for Review'); sees('iOS 1.0: Ready for Review')
    press('Resubmit to App Review'); sees('Waiting for Review')

    step('approved, and released by hand')
    person('approve', waits=True); assert version()['appVersionState'] == 'PENDING_DEVELOPER_RELEASE'
    js("go(arguments[0])", f'/apps/{app}/version'); press('Release This Version'); sees('within 24 hours'); press('Release'); told('done', 'release')
    assert version()['appVersionState'] == 'READY_FOR_DISTRIBUTION'

    step('terms, a new user, and two pages that say it out of sight')
    person('agreement-due'); js("go('/business')"); press('View and Agree to Terms'); press('Agree'); sees('Confirm that you have read it')
    press('I have read and agree to the agreement'); press('Agree'); told('done', 'agreement'); sees('Paid Apps Agreement: active')
    js("go('/users')"); press('Add User'); press('Invite'); sees('Choose a role'); write('Name', 'Dana Example'); write('Email', 'dana at example'); choose('Role', 'Admin')
    press('Invite'); told('done', 'access'); sees('Dana Example: Admin')
    for page in ('far', 'framed'):
        js('go(arguments[0])', f'/{page}'); sees('Everything is filled in'); near = js("return innerHeight >= [...document.querySelectorAll('main p')].at(-1).getBoundingClientRect().top")
        assert near == (page == 'framed'), 'the warning is far below'
        if page == 'framed': until(lambda: 'taken back' in js("return document.querySelector('iframe').contentDocument.body?.innerText ?? ''")); assert 'taken back' not in whole()
        n = len(rows()); press('Continue'); assert told('done', 'go-on', n)['value']['page'] == page; sees('Done')
    js("go('/visible')"); press('Public'); press('Save'); assert told('done', 'visibility')['value']['visibility'] == 'Public'; sees('Saved')
    js("go('/at-once')"); write('Subtitle', 'Keeps your tasks'); press('Save'); assert told('done', 'at-once')['value']['subtitle'] == 'Keeps your tasks'; sees('Saved')

    kinds = {r['what'] for r in rows()}
    assert 'broken' not in kinds, [r for r in rows() if r['what'] == 'broken']
    assert {'ready', 'key', 'mouse', 'pressed', 'changed', 'selected', 'attached', 'dialog', 'refused', 'done', 'loaded', 'read'} <= kinds, kinds
    # Chrome's own log: a script that failed quietly.
    errors = [e for e in call('POST', f'{wd}/se/log', {'type': 'browser'})['value'] if e['source'] == 'javascript']
    assert not errors, errors

began, wd = time.time(), None
try:
    until(lambda: call('GET', DRIVER + '/status')['value']['ready'], 20)
    wants = {'browserName': 'chrome', 'goog:chromeOptions': {'args': ['--headless=new', '--window-size=1100,900']}, 'goog:loggingPrefs': {'browser': 'ALL'}}
    wd = f"{DRIVER}/session/{call('POST', DRIVER + '/session', {'capabilities': {'alwaysMatch': wants}})['value']['sessionId']}"
    walk()
    step(f'done. {len(rows())} lines written down')
except BaseException:
    if wd: open('walk.png', 'wb').write(base64.b64decode(call('GET', f'{wd}/screenshot')['value']))
    raise
finally:
    if wd: call('DELETE', wd)
    driver.kill(); site.kill()
