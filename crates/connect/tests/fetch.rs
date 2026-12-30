//! Reading public web pages, against a small server on this machine.
#![allow(clippy::unwrap_used)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use growthos_connect::fetch::Fetch;
use growthos_domain::Clock;
use growthos_domain::pages::{Link, MOST_PAGES, NotRead, Page, Pages, Visit};
use time::OffsetDateTime;
use time::macros::datetime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const NOW: OffsetDateTime = datetime!(2026-12-29 14:00 UTC);
const SITE: &str = "shop.example";
/// More than a page may have.
const TOO_LONG: usize = 2 * 1024 * 1024 + 1;

struct Still;

impl Clock for Still {
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

type Asked = Arc<Mutex<Vec<String>>>;

/// Answers by the path that is asked for, and remembers all that was asked.
async fn answer(mut stream: TcpStream, asked: Asked) {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        let mut part = [0; 1024];
        let Ok(size @ 1..) = stream.read(&mut part).await else {
            return;
        };
        request.extend_from_slice(&part[..size]);
    }
    let request = String::from_utf8(request).unwrap();
    let path = request.split(' ').nth(1).unwrap().to_owned();
    asked.lock().unwrap().push(request);
    let html = "HTTP/1.1 200 OK\r\nContent-Type: Text/HTML; charset=utf-8\r\n";
    let head = match path.as_str() {
        "/" => {
            // The script is not over, because this is no XHTML.
            let page = "<title>Shop</title><a href=prices>Welcome</a><script/>hidden";
            format!("{html}Content-Length: {}\r\n\r\n{page}", page.len())
        },
        "/links" => {
            let page = "<a href='/linked?a=b#d'>One</a><a href=/moved>Two</a>";
            format!("{html}Content-Length: {}\r\n\r\n{page}", page.len())
        }
        "/gone" => {
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: 12\r\n\r\n<b>g\u{202e}one\n\u{1}"
                .to_owned()
        }
        "/other-page" => {
            "HTTP/1.1 200 OK\r\nContent-Type: application/xhtml+xml\r\nContent-Length: 12\r\n\r\n<p>Hello</p>"
                .to_owned()
        }
        "/moved" => "HTTP/1.1 302 Found\r\nLocation: /secret\r\nContent-Length: 0\r\n\r\n".to_owned(),
        "/moved-away" => {
            "HTTP/1.1 301 Moved\r\nLocation: http://169.254.169.254/keys\r\nContent-Length: 0\r\n\r\n"
                .to_owned()
        }
        "/picture" => {
            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 3\r\n\r\npng".to_owned()
        }
        "/moved-to-code" => {
            "HTTP/1.1 302 Found\r\nLocation: javascript:pay()\r\nContent-Length: 0\r\n\r\n".to_owned()
        }
        "/moved-to-letters" => {
            "HTTP/1.1 302 Found\r\nLocation: /café#there\r\nContent-Length: 0\r\n\r\n".to_owned()
        }
        // Short enough as it is written, and too long with the name of the site before it.
        "/moved-far" => format!(
            "HTTP/1.1 302 Found\r\nLocation: /{}\r\nContent-Length: 0\r\n\r\n",
            "a".repeat(1_990)
        ),
        "/long-kind" => format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/{}\r\nContent-Length: 1\r\n\r\na",
            "a".repeat(2_000)
        ),
        "/packed" => format!("{html}Content-Encoding: gzip\r\nContent-Length: 2\r\n\r\nxx"),
        "/other-letters" => {
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=shift_jis\r\nContent-Length: 1\r\n\r\na"
                .to_owned()
        }
        // As long as it may be, and each letter becomes more when it is read.
        "/swells" => {
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=latin1\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(&vec![0xe9; TOO_LONG - 1]).await;
            return;
        }
        // As much as goes through, without end.
        "/endless" => {
            let _ = stream.write_all(format!("{html}\r\n").as_bytes()).await;
            while stream.write_all(&[b'a'; 64 * 1024]).await.is_ok() {}
            return;
        }
        "/silent" => {
            tokio::time::sleep(Duration::from_secs(60)).await;
            return;
        }
        // It says nothing about its length, and the last byte is one too many.
        "/long" | "/longest" => {
            let size = TOO_LONG - usize::from(path == "/longest");
            format!("{html}Connection: close\r\n\r\n{}", "a".repeat(size))
        }
        // A byte now and then, without end.
        "/slow" => {
            let _ = stream.write_all(format!("{html}\r\n").as_bytes()).await;
            while stream.write_all(b"a").await.is_ok() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            return;
        }
        "/new" => format!("{html}Location: /other\r\nContent-Length: 3\r\n\r\nnew"),
        _ => format!("{html}Content-Length: 2\r\n\r\nok"),
    };
    let _ = stream.write_all(head.as_bytes()).await;
}

struct Web {
    fetch: Fetch,
    asked: Asked,
}

