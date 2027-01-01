// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

use freemapper::area::MapArea;
use freemapper::project::{MapKind, init_project};

use super::*;

/// What the stand-in answers to one request.
#[derive(Clone)]
pub(crate) enum Reply {
    Json(u16, &'static str),
    /// With `Retry-After: 1`.
    Later(u16, &'static str),
    /// With this `Retry-After`.
    Wait(u32, u16, &'static str),
    /// A page of something in between.
    Html,
    /// The connection breaks off.
    Drop,
}

pub(crate) const WAITING: Reply = Reply::Json(200, r#"{"status":"waiting"}"#);
pub(crate) const ACCEPTED: Reply = Reply::Json(200, r#"{"status":"accepted","attemptsLeft":5}"#);
pub(crate) const RECEIVED: Reply = Reply::Json(
    200,
    r#"{"status":"received","mapUrl":"https://my.gratic.app/p/1"}"#,
);
pub(crate) const MADE: Reply = Reply::Json(
    201,
    r#"{"status":"received","mapUrl":"https://my.gratic.app/p/1"}"#,
);

pub(crate) struct Seen {
    pub(crate) line: String,
    head: String,
    pub(crate) body: Vec<u8>,
}

/// A stand-in for Gratic on this computer. The last answer of each list repeats.
pub(crate) struct Stub {
    pub(crate) base: String,
    pub(crate) seen: Arc<Mutex<Vec<Seen>>>,
}

impl Stub {
    pub(crate) fn new(asked: &[Reply], sent: &[Reply]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let mut asked: VecDeque<Reply> = asked.iter().cloned().collect();
        let mut sent: VecDeque<Reply> = sent.iter().cloned().collect();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    continue;
                }
                let mut head = String::new();
                loop {
                    let mut next = String::new();
                    if reader.read_line(&mut next).unwrap_or(0) == 0 || next == "\r\n" {
                        break;
                    }
                    head.push_str(&next.to_ascii_lowercase());
                }
                let length = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .map_or(0, |n| n.trim().parse().unwrap());
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let replies = if line.starts_with("POST") {
                    &mut sent
                } else {
                    &mut asked
                };
                log.lock().unwrap().push(Seen {
                    line: line.trim().to_string(),
                    head,
                    body,
                });
                let reply = if replies.len() > 1 {
                    replies.pop_front().unwrap()
                } else {
                    replies.front().cloned().unwrap_or(Reply::Drop)
                };
                let (status, more, text) = match reply {
                    Reply::Json(status, text) => (status, String::new(), text),
                    Reply::Later(status, text) => (status, "Retry-After: 1\r\n".into(), text),
                    Reply::Wait(seconds, status, text) => {
                        (status, format!("Retry-After: {seconds}\r\n"), text)
                    }
                    Reply::Html => (403, String::new(), "<html>sign in</html>"),
                    Reply::Drop => continue,
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n{text}",
                    text.len()
                );
            }
        });
        Self { base, seen }
    }

    fn count(&self, method: &str) -> usize {
        let seen = self.seen.lock().unwrap();
        seen.iter().filter(|s| s.line.starts_with(method)).count()
    }
}

const MAP: &[u8] = b"<map>the map as saved</map>";

fn project(title: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("p");
    let area = MapArea::from_geojson(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/clara-zetkin-schule.geojson"
        ))
        .unwrap(),
    )
    .unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
    let title = title.map(str::to_string);
    init_project(&dir, &area, MapKind::Schoolyard, None, false, date, title).unwrap();
    std::fs::write(map_path(&dir), MAP).unwrap();
    (root, dir)
}

fn en() -> Lang {
    Lang::english()
}

fn nobody() -> Arc<dyn Fn() + Send + Sync> {
    Arc::new(|| {})
}

fn end_of(gratic: &Gratic) -> Status {
    until(gratic, |status| !status.active())
}

