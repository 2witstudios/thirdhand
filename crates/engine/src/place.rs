//! Where a control is: in the app's own window, or on a website, as the browser's own record of the page has it.
//! Never from the address field, which holds whatever was typed there last, nor from what a page says.

use std::fmt;
use std::sync::Arc;

/// Where a control is.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub enum Place {
    /// In the app's own window.
    #[default]
    App,
    /// In a web page.
    Page(Arc<Page>),
}

/// A web page, or a frame in one.
#[derive(PartialEq, Eq, Hash, Debug)]
pub struct Page {
    /// Whose it is.
    pub site: Site,
    /// The page around it, if it is a frame.
    pub within: Option<Arc<Page>>,
}

/// Whose a page is.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Site {
    /// This website: its exact host, in small letters and with the port if it isn't the usual one. Letters
    /// that look like others are there as `xn--…`, the way the browser itself keeps them.
    Host(String),
    /// None: a file, or a page that came with the app. In a browser that is as good as one that can't be told.
    Local,
    /// The browser's own tools for developers, which show the page beside them. The engine puts that page here.
    Tools,
    /// It can't be told. Never the same as allowed.
    Untold,
}

impl Place {
    /// The page with this address, as the browser keeps it, in the page around it if it is a frame. Without an
    /// address, or while a frame has none yet, pass an empty one: never that of the page around it.
    pub fn page(address: &str, within: Option<&Place>) -> Place {
        let within = match within {
            Some(Place::Page(page)) => Some(Arc::clone(page)),
            _ => None,
        };
        let site = match (Site::of(address), &within) {
            // Written out in the page around it. An empty one isn't that page's: it belongs to whoever sent it
            // there, and no address says who that was.
            (Site::Untold, Some(around)) if bare(address) == "about:srcdoc" => around.site.clone(),
            (site, _) => site,
        };
        Place::Page(Arc::new(Page { site, within }))
    }

    /// Where it is, for a person: the site, and those around it. Nothing for an app's own window.
    pub fn told(&self) -> Option<String> {
        let sites: Vec<String> = self.sites().into_iter().map(Site::to_string).collect();
        (!sites.is_empty()).then(|| format!("on {}", sites.join(", in ")))
    }

    /// The pages it is in, the outermost first.
    pub(crate) fn pages(&self) -> Vec<Place> {
        let mut next = if let Place::Page(page) = self { Some(page) } else { None };
        let mut all = Vec::new();
        while let Some(page) = next {
            all.push(Place::Page(Arc::clone(page)));
            next = page.within.as_ref();
        }
        all.reverse();
        all
    }

    /// The same, where the tools for developers belong to this page. Without one they can't be told.
    pub(crate) fn watching(&self, page: Option<&Arc<Page>>) -> Place {
        fn of(this: &Arc<Page>, page: Option<&Arc<Page>>) -> Arc<Page> {
            match (&this.site, page) {
                (Site::Tools, Some(page)) => Arc::clone(page),
                (site, _) => {
                    let site = if *site == Site::Tools { Site::Untold } else { site.clone() };
                    Arc::new(Page { site, within: this.within.as_ref().map(|w| of(w, page)) })
                }
            }
        }
        match self {
            Place::Page(this) if self.sites().contains(&&Site::Tools) => Place::Page(of(this, page)),
            _ => self.clone(),
        }
    }

    /// This page with one of this site in it, unless it has that already.
    pub(crate) fn holding(self, site: &Site) -> Place {
        match self {
            Place::Page(page) if !Place::Page(Arc::clone(&page)).sites().contains(&site) => {
                Place::Page(Arc::new(Page { site: site.clone(), within: Some(page) }))
            }
            as_it_is => as_it_is,
        }
    }

    /// The same without these pages around it.
    pub(crate) fn without(&self, gone: &[Arc<Page>]) -> Place {
        let mut within: Option<Place> = None;
        for place in self.pages() {
            if let Place::Page(page) = place
                && !gone.contains(&page)
            {
                let around = if let Some(Place::Page(around)) = within { Some(around) } else { None };
                within = Some(Place::Page(Arc::new(Page { site: page.site.clone(), within: around })));
            }
        }
        within.unwrap_or_else(|| self.clone())
    }

    /// Whether it is part of a web page.
    pub fn is_page(&self) -> bool {
        matches!(self, Place::Page(_))
    }

    /// Whose it is, and whose the pages around it are, each once and the innermost first. Nothing for an app's
    /// own window.
    pub fn sites(&self) -> Vec<&Site> {
        let mut next = match self {
            Place::App => None,
            Place::Page(page) => Some(page),
        };
        let mut all = Vec::new();
        while let Some(page) = next {
            if !all.contains(&&page.site) {
                all.push(&page.site);
            }
            next = page.within.as_ref();
        }
        all
    }
}

/// What stands where other addresses have their host.
fn owner(rest: &str) -> &str {
    rest.trim_start_matches('/').split('/').next().unwrap_or("")
}

/// Schemes of pages that come with an app that is no browser, or stand on this computer. A browser has others of its own
/// that show a website's text, such as a reader's view, so any that isn't here can't be told.
const LOCAL: [&str; 2] = ["file", "app"];

/// An address without what comes after `#` or `?`.
fn bare(address: &str) -> &str {
    address.split(['#', '?']).next().unwrap_or("")
}

