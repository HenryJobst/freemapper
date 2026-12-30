// SPDX-License-Identifier: AGPL-3.0-or-later

//! `freemapper share` over HTTP, as the app, a browser and the page on the desktop speak to it.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

mod isolation;
use isolation::isolated;

use serde_json::{Value, json};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/clara-zetkin-schule.geojson"
);

/// A project folder with a map, a template and files nobody may fetch.
struct Project {
    root: tempfile::TempDir,
    dir: PathBuf,
}

impl Project {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("folder");
        let dir = root.path().join("Schule Süd");
        let made = isolated(Command::new(env!("CARGO_BIN_EXE_freemapper")))
            .arg("init")
            .arg(&dir)
            .args(["--geojson", FIXTURE])
            .output()
            .expect("init");
        assert!(made.status.success(), "{made:?}");
        let project = Self { root, dir };
        project.put("Größe 2.omap", "old");
        project.put("templates/slope.png", "slope");
        project.put("Größe 2.omap.bak", "backup");
        project
    }

    fn put(&self, path: &str, content: &str) {
        let path = self.dir.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, content).expect("file");
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir.join(path)).expect("file")
    }
}

/// A running `freemapper share` on 127.0.0.1.
struct Share {
    child: Child,
    /// The page on the desktop.
    desktop: String,
    /// `http://<address>/` of the tablet's server.
    tablet: String,
    code: String,
    agent: ureq::Agent,
}

