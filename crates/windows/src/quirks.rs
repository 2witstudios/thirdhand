//! Every wait for a time instead of an event, with the reason, and when it can go.

use std::time::Duration;

/// Windows, all versions. Some changes are announced by nothing, such as which window has the focus of
/// a thread in the background. While waiting for one, look again this often.
/// Test: `the_contract`. Goes when each of them has an event.
pub(crate) const UNANNOUNCED: Duration = Duration::from_millis(15);

/// Windows, all versions. An app that was just in front may come forward again, and taking that right back
/// needs a mouse move by nothing, which sets the system's idle time back. So it is done only if the person
/// touched something this short a time ago. Test: `the_zero_move_is_only_for_someone_there`. Goes if the
/// right can be taken back without input.
pub(crate) const THERE: Duration = Duration::from_secs(30);

/// Chrome 159. Its covered pages are drawn, and so can be read, only while Windows shows previews of
/// windows; see `preview`. This long after the last use of a page ours goes away again, and the next look waits `sight::LONG`.
/// Test: the web suite. Goes when Chrome tells its pages without drawing them.
pub(crate) const PREVIEW: Duration = Duration::from_secs(300);

/// Chrome 159. This long the window of our previews stays after it was hidden, when thirdhand ends: a browser goes by the class it has when it
/// hears of that. With 0 ms it went on drawing in 79 of 80 rounds, with 5 ms and more in none of 320, on idle machines. The rest is for a busy
/// one. Test: `previews.py`. Goes with [`PREVIEW`].
pub(crate) const PREVIEW_ENDS: Duration = Duration::from_millis(100);

/// This long our preview stays as thirdhand begins, if nobody looks at a page: see `preview::begins`. Longer than `sight::LONG`, so that a
/// covered page has done its work for being seen before it is hidden and seen again. Test: `undrawn.py`. Goes with [`PREVIEW`].
pub(crate) const PREVIEW_BEGINS: Duration = Duration::from_secs(5);

/// Chrome 159. Now and then it misses that the preview came. A page with nothing in it after this long
/// has it shown once more. Not a wait by itself: it ends when the page is there.
pub(crate) const MISSED: Duration = Duration::from_millis(700);

/// What Windows tells of windows comes some 30 ms late at times, and later with every processor busy. If our own event isn't heard
/// within this, a page isn't told, nor used. Not a wait by itself: it ends when the event is heard.
pub(crate) const NEWS: Duration = Duration::from_secs(1);

/// A read that has less time than this can't be asked again: the front is lent for it. Not a wait: a page that came in sight less
/// than `sight::LONG` ago isn't told then.
pub(crate) const PATIENT: Duration = Duration::from_secs(1);

/// Chrome and Edge 159. A page's window is shown within some 10 ms once Windows shows previews, or not at all, as with the
/// display off. Not a wait by itself: it ends when the page is there. Test: `undrawn.py`. Goes with [`PREVIEW`].
pub(crate) const REDRAWN: Duration = Duration::from_millis(200);

/// Chrome 159. A page shows a key some milliseconds after it was sent, or much later if it is held up. For as long as the engine waits for a
/// proof. Not a wait by itself: nothing waits for it, and it ends when the field shows the key. Test: `web/landed.py`.
pub(crate) const LANDS: Duration = Duration::from_secs(1);

/// Chrome 159. To read what a key can give, and the password fields, takes a while with the front lent. Longer than this it isn't waited for.
/// Test: `a_page_that_takes_long_is_left_without_a_sign`, and `web/landed.py` prints how long it took.
pub(crate) const READS: Duration = Duration::from_millis(100);

/// Windows, all versions. The front changes hands within a few milliseconds, or not at all.
/// Not a wait by itself: it ends with the event.
pub(crate) const FRONT: Duration = Duration::from_millis(300);

/// Windows, all versions. An app that shows a message box while it handles a request of UI Automation, as WPF and WinUI do
/// when a tick brings one up, answers no other until the box is closed, and each one ends only after 5 s. So while a box is
/// up, a window that says nothing for this long is left out of a look, and the look says that there is more. A step looks
/// several times, and waits as often. An app that is only slow is read a little later. Test: `boxes.py`. Goes if UI Automation tells that an app is at a request.
pub(crate) const BESIDE: Duration = Duration::from_millis(150);

/// Chrome 159. A minimised window that is put back may come forward by itself a moment later.
/// Test: the web suite's minimised window. Ends when it does. Goes when Chrome stays behind.
pub(crate) const RESTORED: Duration = Duration::from_millis(150);

/// Windows, all versions. While an app closes one of its windows, asking for it fails for a moment,
/// just as if the app hung. As a list of Chrome's closes, the window under it is empty, too. This long it is asked
/// again. Ends when the window answers or is gone. Test: the suites' drop-downs. Goes if they can be told apart.
pub(crate) const CLOSING: Duration = Duration::from_millis(500);

/// WinUI, Windows App SDK. A row that is scrolled to takes the place of another, and is called what that one was until it is
/// drawn. Nothing announces it. Not a wait by itself: it ends when the row has its own name.
/// Test: `rows.py winui`. Goes if WinUI tells the name of what the row stands for.
pub(crate) const DRAWN: Duration = Duration::from_millis(300);

