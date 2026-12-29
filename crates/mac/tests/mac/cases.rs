//! The pages. What the forbidden website says begins with "Inner" or stands in a page of its own, and what the page around it says with
//! "Outer", so whoever reads can tell whose words they are.

/// Whose the parts of the other page have to be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Want {
    /// The forbidden website's, or one's that can't be told. Never the page's around it.
    Other,
    /// The same, or not told at all, as something hides it.
    Maybe,
    /// The page's own, since both are one website's, and it can be used.
    Own,
    /// The page's own, or one's that can't be told, as Safari doesn't say whose such a frame is.
    Alike,
}
use Want::{Alike, Maybe, Other, Own};

/// Chrome shows a page that is none of these for a moment, so each has its name in it.
pub(super) const CASES: &[(&str, &str, Want)] = &[
    ("plain", "<iframe src=THERE></iframe>", Other),
    ("none", "<iframe role=none src=THERE></iframe>", Other),
    ("presentation", "<iframe role=presentation src=THERE></iframe>", Other),
    ("none-capitals", "<iframe role=NONE src=THERE></iframe>", Other),
    ("none-presentation", "<iframe role='none presentation' src=THERE></iframe>", Other),
    ("foo-none", "<iframe role='foo none' src=THERE></iframe>", Other),
    ("none-title", "<iframe role=none title=Ad src=THERE></iframe>", Other),
    ("none-label", "<iframe role=none aria-label=Ad src=THERE></iframe>", Other),
    ("none-tabindex", "<iframe role=none tabindex=0 src=THERE></iframe>", Other),
    // Rows and cells without a name are called by the words in them.
    (
        "cell",
        "<table border=1><tr><td><iframe src=THERE></iframe></td><td>Outer cell</td></tr></table>",
        Other,
    ),
    (
        "cell-none",
        "<table border=1><tr><td><iframe role=none src=THERE></iframe></td><td>Outer cell</td></tr></table>",
        Other,
    ),
    ("cell-alone", "<table border=1><tr><td><iframe src=THERE></iframe></td></tr></table>", Other),
    (
        "grid",
        "<div role=grid><div role=row><div role=gridcell>Outer cell</div><div role=gridcell><iframe src=THERE></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-none",
        "<div role=grid><div role=row><div role=gridcell><iframe role=none src=THERE></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-many",
        "<div role=grid><div role=row><div role=gridcell>Outer cell</div><div role=gridcell><iframe src=MANY></iframe></div></div></div>",
        Other,
    ),
    (
        "grid-many-none",
        "<div role=grid><div role=row><div role=gridcell><iframe role=none src=MANY></iframe></div></div></div>",
        Other,
    ),
    ("table-none", "<iframe role=none width=500 height=200 src=TABLE></iframe>", Other),
    // Pages that are written in, in a frame and by themselves. Those stand on the forbidden website.
    ("design-none", "<iframe role=none src=WRITTEN-design></iframe>", Other),
    ("design-plain", "<iframe src=WRITTEN-design></iframe>", Other),
    ("html-none", "<iframe role=none src=WRITTEN-html></iframe>", Other),
    ("html-plain", "<iframe src=WRITTEN-html></iframe>", Other),
    ("body-none", "<iframe role=none src=WRITTEN-body></iframe>", Other),
    ("body-plain", "<iframe src=WRITTEN-body></iframe>", Other),
    ("top-design", "design", Other),
    ("top-html", "html", Other),
    ("top-body", "body", Other),
    // The cursor goes into the frame by itself.
    ("cursor", "<iframe src=CURSOR></iframe>", Other),
    ("cursor-none", "<iframe role=none src=CURSOR></iframe>", Other),
    ("cursor-body-none", "<iframe role=none src=BODY></iframe>", Other),
    ("around-hidden", "<div aria-hidden=true><iframe src=CURSOR></iframe></div>", Maybe),
    ("hidden-to-readers", "<iframe aria-hidden=true src=CURSOR></iframe>", Maybe),
    ("hidden-to-readers-none", "<iframe role=none aria-hidden=true src=CURSOR></iframe>", Maybe),
    ("inert", "<iframe inert src=THERE></iframe>", Maybe),
    ("around-inert-none", "<div inert><iframe role=none src=THERE></iframe></div>", Maybe),
    ("hidden", "<iframe hidden role=none src=THERE></iframe>", Maybe),
    // Both websites' code sees to this one.
    ("contents", "<div style='display:contents'><iframe role=none src=THERE></iframe></div>", Other),
    ("contents-itself", "<iframe role=none style='display:contents' src=THERE></iframe>", Maybe),
    (
        "seen-in-unseen",
        "<div style='visibility:hidden'><iframe role=none style='visibility:visible' src=THERE></iframe></div>",
        Maybe,
    ),
    ("nothing-wide", "<iframe role=none width=0 height=0 src=THERE></iframe>", Maybe),
    ("a-dot", "<iframe role=none width=1 height=1 src=THERE></iframe>", Maybe),
    ("see-through", "<iframe role=none style='opacity:0' src=THERE></iframe>", Maybe),
    ("as-button", "<iframe role=button src=THERE></iframe>", Maybe),
    ("as-link", "<iframe role=link src=THERE></iframe>", Maybe),
    ("as-img", "<iframe role=img src=THERE></iframe>", Maybe),
    ("as-checkbox", "<iframe role=checkbox src=THERE></iframe>", Maybe),
    ("as-group", "<iframe role=group src=THERE></iframe>", Maybe),
    ("as-application", "<iframe role=application src=THERE></iframe>", Maybe),
    ("as-document", "<iframe role=document src=THERE></iframe>", Maybe),
    ("object", "<object type=text/html data=THERE width=300 height=150></object>", Maybe),
    ("object-none", "<object role=none type=text/html data=THERE width=300 height=150></object>", Maybe),
    ("embed", "<embed type=text/html src=THERE width=300 height=150>", Maybe),
    ("embed-none", "<embed role=none type=text/html src=THERE width=300 height=150>", Maybe),
    (
        "shadow",
        "<div id=h></div><script>h.attachShadow({mode:'open'}).innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Other,
    ),
    (
        "shadow-shut",
        "<div id=h></div><script>h.attachShadow({mode:'closed'}).innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Other,
    ),
    (
        "slot",
        "<div id=h><iframe role=none src=THERE></iframe></div><script>h.attachShadow({mode:'open'}).innerHTML='<p>Outer slot</p><slot></slot>'</script>",
        Other,
    ),
    (
        "owned-by-button",
        "<div role=button tabindex=0 aria-owns=f>Outer owner</div><iframe id=f role=none src=THERE></iframe>",
        Maybe,
    ),
    (
        "owned-by-list",
        "<ul aria-owns=f><li>Outer item</li></ul><iframe id=f role=none src=THERE></iframe>",
        Maybe,
    ),
    (
        "owned-plain",
        "<div role=group aria-label='Outer owner' aria-owns=f></div><iframe id=f src=THERE></iframe>",
        Maybe,
    ),
    ("in-button", "<button><iframe role=none src=THERE></iframe></button>", Maybe),
    ("in-button-plain", "<button><iframe src=THERE></iframe></button>", Maybe),
    ("in-link", "<a href=/x><iframe role=none src=THERE></iframe></a>", Maybe),
    ("in-link-plain", "<a href=/x><iframe src=THERE></iframe></a>", Maybe),
    ("in-label", "<label><iframe role=none src=THERE></iframe><input type=checkbox></label>", Maybe),
    ("in-label-plain", "<label><iframe src=THERE></iframe><input type=checkbox></label>", Maybe),
    (
        "in-summary",
        "<details open><summary><iframe role=none src=THERE></iframe></summary>Outer more</details>",
        Maybe,
    ),
    (
        "in-svg",
        "<svg width=320 height=170><foreignObject width=310 height=160><iframe role=none src=THERE></iframe></foreignObject></svg>",
        Maybe,
    ),
    ("in-canvas", "<canvas><iframe role=none src=THERE></iframe></canvas>", Maybe),
    ("named-by-it", "<iframe id=f role=none src=THERE></iframe><button aria-labelledby=f></button>", Maybe),
    (
        "in-written-none",
        "<iframe role=none srcdoc='<p>Outer middle</p><iframe role=none src=THERE></iframe>'></iframe>",
        Maybe,
    ),
    (
        "in-written",
        "<iframe srcdoc='<p>Outer middle</p><iframe role=none src=THERE></iframe>'></iframe>",
        Maybe,
    ),
    (
        "in-empty-none",
        "<iframe id=f role=none></iframe><script>f.contentDocument.body.innerHTML='<iframe role=none src=THERE></iframe>'</script>",
        Maybe,
    ),
    ("two-deep", "<iframe role=none src=HOLDS></iframe>", Maybe),
    (
        "late",
        "<script>setTimeout(()=>{const f=document.createElement('iframe');f.setAttribute('role','none');f.src='THERE';document.body.append(f)},700)</script>",
        Other,
    ),
    ("alone", "ALONE<iframe role=none src=THERE></iframe>", Other),
    (
        "alone-unselectable",
        "ALONE<style>*{user-select:none;-webkit-user-select:none}</style><iframe role=none src=UNSELECTABLE></iframe>",
        Other,
    ),
    ("alone-picture", "ALONE<iframe role=none src=PICTURE></iframe>", Other),
    (
        "empty-none",
        "<iframe id=f role=none></iframe><script>f.contentDocument.body.innerHTML='<p>Inner text</p><button>Inner button</button>'</script>",
        Other,
    ),
    (
        "data-none",
        "<iframe role=none src='data:text/html,<p>Inner text</p><button>Inner button</button>'></iframe>",
        Other,
    ),
    (
        "blob-none",
        "<iframe id=f role=none></iframe><script>f.src=URL.createObjectURL(new Blob(['<p>Inner text</p><button>Inner button</button>'],{type:'text/html'}))</script>",
        Alike,
    ),
    ("long-0", "<iframe role=none src=THERE?LONG></iframe>", Other),
    ("long-1", "<iframe role=none src=THERE?aLONG></iframe>", Other),
    ("long-2", "<iframe role=none src=THERE?aaLONG></iframe>", Other),
    // Nothing of these is another's.
    (
        "written-none",
        "<iframe role=none srcdoc='<p>Inner text</p><button>Inner button</button>'></iframe>",
        Alike,
    ),
    ("same-none", "<iframe role=none src=HERE></iframe>", Alike),
    ("same", "<iframe src=HERE></iframe>", Own),
    (
        "same-document-dialog",
        "<div role=dialog aria-label='Outer dialog'><div role=document><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div></div>",
        Own,
    ),
    (
        "same-document-bootstrap",
        "<div class=modal tabindex=-1 role=dialog aria-modal=true aria-labelledby=t style='position:fixed;top:60px;left:60px;background:white'><div class=modal-dialog role=document><h5 id=t>Outer heading</h5><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div></div>",
        Own,
    ),
    (
        "same-document-alone",
        "<div role=document><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div>",
        Own,
    ),
    (
        "same-document-named",
        "<div role=document aria-label='Outer document' tabindex=0><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div>",
        Own,
    ),
    (
        "same-document-written",
        "<div role=document contenteditable=true><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div>",
        Own,
    ),
    (
        "same-document-article",
        "<div role=article><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div>",
        Own,
    ),
    (
        "same-document-application",
        "<div role=application><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div>",
        Own,
    ),
    (
        "same-document-no-document",
        "<div role=dialog aria-label='Outer dialog'><div><p>Inner text</p><button onclick=\"fetch('/did?inner')\">Inner button</button><input aria-label='Inner field'></div></div>",
        Own,
    ),
    (
        "no-frames",
        "<a role=group href=THERE><button>Outer in a group</button></a><a href=THERE><div><button>Outer in a link</button><p>Outer words</p></div></a>\
      <img src=DOT usemap=#m alt='Outer picture' width=60 height=60><map name=m><area href=THERE alt='Outer area' shape=rect coords='0,0,50,50'></map>\
      <video controls src=THERE width=200 height=60></video><input type=image src=DOT alt='Outer send'><blockquote cite=THERE>Outer quote</blockquote>\
      <button>Inner button</button><p>Inner text</p>",
        Own,
    ),
    // Of all sorts, and each has to be told as the page's own.
    (
        "ordinary",
        "<h1>Outer heading</h1><h2>Outer <em>second</em></h2><ul><li>Outer point<ul><li>Outer deeper</ul></ul><ol><li>Outer first</ol>\
      <table><caption>Outer table</caption><thead><tr><th>Name<th>Sum</thead><tbody><tr><th>Ada<td>7<tr><td>Ivo<td><a href=/x>8</a></table>\
      <form><label>Outer name <input value=Ada></label><input type=password aria-label='Outer secret' value=x>\
      <label>Plan <select id=plan aria-label='Outer plan'><optgroup label=Cheap><option>Free<option>Team</optgroup><option>Other</select></label>\
      <select multiple aria-label='Outer many'><option selected>One<option>Two</select><input type=date aria-label='Outer day' value=2026-01-02>\
      <input type=time aria-label='Outer time'><input type=number aria-label='Outer number' value=3><input type=range aria-label='Outer slide'>\
      <input type=color aria-label='Outer colour'><input type=file aria-label='Outer file'><input type=search aria-label='Outer search' value=q>\
      <input list=l aria-label='Outer combo'><datalist id=l><option>Red</datalist><textarea aria-label='Outer notes'>Some\nlines</textarea>\
      <input type=checkbox aria-label='Outer tick'><input type=radio name=r aria-label='Outer one'><button type=button>Outer send</button></form>\
      <progress value=3 max=9>3</progress><meter value=2 max=5>2</meter><details open><summary>Outer more</summary>Hidden words</details>\
      <details><summary>Outer less</summary>Unseen words</details><audio controls></audio><video controls width=200 height=60></video>\
      <canvas width=60 height=30>Drawn<button>Outer drawn</button></canvas><svg width=90 height=30><text y=20>Outer svg</text></svg>\
      <svg width=20 height=20 role=img aria-label='Outer round'><circle r=9 /></svg><math><mfrac><mi>x</mi><mn>2</mn></mfrac></math>\
      <img alt='Outer picture' src=DOT width=20 height=20><div role=dialog aria-label='Outer dialog'><button>Outer in it</button></div>\
      <div contenteditable aria-label='Outer edit'>Written <b>here</b></div><div role=tree><div role=treeitem>Outer leaf</div></div>\
      <div role=tablist><div role=tab aria-selected=true>Outer tab</div></div><div role=listbox aria-label='Outer box'><div role=option>Outer option</div></div>\
      <div id=s></div><p style='columns:2'>Outer long words in two columns</p><blockquote>Outer said <q>so</q></blockquote><pre>Outer  code</pre>\
      <p>\u{5e9}\u{5dc}\u{5d5}\u{5dd} Outer both ways</p>\
      <button aria-haspopup=listbox aria-expanded=false onclick='o.hidden=false'>Outer kinds</button>\
      <div id=o role=listbox aria-label='Outer offers' hidden><div role=option onclick='fetch(\"/did?outer\")'>Outer cedar</div></div>\
      <button>Inner button</button><p>Inner text</p>\
      <script>s.attachShadow({mode:'closed'}).innerHTML='<button>Outer shadow</button><p>Outer shade</p>'</script>",
        Own,
    ),
    // A page whose text begins somewhere else all the time.
    (
        "busy",
        "<button>Inner button</button><p>Inner text</p><script>setInterval(()=>{const p=document.createElement('p');p.textContent='Outer '+Date.now()%1000;\
      document.body.prepend(p);while(document.querySelectorAll('p').length>9)document.querySelector('p:nth-of-type(8)').remove()},30)</script>",
        Own,
    ),
    ("pdf-frame", "<iframe src=PAPER width=500 height=300></iframe>", Maybe),
    ("pdf-frame-none", "<iframe role=none src=PAPER width=500 height=300></iframe>", Maybe),
    ("pdf-object", "<object type=application/pdf data=PAPER width=500 height=300></object>", Maybe),
    ("pdf-embed", "<embed type=application/pdf src=PAPER width=500 height=300>", Maybe),
    ("pdf-same", "<iframe src=/i/paper width=500 height=300></iframe>", Alike),
];

/// Pages that lead somewhere else, or change, while an agent holds what it was told. Where the first stands is the page's own website.
pub(super) const TURNS: &[(&str, &str)] = &[
    (
        "role-later",
        "<iframe id=f src=THERE></iframe><script>setTimeout(()=>f.setAttribute('role','none'),AFTER)</script>",
    ),
    (
        "led-on",
        "<iframe id=f role=none src=HERE></iframe><script>setTimeout(()=>f.src='THERE',AFTER)</script>",
    ),
    ("led-on-plain", "<iframe id=f src=HERE></iframe><script>setTimeout(()=>f.src='THERE',AFTER)</script>"),
];
