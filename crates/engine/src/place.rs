//! Where a control is: in the app's own window, or on a website, as the browser's own record of the page has it.
//! Never from the address field, which holds whatever was typed there last, nor from what a page says.

use crate::list::distinct;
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
    /// None, for a link: its address is for an app, such as `mailto:`.
    App,
}

impl Place {
    /// The page with this address, as the browser keeps it, in the page around it if it is a frame. Without an
    /// address, or while a frame has none yet, pass an empty one: never that of the page around it.
    pub fn page(address: &str, within: Option<&Place>) -> Place {
        let within = within.and_then(|w| w.within().next()).cloned();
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

    /// The page it is in and those around that, the innermost first.
    fn within(&self) -> impl Iterator<Item = &Arc<Page>> {
        let first = if let Place::Page(page) = self { Some(page) } else { None };
        std::iter::successors(first, |page| page.within.as_ref())
    }

    /// The pages it is in, the outermost first.
    pub(crate) fn pages(&self) -> Vec<Place> {
        let mut all: Vec<Place> = self.within().map(|page| Place::Page(Arc::clone(page))).collect();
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
        let left: Vec<&Arc<Page>> = self.within().filter(|page| !gone.contains(page)).collect();
        let put = |within, page: &&Arc<Page>| Some(Arc::new(Page { site: page.site.clone(), within }));
        left.iter().rfold(None, put).map_or_else(|| self.clone(), Place::Page)
    }

    pub(crate) fn is_called(&self, name: &str) -> bool {
        self.sites().first().is_some_and(|site| site.to_string() == name.trim())
    }

    /// Whose the pages around it are and then whose it is. One right in another of the same website is one with that.
    pub(crate) fn path(&self) -> Vec<Site> {
        let mut path: Vec<Site> = self.within().map(|page| page.site.clone()).collect();
        path.reverse();
        path.dedup_by(|site, around| site == around && *site != Site::Local);
        path
    }

    /// Whether it is part of a web page.
    pub fn is_page(&self) -> bool {
        matches!(self, Place::Page(_))
    }

    /// Whose it is, and whose the pages around it are, each once and the innermost first. Nothing for an app's
    /// own window.
    pub fn sites(&self) -> Vec<&Site> {
        distinct(self.within().map(|page| &page.site))
    }
}

/// What stands where other addresses have their host.
fn owner(rest: &str) -> &str {
    rest.trim_start_matches('/').split('/').next().unwrap_or("")
}

/// Schemes of pages that come with an app that is no browser, or stand on this computer. A browser has others of its own
/// that show a website's text, such as a reader's view, so any that isn't here can't be told.
const LOCAL: [&str; 2] = ["file", "app"];

/// Schemes that a browser keeps to itself, beside those of its own pages.
const KEEPS: &str = "http https about data blob javascript view-source filesystem file app devtools";

/// Whether a browser hands this address to an app: it has a scheme, and neither one of the browser's own nor the one of
/// the page that the link is on.
fn for_an_app(address: &str, page: &str) -> bool {
    let scheme = |address: &str| address.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase());
    let sound = |b: u8| b.is_ascii_alphanumeric() || b"+-.".contains(&b);
    // "C:" is a drive.
    let is_one = |s: &str| s.len() > 1 && s.as_bytes()[0].is_ascii_alphabetic() && s.bytes().all(sound);
    let keeps = |s: &str| KEEPS.split(' ').any(|k| k == s) || s.ends_with("-extension");
    scheme(address).is_some_and(|s| is_one(&s) && !keeps(&s) && scheme(page).is_none_or(|own| own != s))
}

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

    /// Whose page a link leads to, by its address, on the page with this one, or that it leads to an app. Nothing for one
    /// that stays on its page (`#`) or in the browser and runs something: that is a button that looks like a link.
    pub fn linked(address: &str, page: &str) -> Option<Site> {
        let without = |a: &str| a.split('#').next().unwrap_or("").to_owned();
        let web = ["http:", "https:"].iter().any(|s| address.starts_with(s));
        if !web {
            return for_an_app(address, page).then_some(Site::App);
        }
        (without(address) != without(page)).then(|| Site::of(address))
    }

    /// Whether a browser may hand it to an app when somebody types this. Any scheme that it doesn't keep to itself may be an
    /// app's: "tel:911" is one, though it looks like a port. Only behind a whole host a number can't be anything else.
    pub(crate) fn for_an_app(typed: &str) -> bool {
        let typed: String = typed.trim().chars().filter(|c| !c.is_control()).collect();
        let port = |rest: &str| {
            let port = rest.split(['/', '?', '#']).next().unwrap_or("");
            !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
        };
        let whole = |host: &str| host.contains('.') || host.eq_ignore_ascii_case("localhost");
        for_an_app(&typed, "") && !typed.split_once(':').is_some_and(|(host, rest)| whole(host) && port(rest))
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
            Site::App => "another app",
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/place.rs"]
mod tests;