impl Site {
    /// Whose the page with this address is. It has to be written as browsers write addresses down; whatever
    /// isn't, can't be told.
    pub fn of(address: &str) -> Site {
        let Some((scheme, rest)) = address.split_once(':') else { return Site::Untold };
        let names = |tool: &str| scheme.contains(tool) || owner(rest) == tool;
        match scheme {
            // It is made by the website whose address it has in it, or shows what that sent.
            "blob" | "filesystem" | "view-source" if rest.starts_with("http") => Site::of(rest),
            "http" => Site::host(rest, "80"),
            "https" => Site::host(rest, "443"),
            // Anyone can write one of these.
            "about" if bare(rest).starts_with("devtools") => Site::Tools,
            "about" | "data" | "blob" | "javascript" | "view-source" | "filesystem" | "" => Site::Untold,
            _ if LOCAL.contains(&scheme) => Site::Local,
            _ if ["devtools", "inspector"].iter().any(|t| names(t)) => Site::Tools,
            _ => Site::Untold,
        }
    }

    /// Whose page a link leads to, by its address, on the page with this one. Nothing for one that stays on its page
    /// (`#`) or runs something: that is a button that looks like a link.
    pub fn linked(address: &str, page: &str) -> Option<Site> {
        let without = |a: &str| a.split('#').next().unwrap_or("").to_owned();
        let web = ["http:", "https:"].iter().any(|s| address.starts_with(s));
        (web && without(address) != without(page)).then(|| Site::of(address))
    }

    /// Where a browser goes when somebody types this. Nothing unless that can be told: anything else may be
    /// searched for, or be completed to something else.
    pub(crate) fn typed(text: &str) -> Option<Site> {
        let text = &text.to_ascii_lowercase();
        // Those that show another address are no way to type one, and a dot at the end may be a slip.
        let host = text.split_once("//").map_or(&**text, |(_, rest)| rest).split(['/', '?', '#']).next();
        let web = text.starts_with("http") || !text.contains(':') || text.contains('@');
        if !web || host.is_some_and(|h| h.split(':').next().is_some_and(|h| h.ends_with('.'))) {
            return None;
        }
        let named = |site: &Site| matches!(site, Site::Host(_));
        let short = || Some(Site::of(&format!("https://{text}"))).filter(|s| named(s) && text.contains('.'));
        Some(Site::of(text)).filter(named).or_else(|| short().filter(|_| !text.contains(':')))
    }

    fn host(rest: &str, usual: &str) -> Site {
        let told = || {
            let whole = rest.strip_prefix("//")?.split(['/', '?', '#']).next()?;
            // Browsers take "\\" for "/", and never write it down here.
            if !whole.bytes().all(|b| b.is_ascii_graphic() && b != b'\\') {
                return None;
            }
            // A name and a password can stand before it, and look like a host themselves.
            let whole = whole.rsplit('@').next()?;
            let (host, port) = match whole.rsplit_once(':') {
                Some((host, port)) if !port.contains(']') => (host, Some(port)),
                _ => (whole, None),
            };
            let port = match port {
                // Browsers leave out the noughts before it.
                Some(p) if p.bytes().all(|b| b.is_ascii_digit()) => match p.parse() {
                    Ok(1..=65535_u32) => Some(p.trim_start_matches('0')),
                    _ => return None,
                },
                Some(_) => return None,
                None => None,
            };
            // Without encryption it is another website, and its port says so.
            let port = port.or((usual == "80").then_some(usual)).filter(|p| *p != "443" || usual == "80");
            let within = |s: &str, extra: &[u8]| {
                s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
            };
            let named = || within(host, b"-_") && !host.is_empty();
            // One with a dot at its end is the same computer.
            let host = host.strip_suffix('.').unwrap_or(host);
            let numbered = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
            let sound = match numbered {
                Some(number) => within(number, b":.") && !number.is_empty(),
                None => {
                    // "127.1" and "0x7f.1" are numbers to a browser, which writes them down in one way only.
                    let last = host.rsplit('.').next().unwrap_or(host);
                    let number = last.starts_with(|c: char| c.is_ascii_digit());
                    (!number || host.parse::<std::net::Ipv4Addr>().is_ok())
                        && host.split('.').all(|part| !part.is_empty() && within(part, b"-_"))
                        && (host.contains('.') || named())
                }
            };
            sound.then(|| Site::Host(port.map_or(host.to_owned(), |p| format!("{host}:{p}"))))
        };
        told().unwrap_or(Site::Untold)
    }
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Site::Host(host) => host,
            Site::Local => "a page that is no website's",
            Site::Tools | Site::Untold => "a website that can't be told",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Site;

    #[test]
    fn where_what_is_typed_leads() {
        for (text, to) in [
            ("https://github.com/a", Some("github.com")),
            ("github.com/a?b=c", Some("github.com")),
            ("bank.example.com@evil.example.com", Some("evil.example.com")),
            ("github.com:8080", None),
            ("github", None),
            ("GitHub.com", Some("github.com")),
            ("192.0.2.1/a", Some("192.0.2.1")),
            ("https://127.1/", None),
            ("0177.0.0.1", None),
            ("what is github.com", None),
            ("https://bank.example.com\\@evil.example.com", None),
            ("file:///docs/a.html", None),
            ("javascript:alert(1)", None),
            ("view-source:https://github.com/", None),
            ("github.com./a", None),
            ("https://github.com.:443/", None),
            ("", None),
        ] {
            assert_eq!(Site::typed(text), to.map(|host| Site::Host(host.to_owned())), "{text}");
        }
    }
}
