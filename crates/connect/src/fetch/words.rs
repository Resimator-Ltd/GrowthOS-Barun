//! What a person can read on a page, and where it points to.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use growthos_domain::pages::{Link, MOST_LINKS};
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use reqwest::Url;

use super::LONGEST_ADDRESS;

/// So long one page may take. An ordinary one of 2 MB takes a tenth of a second, but a tag with very many
/// attributes takes minutes.
const PATIENCE: Duration = Duration::from_secs(2);
/// So many bytes are read before it looks at the time again.
const PIECE: usize = 4_096;

/// The words of a page. Whether they can be seen is not known, because nothing is drawn.
#[derive(Default)]
pub(super) struct Words {
    pub title: Option<String>,
    pub text: Option<String>,
    pub links: Vec<Link>,
}

/// Reads a page, or nothing when that takes too long. Nothing in it is run, and nothing it names is loaded.
/// In XHTML a tag can close itself. It works without a pause, so it needs a thread of its own.
pub(super) fn of(mut source: &str, address: &Url, is_xhtml: bool) -> Option<Words> {
    let began = Instant::now();
    let reader = Reader {
        state: RefCell::new(State {
            base: address.clone(),
            has_base: false,
            title: String::new(),
            has_title: false,
            text: String::new(),
            tag_at: None,
            link_end: None,
            links: Vec::new(),
            seen: HashMap::new(),
            link: None,
            inside: None,
            is_xhtml,
            drawings: 0,
        }),
    };
    let input = BufferQueue::default();
    let tokenizer = Tokenizer::new(reader, TokenizerOpts::default());
    while !source.is_empty() {
        if began.elapsed() > PATIENCE {
            return None;
        }
        let (piece, rest) = source.split_at(source.ceil_char_boundary(PIECE));
        input.push_back(StrTendril::from(piece));
        // It only stops early for a script that is to be run, and none is.
        let _ = tokenizer.feed(&input);
        source = rest;
    }
    tokenizer.end();
    let mut state = tokenizer.sink.state.into_inner();
    state.end_link();
    let title = one_line(&state.title);
    Some(Words {
        title: (!title.is_empty()).then_some(title),
        text: Some(lines(&state.text)),
        links: state.links,
    })
}

struct Reader {
    state: RefCell<State>,
}

struct State {
    /// What addresses on the page are short for. The first `base` of the page says it.
    base: Url,
    has_base: bool,
    /// Of the first one, as in a browser.
    title: String,
    has_title: bool,
    text: String,
    /// Where in the text the last tag stood that does not end the line.
    tag_at: Option<usize>,
    /// Where in the text the last link ended.
    link_end: Option<usize>,
    links: Vec<Link>,
    /// Where each address stands among the links.
    seen: HashMap<String, usize>,
    /// The link that is open, and where its words begin in the text.
    link: Option<(String, usize)>,
    /// The element whose content is no HTML.
    inside: Option<Raw>,
    is_xhtml: bool,
    /// So many drawings and formulas are open. In them a tag can close itself too, and a title is not that of
    /// the page.
    drawings: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Raw {
    Title,
    /// Words in a field to write in.
    Field,
    /// For the machine only.
    Hidden,
}

/// What the tokenizer has to know about an element that holds no HTML.
fn raw(name: &str) -> Option<(Raw, RawKind)> {
    Some(match name {
        "title" => (Raw::Title, RawKind::Rcdata),
        "textarea" => (Raw::Field, RawKind::Rcdata),
        "script" => (Raw::Hidden, RawKind::ScriptData),
        "style" | "iframe" | "noembed" | "noframes" | "xmp" => (Raw::Hidden, RawKind::Rawtext),
        _ => return None,
    })
}

/// Whether words before and after it are in one line.
fn is_in_line(name: &str) -> bool {
    matches!(
        name,
        "a" | "abbr"
            | "b"
            | "bdi"
            | "bdo"
            | "cite"
            | "code"
            | "data"
            | "del"
            | "dfn"
            | "em"
            | "font"
            | "i"
            | "ins"
            | "kbd"
            | "label"
            | "mark"
            | "q"
            | "s"
            | "samp"
            | "small"
            | "span"
            | "strike"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "u"
            | "var"
            | "wbr"
    )
}

/// Whether it stands apart from the words beside it, on the page only by its place or a line through it.
fn is_apart(name: &str) -> bool {
    matches!(name, "del" | "ins" | "s" | "strike" | "sub" | "sup")
}

/// Whether it holds no HTML, but a drawing or a formula.
fn is_drawing(name: &str) -> bool {
    matches!(name, "svg" | "math")
}

impl State {
    fn add(&mut self, words: &str) {
        // Before anything is compared with its neighbours, because nobody sees these signs between them.
        let words = &*seen(words);
        match self.inside {
            Some(Raw::Hidden) => {}
            Some(Raw::Title) => self.title.push_str(words),
            Some(Raw::Field) | None => {
                let is_digit = |one: Option<char>| one.is_some_and(char::is_numeric);
                // Two numbers beside each other must not become a third one (R-16).
                if self.tag_at == Some(self.text.len())
                    && is_digit(self.text.chars().next_back())
                    && is_digit(words.chars().next())
                {
                    self.text.push(' ');
                }
                // In the source a new line is only a space.
                let words = words.chars();
                self.text
                    .extend(words.map(|one| if one.is_whitespace() { ' ' } else { one }));
            }
        }
    }