impl Web {
    async fn new(patience: Duration) -> Self {
        let asked = Asked::default();
        // On every address of this machine, so that a page that should be out of reach would answer.
        let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let remember = asked.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, remember.clone()));
            }
        });
        let server = SocketAddr::from(([127, 0, 0, 1], port));
        let inside = SocketAddr::from(([127, 0, 0, 2], port));
        let names = [
            (SITE, vec![server]),
            ("inside.example", vec![inside]),
            ("both.example", vec![server, inside]),
            ("nobody.example", vec![]),
        ];
        let fetch = Fetch::for_test(Arc::new(Still), server, names, patience).unwrap();
        Self { fetch, asked }
    }

    async fn read(&self, address: &str) -> Result<Page, NotRead> {
        let mut visit = visit();
        // As if a page had pointed to it.
        if let Ok(mut address) = reqwest::Url::parse(address) {
            address.set_fragment(None);
            visit.found([address.into()]);
        }
        self.fetch.read(&mut visit, address).await
    }

    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

fn visit() -> Visit {
    let sites = [
        SITE,
        "inside.example",
        "both.example",
        "nobody.example",
        "127.0.0.2",
    ];
    Visit::new(sites.map(str::to_owned).to_vec())
}

async fn web() -> Web {
    Web::new(Duration::from_secs(10)).await
}

#[tokio::test]
async fn fetch_reads_a_page_of_a_site_on_the_list() {
    let web = web().await;
    let page = web.read("http://SHOP.example/#prices").await.unwrap();
    let expected = Page {
        address: "http://shop.example/".to_owned(),
        status: 200,
        moved_to: None,
        kind: Some("text/html".to_owned()),
        title: Some("Shop".to_owned()),
        text: Some("Welcome".to_owned()),
        links: vec![Link {
            text: "Welcome".to_owned(),
            address: "http://shop.example/prices".to_owned(),
        }],
        at: NOW,
    };
    assert_eq!(page, expected);
    let gone = web.read("http://shop.example/gone").await.unwrap();
    // Only a page of HTML is taken apart.
    assert_eq!(
        (gone.status, gone.text.as_deref()),
        (404, Some("<b>gone\n"))
    );
    let page = web.read("http://shop.example/other-page").await.unwrap();
    assert_eq!(page.text.as_deref(), Some("Hello"));
    let picture = web.read("http://shop.example/picture").await.unwrap();
    assert_eq!(
        (picture.kind.as_deref(), picture.text),
        (Some("image/png"), None)
    );
    // It says who it is, and nothing about where it comes from.
    let asked = web.asked()[0].to_lowercase();
    assert!(asked.contains("user-agent: growthos\r\n"));
    assert!(!asked.contains("cookie") && !asked.contains("referer") && !asked.contains("prices"));
}

#[tokio::test]
async fn fetch_reads_no_site_that_is_not_on_the_list() {
    let web = web().await;
    for address in [
        "http://other.example/",
        "http://www.shop.example/",
        "http://shop.example.other.example/",
        "http://shop.example./",
        "http://example/",
    ] {
        assert_eq!(
            web.read(address).await,
            Err(NotRead::NotOnTheList),
            "{address}"
        );
    }
    assert_eq!(web.asked(), [""; 0]);
}

#[tokio::test]
async fn fetch_reads_no_machine_that_is_not_public() {
    let web = web().await;
    for address in ["http://inside.example/", "http://both.example/"] {
        assert_eq!(
            web.read(address).await,
            Err(NotRead::NotPublic),
            "{address}"
        );
    }
    assert_eq!(web.asked(), [""; 0]);
}

#[tokio::test]
async fn fetch_takes_only_the_address_of_a_web_page() {
    let web = web().await;
    let long = format!("http://shop.example/{}", "a".repeat(2_000));
    for address in [
        "",
        "shop.example",
        "/etc/passwd",
        "file:///etc/passwd",
        "ftp://shop.example/",
        "https://shop.example/",
        "http://shop.example:8080/",
        "http://owner@shop.example/",
        "http://:word@shop.example/",
        // Numbers in all the ways to write them. The list of this test even names the first.
        "http://127.0.0.2/",
        "http://127.2/",
        "http://2130706434/",
        "http://0x7f.0.0.2/",
        "http://[::1]/",
        "http://[::ffff:127.0.0.2]/",
        &long,
    ] {
        assert_eq!(
            web.read(address).await,
            Err(NotRead::NoAddress),
            "{address}"
        );
    }
    assert_eq!(web.asked(), [""; 0]);
}

/// The one that the program uses reads only with encryption.
#[tokio::test]
async fn fetch_reads_nothing_without_encryption() {
    let fetch = Fetch::new(Arc::new(Still)).unwrap();
    let read = fetch.read(&mut visit(), "http://shop.example/").await;
    assert_eq!(read, Err(NotRead::NoAddress));
}