/// Chrome 159. A page tells some ms after a click that its list has closed, or never, if its control only knows how to
/// open it. Not a wait by itself: it ends when the list is closed. Test: `web/test.py`, "Sticky". Goes if a page
/// tells which it is.
pub(crate) const SHUTS: Duration = Duration::from_millis(150);

/// All apps. A list can come this long after the person's click that asked for it, and then it isn't that of the pop-up
/// an agent has opened meanwhile. So a page's list that doesn't say whose it is is opened this long after what they did last
/// there. The engine asks three times, `LONGEST_CALL` each, and half of that is for waiting: 2.25 s, just enough for one
/// last click. If one of the three changes, so must the others. Test: `beside.py`, "just after it was in front". Goes if every page says whose its lists are.
pub(crate) const THEIRS: Duration = Duration::from_secs(2);

/// Windows, all versions. A file dialog opens well after the click that asked for it, and brings its app
/// forward. For this long after a step the front goes back, unless the person switched windows since.
/// Not a wait: nothing stands still for it. Test: the toolkit suite's file pickers. Goes if a window can
/// be known to come from a step of ours.
pub(crate) const LATE: Duration = Duration::from_secs(5);

/// Windows, all versions. How long the app in front has to answer before we take it for one that hangs.
/// Joining such an app to take the front from it takes as long as it hangs.
/// Test: `the_contract`, giving the front back from an app that hangs. Goes if the front can be taken
/// without joining.
pub(crate) const HANGS: Duration = Duration::from_millis(20);

/// Chromium 159, for the menu bars it draws for Electron's apps. Pressed again within 100 ms of its menu
/// closing, a menu's button does nothing (`kMinimumTimeBetweenButtonClicks`). If no menu has come after
/// this long, it is pressed once more. Not a wait by itself: it ends when the menu is there.
/// Test: the toolkit suite's menu in Electron. Goes when Chromium takes that press.
pub(crate) const REOPENS: Duration = Duration::from_millis(150);

/// Windows, all versions. A person's click waits this long for a menu that is just being taken from under
/// it, and then goes nowhere. Not a wait by itself: it ends when the menu is gone, within milliseconds.
/// Test: the toolkit suite's clicks. Goes if a menu can be opened behind another window at once.
pub(crate) const CLICK: Duration = Duration::from_millis(100);

/// Windows, all versions. After a key was sent, the app's thread takes it only once it comes to it, and nothing tells when. A window that
/// comes in front until then gets it, and the agent is told. This is a wait, after each key that goes to the app in front. Test:
/// `no_key_into_theirs_that_comes_in_between`. Goes if Windows tells which window got a key.
pub(crate) const TAKEN: Duration = Duration::from_millis(20);

/// WinForms, .NET 10. A menu that has been put behind is raised once more, up to 10 ms later. Windows drops
/// a click if that happens before its window has fetched it, so a click is sent only after this long without
/// a change. This is a wait, of the person's click alone. Test: `whatever_the_mouse_does_stays_whole` in the
/// toolkit suite. Goes with [`CLICK`].
pub(crate) const RAISES: Duration = Duration::from_millis(40);

/// Windows, all versions. For this long at most the person's clicks are looked after while a step opens a
/// list, a menu or a dialog. Not a wait: nothing stands still for it. Goes with [`CLICK`].
pub(crate) const OPENS: Duration = Duration::from_millis(500);

/// Windows, all versions. The release of a press that went nowhere is listened for this much longer, so that
/// it goes nowhere either. Windows doesn't show it to us over a window with administrator's rights. Not a
/// wait, as above. Goes with [`CLICK`].
pub(crate) const RELEASE: Duration = Duration::from_secs(2);

/// Windows, all versions. After a window was laid behind another, a click where it was still goes to it,
/// until Windows makes up a move of the pointer. That came after some 11 ms on Windows 11 on ARM; this
/// leaves room for a busy computer. Not a wait, as above. Goes with [`CLICK`].
pub(crate) const STRAYS: Duration = Duration::from_millis(100);

/// Windows 11 and Server 2025. After Alt+Tab, the app that was in front before can be there once more for some
/// 7 ms before the chosen one. Only then does the app the front was lent to keep it this long. Test:
/// `a_choice_goes_before_giving_back`. Goes if Windows says what was chosen.
pub(crate) const CHOSEN: Duration = Duration::from_millis(50);

/// Windows, all versions. An app comes forward by itself up to this long after something was done in it. For so
/// long no app may, if the person isn't there; see `held`. Not a wait: nothing stands still for it, and it ends
/// with their next key or click. Test: `what_an_app_raises_later_goes_back`, and the suites. Goes if Windows can
/// be asked to keep one app back.
pub(crate) const HUSH: Duration = Duration::from_millis(600);

/// Windows 11 and Server 2025. What the person does is heard within 0.7 ms as a rule, 2 of 2,400 clicks later than this (run
/// 52405971040). Waited for only if something was done that we haven't heard of, or if nothing is in front as the front is given
/// back. Tests: `tests/heard.rs`, `tests/choice.rs`. Goes if Windows tells of them before it changes the front.
pub(crate) const HEARD: Duration = Duration::from_millis(70);