    fn tag(&mut self, tag: &Tag) -> TokenSinkResult<()> {
        let name = &*tag.name;
        if tag.kind == TagKind::EndTag {
            self.inside = None;
            match name {
                "a" => self.end_link(),
                _ if is_drawing(name) => self.drawings = self.drawings.saturating_sub(1),
                _ => {}
            }
        }
        if !is_in_line(name) {
            self.text.push('\n');
        } else if is_apart(name) {
            self.text.push(' ');
        } else if name != "wbr" {
            self.tag_at = Some(self.text.len());
        }
        if tag.kind == TagKind::EndTag {
            return TokenSinkResult::Continue;
        }
        let is_closed =
            tag.self_closing && (self.is_xhtml || self.drawings > 0 || is_drawing(name));
        match name {
            _ if is_drawing(name) && !is_closed => self.drawings += 1,
            // The first one counts, also when nothing can be made of it, as in a browser.
            "base" if !self.has_base && tag.attrs.iter().any(|one| &*one.name.local == "href") => {
                self.has_base = true;
                if let Some(base) = self.address(tag) {
                    self.base = base;
                }
            }
            "a" | "area" => {
                self.end_link();
                if self.link_end == Some(self.text.len()) {
                    self.text.push(' ');
                }
                if let Some(mut to) = self.address(tag) {
                    to.set_fragment(None);
                    self.link = Some((to.into(), self.text.len()));
                }
                if name == "area" || is_closed {
                    self.end_link();
                }
            }
            _ => {}
        }
        match raw(name) {
            _ if is_closed => TokenSinkResult::Continue,
            Some((Raw::Title, _)) if self.drawings > 0 => TokenSinkResult::Continue,
            Some((inside, kind)) => {
                let is_second = inside == Raw::Title && self.has_title;
                self.has_title |= inside == Raw::Title;
                self.inside = Some(if is_second { Raw::Hidden } else { inside });
                TokenSinkResult::RawData(kind)
            }
            None => TokenSinkResult::Continue,
        }
    }

    /// Where a tag points to, when that is on the web.
    fn address(&self, tag: &Tag) -> Option<Url> {
        let to = tag
            .attrs
            .iter()
            .find(|one| matches!(&*one.name.local, "href" | "xlink:href"))?;
        let to = self.base.join(&to.value).ok()?;
        let fits = matches!(to.scheme(), "http" | "https") && to.as_str().len() <= LONGEST_ADDRESS;
        fits.then_some(to)
    }