pub(crate) fn until(gratic: &Gratic, wanted: impl Fn(&Status) -> bool) -> Status {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let status = gratic.status().unwrap();
        if wanted(&status) {
            return status;
        }
        assert!(Instant::now() < deadline, "still {status:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Sends the map to a stand-in with these answers and returns how it ended.
fn transfer(asked: &[Reply], sent: &[Reply]) -> (Status, Stub) {
    let (_root, dir) = project(None);
    let stub = Stub::new(asked, sent);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(&dir, &en(), nobody()).unwrap();
    (end_of(&gratic), stub)
}

/// Done, with the note of a map that went as its `.omap`.
fn only_the_base_map() -> Status {
    Status::Done(Some(TEXTS.text(&en(), "cli-gratic-only-base", &[])))
}

/// Done, with the note of a map that went as its `.omap`, and why.
fn only_the_base_map_because(id: &str, message: &str) -> Status {
    let base = TEXTS.text(&en(), "cli-gratic-only-base", &[]);
    let why = TEXTS.text(&en(), id, &[("message", v(message))]);
    Status::Done(Some(format!("{base} {why}")))
}

/// A sprint map freemapper can write as `.gratic`: one point symbol, at the school.
fn real_map() -> String {
    let set = MapKind::Sprint.symbol_set(4000);
    let id = set.id_for_code("526").unwrap();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<map xmlns="http://openorienteering.org/apps/mapper/xml/v2" version="9">
<georeferencing scale="4000" declination="5.33" grivation="3.5"><projected_crs id="EPSG"><spec language="PROJ.4">+init=epsg:25833</spec><ref_point x="421612" y="5821735"/></projected_crs></georeferencing>
{}
<barrier>{}<parts count="1" current="0"><part name="p"><objects count="1"><object type="0" symbol="{id}"><coords count="1">0 0;</coords></object></objects></part></parts><templates count="0"/><view>{}</view></barrier>
</map>"#,
        set.colors_xml, set.symbols_xml, set.grid_xml
    )
}

/// Sends the project in `dir` to a stand-in that takes it, and returns how it ended and the body.
fn sent_body(dir: &Path) -> (Status, Vec<u8>) {
    let stub = Stub::new(&[ACCEPTED], &[MADE]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(dir, &en(), nobody()).unwrap();
    let end = end_of(&gratic);
    let body = stub.seen.lock().unwrap().last().unwrap().body.clone();
    (end, body)
}

fn holds(body: &[u8], name: &str) -> bool {
    body.windows(name.len()).any(|w| w == name.as_bytes())
}

#[test]
fn a_map_goes_as_a_gratic_file_with_its_candidate_layers() {
    let (_root, dir) = project(None);
    std::fs::write(map_path(&dir), real_map()).unwrap();
    std::fs::create_dir_all(dir.join("templates")).unwrap();
    std::fs::write(dir.join("templates/candidates-paths.omap"), real_map()).unwrap();
    let (end, body) = sent_body(&dir);
    assert_eq!(end, Status::Done(None));
    assert!(body.starts_with(b"PK"));
    assert!(holds(&body, "gratic.json"));
}

#[test]
fn the_person_is_told_which_layers_did_not_go() {
    let (_root, dir) = project(None);
    std::fs::write(map_path(&dir), real_map()).unwrap();
    std::fs::create_dir_all(dir.join("templates")).unwrap();
    std::fs::write(dir.join("templates/candidates-paths.omap"), "<map").unwrap();
    let (end, _) = sent_body(&dir);
    let Status::Done(Some(note)) = end else {
        panic!("{end:?}");
    };
    assert!(note.contains("Kandidaten: Wege"), "{note}");
}

/// A `.omap` over Gratic's limit for Mapper files still goes when it packs as `.gratic`.
#[test]
fn a_large_map_that_packs_is_not_refused() {
    let (_root, dir) = project(None);
    let padding = " ".repeat(usize::try_from(MAX_MAP_BYTES).unwrap());
    let large = real_map().replace("</map>", &format!("{padding}</map>"));
    std::fs::write(map_path(&dir), large).unwrap();
    let (end, body) = sent_body(&dir);
    assert_eq!(end, Status::Done(None));
    assert!(body.starts_with(b"PK"));
}

fn refused(message: &str) -> Status {
    Status::Failed(format!("Gratic did not take the map: {message}"))
}

fn failed(id: &str) -> Status {
    Status::Failed(TEXTS.text(&en(), id, &[]))
}

#[test]
fn the_link_holds_the_hash_of_the_characters_of_the_code() {
    // The pair from the description of Gratic.
    let code = Code("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".to_string());
    assert_eq!(
        code.in_link(),
        "13d31e961a1ad8ec2f16b10c4c982e0876a878ad6df144566ee1894acb70f9c3"
    );
    let (one, other) = (Code::new().unwrap(), Code::new().unwrap());
    assert_eq!(one.0.len(), 43);
    assert_ne!(one.0, other.0);
}

#[test]
fn the_map_goes_out_once_the_person_has_accepted() {
    let (_root, dir) = project(Some("Clara Zetkin & Söhne"));
    let stub = Stub::new(&[WAITING, WAITING, ACCEPTED], &[MADE]);
    let gratic = Gratic::with_base(&stub.base);
    assert_eq!(gratic.status(), None);
    let woken = Arc::new(Mutex::new(0));
    let counter = Arc::clone(&woken);
    let link = gratic
        .start(&dir, &en(), Arc::new(move || *counter.lock().unwrap() += 1))
        .unwrap();
    // Not a map that can be written as `.gratic`: the `.omap` goes, and the person is told.
    assert_eq!(end_of(&gratic), only_the_base_map());

    let seen = stub.seen.lock().unwrap();
    let lines: Vec<&str> = seen.iter().map(|s| s.line.as_str()).collect();
    assert_eq!(
        lines,
        [
            "GET /api/receive HTTP/1.1",
            "GET /api/receive HTTP/1.1",
            "GET /api/receive HTTP/1.1",
            "POST /api/receive/map?name=Clara%20Zetkin%20%26%20S%C3%B6hne HTTP/1.1",
        ]
    );
    assert_eq!(seen[3].body, MAP);
    let current = gratic.current();
    let code = &current.as_ref().unwrap().code;
    for request in seen.iter() {
        let bearer = format!("authorization: bearer {}\r\n", code.0.to_ascii_lowercase());
        assert!(request.head.contains(&bearer));
        assert!(request.head.contains("user-agent: freemapper/"));
        assert!(!request.line.contains(&code.0));
    }
    // The browser gets the hash only.
    assert_eq!(
        link,
        format!(
            "https://my.gratic.app/receive?app=freemapper#{}",
            code.in_link()
        )
    );
    assert!(!link.contains(&code.0));
    // Sending, then done.
    drop(current);
    let deadline = Instant::now() + Duration::from_secs(5);
    while *woken.lock().unwrap() < 2 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn nothing_is_sent_after_a_cancel() {
    let (_root, dir) = project(None);
    let stub = Stub::new(&[WAITING], &[MADE]);
    let gratic = Gratic::with_base(&stub.base);
    assert!(!gratic.cancel(), "nothing to cancel yet");
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(
        gratic.start(&dir, &en(), nobody()).err().as_deref(),
        Some("A map is already on its way to Gratic.")
    );
    assert!(gratic.cancel());
    assert_eq!(gratic.status(), Some(Status::Cancelled));
    assert!(!gratic.cancel());
    std::thread::sleep(Duration::from_millis(100));
    let asked = stub.count("GET");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stub.count("GET"), asked, "the worker has stopped");
    assert_eq!(stub.count("POST"), 0);
    // A new transfer may start.
    assert!(gratic.start(&dir, &en(), nobody()).is_ok());
}

#[test]
fn the_words_of_gratic_reach_the_person() {
    let closed = Reply::Json(200, r#"{"status":"closed","error":"The time is over."}"#);
    let (end, stub) = transfer(&[WAITING, closed], &[MADE]);
    assert_eq!(end, refused("The time is over."));
    assert_eq!(stub.count("POST"), 0);

    let no_coordinates = Reply::Json(422, "{\"error\":\"No\\u0007 coordinates.\"}");
    let (end, stub) = transfer(&[ACCEPTED], &[no_coordinates]);
    assert_eq!(
        end,
        refused("No coordinates."),
        "without control characters"
    );
    assert_eq!(stub.count("POST"), 1, "the same file is not sent again");

    let unknown = Reply::Json(401, r#"{"error":"No code."}"#);
    assert_eq!(transfer(&[unknown], &[MADE]).0, refused("No code."));
}

#[test]
fn a_busy_gratic_is_asked_again() {
    let busy = Reply::Later(503, r#"{"error":"Busy."}"#);
    let (end, stub) = transfer(&[busy.clone(), ACCEPTED], &[busy.clone(), busy, MADE]);
    assert_eq!(end, only_the_base_map());
    assert_eq!(stub.count("POST"), 3);
}

#[test]
fn a_fault_of_gratic_is_tried_twice_more() {
    let fault = Reply::Json(500, r#"{"error":"A fault."}"#);
    let (end, stub) = transfer(&[ACCEPTED], std::slice::from_ref(&fault));
    assert_eq!(end, refused("A fault."));
    assert_eq!(stub.count("POST"), 3);
    let (end, _) = transfer(&[ACCEPTED], &[fault, MADE]);
    assert_eq!(end, only_the_base_map());
}

#[test]
fn after_a_lost_answer_gratic_is_asked_what_became_of_the_map() {
    // It arrived: it is not sent again.
    let (end, stub) = transfer(&[ACCEPTED, Reply::Html, RECEIVED], &[Reply::Drop]);
    assert_eq!(end, only_the_base_map());
    assert_eq!(stub.count("POST"), 1);
    // It did not: it is.
    let (end, stub) = transfer(&[ACCEPTED], &[Reply::Drop, Reply::Html, MADE]);
    assert_eq!(end, only_the_base_map());
    assert_eq!(stub.count("POST"), 3);
    // It was refused.
    let refusal = Reply::Json(200, r#"{"status":"accepted","error":"Damaged."}"#);
    let (end, _) = transfer(&[ACCEPTED, refusal], &[Reply::Drop]);
    assert_eq!(end, refused("Damaged."));
}

#[test]
fn a_transfer_ends_when_nobody_accepts_or_answers() {
    let (_root, dir) = project(None);
    for (reply, id) in [
        (WAITING, "cli-gratic-not-accepted"),
        (Reply::Html, "cli-gratic-no-answer"),
    ] {
        let stub = Stub::new(&[reply], &[MADE]);
        let mut gratic = Gratic::with_base(&stub.base);
        gratic.pace.person_has = Duration::from_millis(60);
        gratic.start(&dir, &en(), nobody()).unwrap();
        assert_eq!(end_of(&gratic), failed(id));
        assert_eq!(stub.count("POST"), 0);
    }
    // Accepted, but the network is gone afterwards.
    let stub = Stub::new(&[ACCEPTED, Reply::Drop], &[Reply::Drop]);
    let mut gratic = Gratic::with_base(&stub.base);
    gratic.pace.sending_has = Duration::from_millis(60);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(end_of(&gratic), failed("cli-gratic-no-answer"));
}

#[test]
fn a_map_that_cannot_go_is_refused_before_the_browser_opens() {
    let (_root, dir) = project(None);
    let gratic = Gratic::with_base("http://127.0.0.1:9");
    let map = map_path(&dir);
    let file = std::fs::File::create(&map).unwrap();
    file.set_len(MAX_MAP_BYTES).unwrap();
    assert!(check_map(&map, &en()).is_ok(), "the limit itself is fine");
    std::fs::remove_file(&map).unwrap();
    assert_eq!(
        gratic.start(&dir, &en(), nobody()).unwrap_err(),
        "This project has no map yet."
    );
    assert_eq!(gratic.status(), None);
}

#[test]
fn a_map_without_a_title_has_the_name_of_its_file() {
    let (_root, dir) = project(None);
    let mut project = ProjectFile::load(&dir).unwrap();
    let map = map_path(&dir);
    project.title = Some("  ".to_string());
    assert_eq!(map_name(&project, &map).as_deref(), Some("p"));
    project.title = Some("ä".repeat(300));
    assert_eq!(map_name(&project, &map), Some("ä".repeat(200)));
}

#[test]
fn only_a_file_on_its_way_holds_the_program() {
    let (_root, dir) = project(None);
    // The answer to the file never helps, so the transfer stays in the sending step.
    let busy = Reply::Later(503, r#"{"error":"Busy."}"#);
    let stub = Stub::new(&[WAITING, ACCEPTED], &[busy]);
    let gratic = Gratic::with_base(&stub.base);
    assert!(!gratic.sending());
    gratic.start(&dir, &en(), nobody()).unwrap();
    until(&gratic, |status| *status == Status::Sending);
    assert!(gratic.sending());
    assert!(!gratic.cancel(), "a file on its way cannot be called back");
}

#[test]
fn after_a_refused_gratic_file_the_map_goes_as_omap() {
    let refusal = Reply::Json(422, r#"{"error":"Too much."}"#);
    let (_root, dir) = project(None);
    std::fs::write(map_path(&dir), real_map()).unwrap();
    let stub = Stub::new(&[ACCEPTED], &[refusal.clone(), MADE]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(
        end_of(&gratic),
        only_the_base_map_because("cli-gratic-why-refused", "Too much.")
    );
    assert_eq!(stub.count("POST"), 2);
    let body = stub.seen.lock().unwrap().last().unwrap().body.clone();
    assert_eq!(body, real_map().into_bytes());
    // Once only: a refused `.omap` ends the transfer.
    let stub = Stub::new(&[ACCEPTED], &[refusal]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(end_of(&gratic), refused("Too much."));
    assert_eq!(stub.count("POST"), 2);
}

/// Whether a large map packs takes seconds to find out, so the click does not wait for it.
#[test]
fn a_large_map_that_does_not_pack_ends_without_sending() {
    let (_root, dir) = project(None);
    let file = std::fs::File::create(map_path(&dir)).unwrap();
    file.set_len(MAX_MAP_BYTES + 1).unwrap();
    let stub = Stub::new(&[WAITING], &[MADE]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(end_of(&gratic), failed("cli-gratic-too-large"));
    assert_eq!(stub.count("POST"), 0);
}

#[test]
fn a_map_with_a_symbol_freemapper_cannot_write_says_so() {
    let (_root, dir) = project(None);
    let map = real_map().replace(r#"code="526""#, r#"code="526.9""#);
    std::fs::write(map_path(&dir), map).unwrap();
    let (end, _) = sent_body(&dir);
    assert_eq!(end, only_the_base_map_because("cli-gratic-why-symbols", ""));
}

/// The refusal of a `.gratic` file whose answer got lost is learned by asking.
#[test]
fn a_refusal_learned_by_asking_sends_the_omap() {
    let refusal = Reply::Json(200, r#"{"status":"accepted","error":"Damaged."}"#);
    let (_root, dir) = project(None);
    std::fs::write(map_path(&dir), real_map()).unwrap();
    let stub = Stub::new(&[ACCEPTED, refusal], &[Reply::Drop, MADE]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(
        end_of(&gratic),
        only_the_base_map_because("cli-gratic-why-refused", "Damaged.")
    );
    let body = stub.seen.lock().unwrap().last().unwrap().body.clone();
    assert_eq!(body, real_map().into_bytes());
}

/// After the answer to the `.omap` got lost, Gratic may still name the refusal of the file
/// before it: the `.omap` is sent once more, which never makes a second map.
#[test]
fn a_lost_answer_to_the_fallback_is_tried_once_more() {
    let too_much = Reply::Json(422, r#"{"error":"Too much."}"#);
    let stale = Reply::Json(200, r#"{"status":"accepted","error":"Too much."}"#);
    let damaged = Reply::Json(422, r#"{"error":"Damaged."}"#);
    for (sent, expected) in [
        (
            vec![too_much.clone(), Reply::Drop, MADE],
            only_the_base_map_because("cli-gratic-why-refused", "Too much."),
        ),
        (
            vec![too_much.clone(), Reply::Drop, damaged],
            refused("Damaged."),
        ),
        (vec![too_much, Reply::Drop], refused("Too much.")),
    ] {
        let (_root, dir) = project(None);
        std::fs::write(map_path(&dir), real_map()).unwrap();
        let stub = Stub::new(&[ACCEPTED, stale.clone()], &sent);
        let gratic = Gratic::with_base(&stub.base);
        gratic.start(&dir, &en(), nobody()).unwrap();
        assert_eq!(end_of(&gratic), expected);
        assert_eq!(stub.count("POST"), 3);
    }
}

/// What `ask` makes of one answer.
fn asked(reply: Reply) -> State {
    let stub = Stub::new(&[reply], &[]);
    let gratic = Gratic::with_base(&stub.base);
    gratic.service.ask(&Code::new().unwrap())
}

#[test]
fn an_answer_that_names_a_time_means_busy() {
    let reply = Reply::Wait(7, 429, r#"{"error":"Slow down."}"#);
    assert!(matches!(asked(reply), State::Busy(7)));
}

/// A fault of the server does not end the transfer; its words about the request do.
#[test]
fn only_an_error_below_500_ends_the_transfer() {
    let error = r#"{"error":"No."}"#;
    assert!(matches!(asked(Reply::Json(499, error)), State::Over(m) if m == "No."));
    assert!(matches!(asked(Reply::Json(500, error)), State::Unknown));
    assert!(matches!(asked(Reply::Json(503, error)), State::Unknown));
}

#[test]
fn an_answer_of_some_kilobytes_is_read() {
    let long = format!(r#"{{"status":"waiting","more":"{}"}}"#, "x".repeat(4000));
    let reply = Reply::Json(200, Box::leak(long.into_boxed_str()));
    assert!(matches!(asked(reply), State::Waiting));
}

#[test]
fn a_person_has_ten_minutes_to_accept() {
    assert_eq!(PACE.person_has, Duration::from_secs(600));
}

/// A pause that would end past the time the person has is not waited out.
#[test]
fn a_pause_beyond_the_limit_ends_the_wait_at_once() {
    let (_root, dir) = project(None);
    let stub = Stub::new(&[WAITING], &[MADE]);
    let mut gratic = Gratic::with_base(&stub.base);
    gratic.pace.ask_every = Duration::from_secs(30);
    gratic.start(&dir, &en(), nobody()).unwrap();
    assert_eq!(end_of(&gratic), failed("cli-gratic-not-accepted"));
    assert_eq!(stub.count("GET"), 1);
}

/// The file is not sent again before the time Gratic names; one past the limit ends it.
#[test]
fn a_time_to_wait_beyond_the_limit_ends_the_sending() {
    let busy = Reply::Wait(3600, 503, r#"{"error":"Busy."}"#);
    let (end, stub) = transfer(&[ACCEPTED], &[busy]);
    assert_eq!(end, refused("Busy."));
    assert_eq!(stub.count("POST"), 1);
}

#[test]
fn a_map_that_cannot_be_read_is_not_said_to_be_missing() {
    let path = Path::new("a\0b");
    let error = std::fs::metadata(path).unwrap_err();
    assert_eq!(
        check_map(path, &en()),
        Err(TEXTS.text(&en(), "cli-gratic-unreadable", &[("error", v(error))]))
    );
}
