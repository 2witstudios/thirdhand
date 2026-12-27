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
            // An empty frame, and one written out in the page around it, are that page's own work.
            (Site::Untold, Some(around)) if ["about:blank", "about:srcdoc"].contains(&bare(address)) => {
                around.site.clone()
            }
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

/// An address without what comes after `#` or `?`.
fn bare(address: &str) -> &str {
    address.split(['#', '?']).next().unwrap_or("")
}

impl Site {
    /// Whose the page with this address is. It has to be written as browsers write addresses down; whatever
    /// isn't, can't be told.
    pub fn of(address: &str) -> Site {
        let Some((scheme, rest)) = address.split_once(':') else { return Site::Untold };
        match scheme {
            // It is made by the website whose address it has in it.
            "blob" if rest.starts_with("http") => Site::of(rest),
            "http" => Site::host(rest, "80"),
            "https" => Site::host(rest, "443"),
            // Anyone can write one of these.
            "about" | "data" | "blob" | "javascript" | "view-source" | "filesystem" | "" => Site::Untold,
            s if s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-.".contains(&b)) => {
                Site::Local
            }
            _ => Site::Untold,
        }
    }

    /// Where a browser goes when somebody types this. Nothing unless that can be told: anything else may be
    /// searched for, or be completed to something else.
    pub(crate) fn typed(text: &str) -> Option<Site> {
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
                Some(p) if p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) => {
                    return None;
                }
                p => p.filter(|p| *p != usual),
            };
            let within = |s: &str, extra: &[u8]| {
                s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || extra.contains(&b))
            };
            let named = || within(host, b"-_") && !host.is_empty();
            let numbered = host.strip_prefix('[').and_then(|h| h.strip_suffix(']'));
            let sound = match numbered {
                Some(number) => within(number, b":.") && !number.is_empty(),
                None => {
                    host.split('.').all(|part| !part.is_empty() && within(part, b"-_"))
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
            Site::Untold => "a website that can't be told",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(name: &str) -> Site {
        Site::Host(name.to_owned())
    }

    #[test]
    fn whose_an_address_is() {
        for (address, site) in [
            ("https://github.com/a/b?c#d", "github.com"),
            ("http://github.com", "github.com"),
            ("https://github.com:443/", "github.com"),
            ("http://github.com:443/", "github.com:443"),
            ("http://localhost:8080/", "localhost:8080"),
            ("https://ana:secret@example.com/", "example.com"),
            ("https://bank.example.com:x@evil.example.com/", "evil.example.com"),
            ("https://bank.example.com@evil.example.com:8443/@github.com", "evil.example.com:8443"),
            ("https://evil.example.com/https://bank.example.com", "evil.example.com"),
            ("https://evil.example.com?@bank.example.com", "evil.example.com"),
            ("https://evil.example.com#@bank.example.com", "evil.example.com"),
            // "gіthub.com" with a letter that isn't an i.
            ("https://xn--gthub-n4a.com/", "xn--gthub-n4a.com"),
            ("https://ana.github.io/", "ana.github.io"),
            ("https://[::1]:3000/", "[::1]:3000"),
            ("https://[2001:db8::1]/", "[2001:db8::1]"),
            ("http://192.0.2.1/", "192.0.2.1"),
            ("blob:https://example.com/5e1f", "example.com"),
            // Another name to the browser, so another site here.
            ("https://www.example.com/", "www.example.com"),
        ] {
            assert_eq!(Site::of(address), host(site), "{address}");
        }
    }

    #[test]
    fn whose_it_cannot_be_told() {
        for address in [
            "",
            "github.com",
            "about:blank",
            "about:srcdoc",
            "data:text/html,https://github.com/",
            "blob:null/5e1f",
            "blob:blob:https://github.com/",
            "https:/github.com",
            "https:github.com",
            "https:///github.com",
            "https://",
            "https://:443/",
            "https://github.com:/",
            "https://github.com:99999999/",
            "https://github.com:4x/",
            "https://gіthub.com/",
            "https://GitHub.com/",
            "HTTPS://github.com/",
            " https://github.com/",
            "https://git hub.com/",
            "https://github.com\\@evil.example.com/",
            "https://github..com/",
            "https://github.com./",
            "https://[::1/",
            "https://[]/",
            "https://%67ithub.com/",
            "javascript:https://github.com",
            "view-source:https://github.com/",
            "sch eme:x",
        ] {
            assert_eq!(Site::of(address), Site::Untold, "{address}");
        }
        for address in ["file:///docs/https://github.com", "app://bundle/index.html", "net-error://web/"] {
            assert_eq!(Site::of(address), Site::Local, "{address}");
        }
    }

    #[test]
    fn where_what_is_typed_leads() {
        for (text, to) in [
            ("https://github.com/a", Some("github.com")),
            ("github.com/a?b=c", Some("github.com")),
            ("bank.example.com@evil.example.com", Some("evil.example.com")),
            ("github.com:8080", None),
            ("github", None),
            ("GitHub.com", None),
            ("what is github.com", None),
            ("https://bank.example.com\\@evil.example.com", None),
            ("file:///docs/a.html", None),
            ("javascript:alert(1)", None),
            ("", None),
        ] {
            assert_eq!(Site::typed(text), to.map(host), "{text}");
        }
    }

    #[test]
    fn a_frame_has_its_own_and_those_around_it() {
        let shop = Place::page("https://shop.example.com/", None);
        let pay = Place::page("https://pay.example.net/", Some(&shop));
        assert_eq!(pay.sites(), [&host("pay.example.net"), &host("shop.example.com")]);
        // A frame of the same site in one of another: all of them, each once.
        let back = Place::page("https://shop.example.com/", Some(&pay));
        assert_eq!(back.sites(), [&host("shop.example.com"), &host("pay.example.net")]);
        // Written by the page around it.
        for own in ["about:srcdoc", "about:blank", "about:blank#x"] {
            assert_eq!(Place::page(own, Some(&shop)).sites(), [&host("shop.example.com")], "{own}");
            assert_eq!(Place::page(own, None).sites(), [&Site::Untold], "{own}");
        }
        // Still loading, or anyone's.
        for other in ["", "data:text/html,Hi", "about:other"] {
            assert_eq!(Place::page(other, Some(&shop)).sites()[0], &Site::Untold, "{other}");
        }
        assert!(Place::App.sites().is_empty() && !Place::App.is_page());
        assert_ne!(Place::page("", None), Place::App);
    }
}