    fn end_link(&mut self) {
        let Some((address, from)) = self.link.take() else {
            return;
        };
        self.link_end = Some(self.text.len());
        let text = one_line(self.text.get(from..).unwrap_or_default());
        if let Some(link) = self
            .seen
            .get(&address)
            .and_then(|at| self.links.get_mut(*at))
        {
            // A picture often leads to the same page as the words after it.
            if link.text.is_empty() {
                link.text = text;
            }
        } else if self.links.len() < MOST_LINKS {
            self.seen.insert(address.clone(), self.links.len());
            self.links.push(Link { text, address });
        }
    }
}

impl TokenSink for Reader {
    type Handle = ();

    fn process_token(&self, token: Token, _: u64) -> TokenSinkResult<()> {
        let mut state = self.state.borrow_mut();
        match token {
            Token::TagToken(tag) => return state.tag(&tag),
            Token::CharacterTokens(words) => state.add(&words),
            _ => {}
        }
        TokenSinkResult::Continue
    }

    /// Whether `<![CDATA[` begins words here. In HTML it is a comment.
    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        let state = self.state.borrow();
        state.is_xhtml || state.drawings > 0
    }
}

/// Whether nobody can see it, although a model reads it, or it turns around the words after it. The two signs that
/// join letters, or keep them apart, are not among them, because some languages are written with them.
fn is_unseen(one: char) -> bool {
    one.is_control()
        || matches!(
            one,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'
                | '\u{200e}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3164}'
                // Not the last of these. It makes a picture of the sign before it.
                | '\u{fe00}'..='\u{fe0e}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

/// Without the signs that nobody can see. One that stands between words becomes a space.
pub(super) fn seen(words: &str) -> String {
    let shown = words.chars().filter_map(|one| match one {
        '\n' | '\r' | '\t' => Some(one),
        _ if one.is_control() && one.is_whitespace() => Some(' '),
        _ => (!is_unseen(one)).then_some(one),
    });
    shown.collect()
}

fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Without empty lines, and with one space where there were several.
fn lines(text: &str) -> String {
    let lines = text.lines().map(one_line).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: &str) -> Words {
        read_as(source, false)
    }

    fn read_as(source: &str, is_xhtml: bool) -> Words {
        let address = Url::parse("https://shop.example/a/b").unwrap();
        of(source, &address, is_xhtml).unwrap()
    }

    fn links(source: &str) -> Vec<(String, String)> {
        let links = read(source).links.into_iter();
        links.map(|link| (link.text, link.address)).collect()
    }

    #[test]
    fn fetch_gives_the_words_that_a_person_reads() {
        let words = read(
            "<!doctype html><html><head><title> Our\n prices &amp; more </title>
             <style>p > a { color: red }</style><script>if (a </b) { '<p>no</p>' }</script></head>
             <body><!-- no --><h1>Prices</h1><p>One   check\n costs <b>&euro;5</b>.<p>Two<br>cost less
             <span>a</span><strong>b</strong><noembed>no</noembed><noframes>no</noframes><xmp>no</xmp>
             <textarea>Your <b>words</b></textarea><iframe><p>no</iframe><ul><li>a<li>b</ul>end",
        );
        assert_eq!(words.title.as_deref(), Some("Our prices & more"));
        let text = "Prices\nOne check costs €5.\nTwo\ncost less ab\nYour <b>words</b>\na\nb\nend";
        assert_eq!(words.text.as_deref(), Some(text));
    }

    #[test]
    fn fetch_gives_each_link_once_and_in_full() {
        let source = "<a href=c>One <i>more</i></a> <a href='/d#top'>D</a><a href=/d>again</a>
             <a href=https://other.example>Other</a><a href='mailto:a@b.example'>m</a><a name=x>x</a>
             <a href='javascript:pay()'>j</a><a href='http://['>broken</a><area href=//map.example/m>
             <A HREF=e>not closed <a href=f>f";
        let expected = [
            ("One more", "https://shop.example/a/c"),
            ("D", "https://shop.example/d"),
            ("Other", "https://other.example/"),
            ("", "https://map.example/m"),
            ("not closed", "https://shop.example/a/e"),
            ("f", "https://shop.example/a/f"),
        ];
        assert_eq!(
            links(source),
            expected.map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        let long = format!("<a href=/{}>long</a>", "a".repeat(2_000));
        assert_eq!(links(&long), []);
        // Words after a link are not its own, and nor are those after an area.
        let ends =
            "<a href=c>One</a> after<area href=/m>map<a href=/i><img></a><a href=/i>Words</a>";
        let expected = [("One", "a/c"), ("", "m"), ("Words", "i")];
        let expected = expected.map(|(a, b)| (a.to_owned(), format!("https://shop.example/{b}")));
        assert_eq!(links(ends), expected);
        let named = "<base target=x><base href=/y/><a href=z>z</a>";
        assert_eq!(links(named)[0].1, "https://shop.example/y/z");
        let unusable = "<base href='http://['><base href=/y/><a href=z>z</a>";
        assert_eq!(links(unusable)[0].1, "https://shop.example/a/z");
        let based = "<base href=/x/><base href=/y/><a href=z>z</a>";
        assert_eq!(links(based)[0].1, "https://shop.example/x/z");
    }

    /// Each of these takes far more than ten seconds when nobody looks at the time.
    #[test]
    fn fetch_gives_up_on_a_page_that_is_made_to_take_long() {
        let attributes: String = (0..250_000).map(|one| format!("a{one} ")).collect();
        let address = Url::parse("https://shop.example/").unwrap();
        let began = Instant::now();
        assert!(of(&format!("<p {attributes}>"), &address, false).is_none());
        assert!(began.elapsed() < PATIENCE * 3);
    }

    #[test]
    fn fetch_does_not_put_long_addresses_together() {
        let long = "b".repeat(1_000_000);
        let source = format!("<base href='/{long}'>{}", "<a href=x>".repeat(100_000));
        assert_eq!(links(&source)[0].1, "https://shop.example/a/x");
        let nearly = "b".repeat(1_900);
        let source = format!("<base href='/{nearly}/'><a href={}>", "x".repeat(100));
        assert_eq!(links(&source), []);
    }

    #[test]
    fn fetch_goes_on_after_a_tag_that_closes_itself() {
        let source = "<p>before<script src='a.js'/><title/><a href='/x'/><p>after <a href=b>b</a>";
        let words = read_as(source, true);
        assert_eq!(words.text.as_deref(), Some("before\nafter b"));
        assert_eq!(words.links.len(), 2);
        assert_eq!(words.links[0].text, "");
        // In HTML it does not close itself.
        assert_eq!(read(source).text.as_deref(), Some("before"));

        let drawing = "<title>Shop</title><svg><title/><style/><title>Cart</title><svg/></svg>
             <p>after<svg/><script/>hidden";
        let words = read(drawing);
        assert_eq!(words.title.as_deref(), Some("Shop"));
        assert_eq!(words.text.as_deref(), Some("Cart\nafter"));
    }

    #[test]
    fn fetch_leaves_out_signs_that_nobody_sees() {
        let words = read("<title>a\u{1}b</title>c\u{7f}\u{2}d");
        assert_eq!(words.title.as_deref(), Some("ab"));
        assert_eq!(words.text.as_deref(), Some("cd"));
    }

    #[test]
    fn fetch_leaves_out_what_turns_words_around_or_hides_some() {
        let odd = "a\u{202e}b\u{200b}c\u{2066}d\u{e0049}\u{e0067}e\u{feff}f\u{ad}g\u{61c}h&#x202e;";
        let words = read(&format!("<title>{odd}</title><a href=x>{odd}</a>"));
        assert_eq!(words.title.as_deref(), Some("abcdefgh"));
        assert_eq!(words.text.as_deref(), Some("abcdefgh"));
        assert_eq!(words.links[0].text, "abcdefgh");
        for one in [
            '\u{115f}',
            '\u{180b}',
            '\u{2060}',
            '\u{206f}',
            '\u{2800}',
            '\u{3164}',
            '\u{fe00}',
            '\u{fe0e}',
            '\u{ffa0}',
            '\u{1d173}',
        ] {
            assert_eq!(
                read(&format!("a{one}b")).text.as_deref(),
                Some("ab"),
                "{one:?}"
            );
        }
        // Persian and some pictures are written with these.
        let joined = "\u{645}\u{6cc}\u{200c}\u{62e} \u{1f469}\u{200d}\u{1f4bb} \u{2764}\u{fe0f}";
        assert_eq!(read(joined).text.as_deref(), Some(joined));
    }

    #[test]
    fn r16_fetch_makes_no_number_out_of_two() {
        for (source, expected) in [
            ("€19<sup>99</sup> a month", "€19 99 a month"),
            ("<s>€49</s><strong>€29</strong>", "€49 €29"),
            ("<del>10</del><ins>8</ins> seats", "10 8 seats"),
            ("10<sup>2</sup>", "10 2"),
            ("x<sub>n</sub>5", "x n 5"),
            ("<span>19</span><span>99</span>", "19 99"),
            ("<b>19</b>99", "19 99"),
            ("<a href=/a>One</a><a href=/b>Two</a>", "One Two"),
            ("<span>19</span>&#8203;<span>99</span>", "19 99"),
            ("<b>19</b>&shy;99", "19 99"),
            ("<b>19</b>\u{200e}99", "19 99"),
            ("<a href=/a>1</a>&#8203;<a href=/b>2</a>", "1 2"),
            ("19\u{b}99", "19 99"),
            // These are one number, or one word.
            ("1<span>,</span>000", "1,000"),
            ("1&#48;0", "100"),
            ("1000<wbr>000", "1000000"),
            ("<b>W</b>elcome", "Welcome"),
        ] {
            assert_eq!(read(source).text.as_deref(), Some(expected), "{source}");
        }
    }

    #[test]
    fn fetch_takes_the_first_title_and_reads_on_after_a_formula() {
        let words = read("<title>A</title><svg><title>B</title></svg><title>C</title>end");
        assert_eq!(words.title.as_deref(), Some("A"));
        assert_eq!(words.text.as_deref(), Some("B\nend"));
        let words = read("<title>A</title><math><title/></math><p>after");
        assert_eq!(words.title.as_deref(), Some("A"));
        assert_eq!(words.text.as_deref(), Some("after"));
        let drawn = read("<svg><text><![CDATA[a < b]]></text><a xlink:href='/x'>c</a></svg>");
        assert_eq!(drawn.text.as_deref(), Some("a < b\nc"));
        assert_eq!(drawn.links[0].address, "https://shop.example/x");
        let marked = "<p><![CDATA[a < b]]></p>";
        assert_eq!(read_as(marked, true).text.as_deref(), Some("a < b"));
    }

    #[test]
    fn fetch_takes_only_so_many_links() {
        let source: String = (0..=MOST_LINKS)
            .map(|one| format!("<a href={one}>"))
            .collect();
        assert_eq!(links(&source).len(), 1_000);
    }

    #[test]
    fn fetch_reads_a_broken_page_to_its_end() {
        for source in [
            "",
            "<",
            "<title>never closed",
            "<script>never closed",
            "<a href='",
            "&",
            "</a>",
        ] {
            let words = read(source);
            assert!(words.links.is_empty(), "{source}");
        }
        assert_eq!(read("<p>a<title>t").title.as_deref(), Some("t"));
    }
}