#[tokio::test]
async fn fetch_goes_nowhere_that_a_page_points_to() {
    let web = web().await;
    for (from, to) in [
        ("/moved", "http://shop.example/secret"),
        ("/moved-away", "http://169.254.169.254/keys"),
    ] {
        let page = web
            .read(&format!("http://shop.example{from}"))
            .await
            .unwrap();
        assert_eq!(page.moved_to.as_deref(), Some(to));
        assert_eq!(web.asked().len(), 1, "{from}");
    }
    for (from, to) in [
        ("moved-to-code", None),
        ("moved-far", None),
        ("moved-to-letters", Some("http://shop.example/caf%C3%A9")),
    ] {
        let page = web
            .read(&format!("http://shop.example/{from}"))
            .await
            .unwrap();
        assert_eq!((page.status, page.moved_to.as_deref()), (302, to), "{from}");
    }
    let page = web.read("http://shop.example/new").await.unwrap();
    assert_eq!(
        (page.status, page.moved_to),
        (200, None),
        "it is still here"
    );
}

#[tokio::test]
async fn fetch_stops_at_a_page_that_is_too_long() {
    let web = web().await;
    let page = web.read("http://shop.example/longest").await.unwrap();
    assert_eq!(page.text.unwrap().len(), TOO_LONG - 1);
    // Without the limit on what is taken in, the last one would go on until there is no patience left.
    for path in ["long", "swells", "endless"] {
        let page = web.read(&format!("http://shop.example/{path}")).await;
        assert_eq!(page, Err(NotRead::TooLong), "{path}");
    }
}

/// Wrong letters would look like a mistake of the site.
#[tokio::test]
async fn fetch_gives_no_text_that_it_cannot_read() {
    let web = web().await;
    for path in ["packed", "other-letters"] {
        let page = web
            .read(&format!("http://shop.example/{path}"))
            .await
            .unwrap();
        assert_eq!((page.status, page.text), (200, None), "{path}");
        assert_eq!(page.kind.as_deref(), Some("text/html"));
    }
    let page = web.read("http://shop.example/long-kind").await.unwrap();
    assert_eq!((page.kind, page.text), (None, None));
}

/// Machines of clouds have such settings. The test runs again in a program that has them.
#[test]
fn fetch_goes_through_no_proxy_of_this_machine() {
    let mut again = std::process::Command::new(std::env::current_exe().unwrap());
    again.args(["--exact", "fetch_reads_a_page_of_a_site_on_the_list"]);
    for name in [
        "http_proxy",
        "HTTP_PROXY",
        "https_proxy",
        "HTTPS_PROXY",
        "all_proxy",
        "ALL_PROXY",
    ] {
        again.env(name, "http://127.0.0.1:9");
    }
    let again = again
        .env_remove("no_proxy")
        .env_remove("NO_PROXY")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&again.stdout);
    assert!(
        again.status.success() && said.contains("1 passed"),
        "{said}"
    );
}

#[tokio::test]
async fn fetch_does_not_wait_for_long() {
    let web = Web::new(Duration::from_millis(300)).await;
    for path in ["/silent", "/slow"] {
        let address = format!("http://shop.example{path}");
        let page = web.read(&address);
        let page = tokio::time::timeout(Duration::from_secs(5), page).await;
        assert_eq!(page.unwrap(), Err(NotRead::NoAnswer), "{path}");
    }
    let nobody = web.read("http://nobody.example/").await;
    assert_eq!(nobody, Err(NotRead::NoAnswer));
}

/// An agent that read something private, or was told so by a page, could otherwise write words into an address.
#[tokio::test]
async fn fetch_opens_no_address_that_no_page_points_to() {
    let web = web().await;
    let mut visit = visit();
    for path in ["linked", "?said=words", "?", "moved"] {
        let address = format!("http://shop.example/{path}");
        let page = web.fetch.read(&mut visit, &address).await;
        assert_eq!(page, Err(NotRead::NotFound), "{path}");
    }
    assert!(web.asked().is_empty());
    // The front page needs nobody to point to it.
    let page = web.fetch.read(&mut visit, "http://both.example/").await;
    assert_eq!(page, Err(NotRead::NotPublic));
    visit.found(["http://shop.example/links".to_owned()]);
    for path in ["", "links", "linked?a=b#c", "moved", "secret"] {
        let address = format!("http://shop.example/{path}");
        web.fetch.read(&mut visit, &address).await.unwrap();
    }
    // Another page of the same name is another address.
    let page = web
        .fetch
        .read(&mut visit, "http://shop.example/linked?a=c")
        .await;
    assert_eq!(page, Err(NotRead::NotFound));
}

#[tokio::test]
async fn fetch_reads_only_so_many_pages_in_one_step() {
    let web = web().await;
    let mut visit = visit();
    // One that is refused counts as well.
    let refused = web.fetch.read(&mut visit, "http://other.example/").await;
    assert_eq!(refused, Err(NotRead::NotOnTheList));
    assert_eq!(MOST_PAGES, 40);
    for _ in 1..MOST_PAGES {
        web.fetch
            .read(&mut visit, "http://shop.example/")
            .await
            .unwrap();
    }
    for _ in 0..2 {
        let more = web.fetch.read(&mut visit, "http://shop.example/").await;
        assert_eq!(more, Err(NotRead::TooMany));
    }
    assert_eq!(web.asked().len(), MOST_PAGES as usize - 1);
}