impl Share {
    fn start(dir: &Path) -> Self {
        let mut child = isolated(Command::new(env!("CARGO_BIN_EXE_freemapper")))
            .env("FREEMAPPER_LANG", "en")
            .arg("share")
            .arg(dir)
            .args(["--no-browser", "--address", "127.0.0.1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("share");
        let stdout = child.stdout.take().expect("stdout");
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            // Read to the end, or the program would stop at a full pipe.
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        let Ok(desktop) = receiver.recv_timeout(Duration::from_secs(20)) else {
            let _ = child.kill();
            panic!("freemapper share printed no address");
        };
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into();
        let mut share = Self {
            child,
            desktop,
            tablet: String::new(),
            code: String::new(),
            agent,
        };
        let state = share.state();
        share.tablet = format!("http://{}/", state["address"].as_str().expect("address"));
        share.code = state["code"].as_str().expect("code").to_owned();
        share
    }

    fn get(&self, url: &str) -> (u16, Vec<u8>) {
        let mut response = self.agent.get(url).call().expect("an answer");
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .read_to_end(&mut body)
            .expect("the body");
        (response.status().as_u16(), body)
    }

    fn post(&self, url: &str, body: &[u8]) -> (u16, Value) {
        let mut response = self
            .agent
            .post(url)
            .header("content-type", "application/json")
            .send(body)
            .expect("an answer");
        let text = response.body_mut().read_to_string().expect("the body");
        let status = response.status().as_u16();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn state(&self) -> Value {
        let (status, body) = self.get(&format!("{}api/state", self.desktop));
        assert_eq!(status, 200);
        serde_json::from_slice(&body).expect("json")
    }

    fn exchange(&self, code: &str) -> (u16, Value) {
        let body = json!({ "code": code }).to_string();
        self.post(&format!("{}code", self.tablet), body.as_bytes())
    }

    /// The address below the token, taken as the app does.
    fn base(&self) -> String {
        let (status, answer) = self.exchange(&self.code);
        assert_eq!(status, 200);
        let token = answer["token"].as_str().expect("token");
        assert_eq!(token.len(), 32);
        format!("{}{token}/", self.tablet)
    }

    fn info(&self, base: &str) -> Value {
        let (status, body) = self.get(&format!("{base}info"));
        assert_eq!(status, 200);
        serde_json::from_slice(&body).expect("json")
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A return as the app packs it, for a tablet that fetched what `info` names.
fn packed(info: &Value, files: &[(&str, &str)]) -> Vec<u8> {
    let bases: serde_json::Map<String, Value> = info["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|f| {
            let path = f["path"].as_str().expect("path").to_owned();
            (path, f["sha256"].clone())
        })
        .collect();
    let header = json!({
        "protocol": 1,
        "project_id": info["project"]["id"],
        "bases": bases,
    })
    .to_string();
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in [("return.json", &*header)].iter().chain(files) {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("entry");
        zip.write_all(content.as_bytes()).expect("content");
    }
    zip.finish().expect("zip").into_inner()
}

#[test]
fn a_tablet_fetches_the_project_and_nothing_else() {
    let project = Project::new();
    let share = Share::start(&project.dir);
    assert_eq!(share.state()["connected"], Value::Null);
    let base = share.base();
    let info = share.info(&base);
    assert_eq!(info["protocol"], 1);
    assert_eq!(info["program"], env!("CARGO_PKG_VERSION"));
    assert_eq!(info["project"]["name"], "Schule Süd");
    assert_eq!(
        info["project"]["id"],
        project.read("data/transfer-id").trim()
    );
    let paths: Vec<&str> = info["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|f| f["path"].as_str().expect("path"))
        .collect();
    assert_eq!(paths, ["Größe 2.omap", "templates/slope.png"]);

    let file = |path: &str| share.get(&format!("{base}file/{path}"));
    assert_eq!(file("Gr%C3%B6%C3%9Fe%202.omap"), (200, b"old".to_vec()));
    assert_eq!(file("templates/slope.png"), (200, b"slope".to_vec()));
    for hidden in [
        "freemapper.toml",
        "data/transfer-id",
        "Gr%C3%B6%C3%9Fe%202.omap.bak",
        "templates/..%2Ffreemapper.toml",
        "%2E%2E/x.omap",
        "%2Fetc%2Fhosts",
    ] {
        assert_eq!(file(hidden).0, 404, "{hidden}");
    }
    let state = share.state();
    assert!(state["connected"].is_string());
    assert_eq!(state["files_sent"], 2);
}

#[test]
fn the_browser_gets_the_project_as_a_zip_and_sends_files_that_replace_nothing() {
    let project = Project::new();
    let share = Share::start(&project.dir);
    let base = share.base();
    let (status, page) = share.get(&base);
    assert_eq!(status, 200);
    assert!(String::from_utf8_lossy(&page).contains("project.zip"));
    let (status, bytes) = share.get(&format!("{base}project.zip"));
    assert_eq!(status, 200);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a ZIP");
    assert_eq!(zip.len(), 2);
    let mut map = String::new();
    zip.by_name("Schule Süd/Größe 2.omap")
        .expect("the map")
        .read_to_string(&mut map)
        .expect("content");
    assert_eq!(map, "old");
    assert_eq!(share.state()["files_sent"], 2);

    let upload = format!("{base}upload?name=");
    let (status, answer) = share.post(&format!("{upload}Gr%C3%B6%C3%9Fe%202.omap"), b"new");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["files"][0]["action"], "beside");
    assert_eq!(project.read("Größe 2.omap"), "old");
    let (_, answer) = share.post(&format!("{upload}track.gpx"), b"track");
    assert_eq!(answer["files"][0]["action"], "stored");
    assert_eq!(project.read("track.gpx"), "track");
    let (status, answer) = share.post(&format!("{upload}..%2Fx.gpx"), b"x");
    assert_eq!((status, &answer["code"]), (400, &json!("not-accepted")));
    assert!(!project.root.path().join("x.gpx").exists());
}

#[test]
fn the_token_guards_the_project_and_the_desktop_page_has_its_own() {
    let project = Project::new();
    let share = Share::start(&project.dir);
    assert_eq!(share.code.len(), 6, "{}", share.code);
    assert!(share.code.bytes().all(|b| b.is_ascii_digit()));
    let base = share.base();
    // The desktop page takes no request that changes something without its own origin.
    assert_eq!(
        share.post(&format!("{}api/state", share.desktop), b"{}").0,
        403
    );
    let wrong = format!("{}{}/", share.tablet, "0".repeat(32));
    for path in ["", "info", "project.zip", "file/templates/slope.png"] {
        assert_eq!(share.get(&format!("{wrong}{path}")).0, 404, "{path}");
        assert_eq!(
            share.get(&format!("{}{path}", share.desktop)).0 == 200,
            path.is_empty()
        );
    }
    assert_eq!(share.get(&format!("{base}api/state")).0, 404);
    assert_eq!(share.get(&format!("{base}qr.svg")).0, 404);

    // The page that asks for the code works without the token, and does not give it away.
    let token = base
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .expect("token");
    for path in ["", "assets/code.js", "assets/share.css", "code-texts"] {
        let (status, body) = share.get(&format!("{}{path}", share.tablet));
        assert_eq!(status, 200, "{path}");
        assert!(!body.is_empty(), "{path}");
        let body = String::from_utf8_lossy(&body);
        assert!(
            !body.contains(token) && !body.contains(&share.code),
            "{path}"
        );
    }
    let (status, svg) = share.get(&format!("{}qr.svg", share.desktop));
    assert_eq!(status, 200);
    assert!(svg.starts_with(b"<svg"));
}

#[test]
fn five_wrong_codes_lock_the_exchange_also_for_the_right_one() {
    let project = Project::new();
    let share = Share::start(&project.dir);
    let wrong = if share.code == "000000" {
        "000001"
    } else {
        "000000"
    };
    for _ in 0..5 {
        assert_eq!(share.state()["locked"], false);
        let (status, answer) = share.exchange(wrong);
        assert_eq!((status, &answer["code"]), (403, &json!("wrong")));
    }
    let (status, answer) = share.exchange(&share.code);
    assert_eq!((status, &answer["code"]), (429, &json!("locked")));
    assert_eq!(answer.get("token"), None);
    assert_eq!(share.state()["locked"], true);
}

#[test]
fn a_return_is_applied_and_shown_on_the_desktop() {
    let project = Project::new();
    project.put("notes.omap", "<map");
    let share = Share::start(&project.dir);
    let base = share.base();
    let info = share.info(&base);
    let sent = packed(&info, &[("templates/new.gpx", "track")]);
    let (status, answer) = share.post(&format!("{base}return"), &sent);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["state"], "applied");
    assert_eq!(answer["files"][0]["path"], "templates/new.gpx");
    assert_eq!(answer["files"][0]["action"], "stored");
    assert_eq!(answer["lines"][0], "templates/new.gpx: new.");
    assert_eq!(project.read("templates/new.gpx"), "track");
    let name = answer["return"].as_str().expect("name");
    assert_eq!(
        project.read(&format!("returns/{name}/templates/new.gpx")),
        "track"
    );
    let (status, again) = share.get(&format!("{base}return/{name}"));
    assert_eq!(status, 200);
    let again: Value = serde_json::from_slice(&again).expect("json");
    assert_eq!(again["files"], answer["files"]);
    assert_eq!(share.get(&format!("{base}return/none")).0, 404);
    assert_eq!(
        share.state()["returns"][0]["lines"][0],
        "templates/new.gpx: new."
    );

    let mut other = info.clone();
    other["project"]["id"] = json!("0".repeat(32));
    let (status, answer) = share.post(&format!("{base}return"), &packed(&other, &[]));
    assert_eq!((status, &answer["code"]), (409, &json!("other-project")));
    let (status, answer) = share.post(&format!("{base}return"), &sent[..sent.len() / 2]);
    assert_eq!((status, &answer["code"]), (400, &json!("damaged")));
}

#[test]
fn a_return_waits_for_a_run_and_survives_the_end_of_the_share() {
    let project = Project::new();
    let share = Share::start(&project.dir);
    let base = share.base();
    let info = share.info(&base);
    // The lock of a live run, as another process writes it.
    let lock = project.dir.join(".freemapper-run.lock");
    std::fs::write(&lock, r#"{"pid":1,"started":1,"who":"cli"}"#).expect("lock");
    let send = |name: &str| {
        let sent = packed(&info, &[(name, "track")]);
        let (status, answer) = share.post(&format!("{base}return"), &sent);
        assert_eq!(status, 202, "{answer}");
        assert_eq!(answer["state"], "waiting");
        assert_ne!(answer["lines"][0], serde_json::Value::Null, "{answer}");
        answer["return"].as_str().expect("name").to_owned()
    };
    let first = send("a.gpx");
    // It stands behind the first one, and the share knows it all the same.
    let second = send("b.gpx");
    assert_eq!(share.get(&format!("{base}return/{second}")).0, 202);
    assert!(!project.dir.join("a.gpx").exists());
    std::fs::remove_file(&lock).expect("the lock goes");
    let deadline = Instant::now() + Duration::from_secs(20);
    while share.get(&format!("{base}return/{first}")).0 != 200 {
        assert!(Instant::now() < deadline, "the return is not applied");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(project.read("a.gpx"), "track");

    // One that still waits when the share ends goes in with the next share.
    std::fs::write(&lock, r#"{"pid":1,"started":1,"who":"cli"}"#).expect("lock");
    send("c.gpx");
    drop(share);
    std::fs::remove_file(&lock).expect("the lock goes");
    let _next = Share::start(&project.dir);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !project.dir.join("c.gpx").exists() {
        assert!(Instant::now() < deadline, "the return is not applied");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn two_shares_listen_on_different_ports() {
    let (a, b) = (Project::new(), Project::new());
    let (a, b) = (Share::start(&a.dir), Share::start(&b.dir));
    assert_ne!(a.tablet, b.tablet);
    // The port people know, or one of the next twenty. Other programs may hold some of them.
    for share in [&a, &b] {
        let port = share.tablet.trim_end_matches('/').rsplit(':').next();
        let port: u16 = port.and_then(|p| p.parse().ok()).expect("a port");
        assert!((8770..=8790).contains(&port), "{port}");
    }
    a.base();
    b.base();
}

#[test]
fn a_folder_without_a_project_and_a_public_address_are_refused() {
    let empty = tempfile::tempdir().expect("folder");
    let project = Project::new();
    for (dir, address) in [(empty.path(), "127.0.0.1"), (&project.dir, "8.8.8.8")] {
        let output = isolated(Command::new(env!("CARGO_BIN_EXE_freemapper")))
            .arg("share")
            .arg(dir)
            .args(["--no-browser", "--address", address])
            .output()
            .expect("share");
        assert_eq!(output.status.code(), Some(1), "{address}");
        assert!(output.stdout.is_empty());
    }
    assert!(!empty.path().join("data").exists());
}
