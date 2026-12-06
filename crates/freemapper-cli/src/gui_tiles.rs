// SPDX-License-Identifier: AGPL-3.0-or-later

//! The base map of the native window: tiles that load in the background and wait as decoded
//! pixels for the drawing. Where the pictures come from is a `TileSource`, so the tests need no
//! network.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::tiles::TileProxy;

/// Zoom, column and row of a tile.
pub(crate) type Key = (i32, i64, i64);

/// Longest side of a picture that counts as a tile.
const MAX_SIDE: u32 = 1024;
/// Tiles kept before the ones of other zoom levels are dropped.
const MAX_CACHED: usize = 600;
/// A tile that could not be had is asked for again after this long, when it is looked at.
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// OpenStreetMap asks for at most two connections.
const WORKERS: usize = 2;

/// A tile picture as the drawing needs it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// Where the tiles come from: the PNG bytes of one tile.
pub(crate) trait TileSource: Send + Sync {
    fn fetch(&self, key: Key) -> Option<Vec<u8>>;
}

/// The tiles of OpenStreetMap, fetched like the ones of the browser page: with the identifying
/// `User-Agent`, at most two connections at once and kept for as long as OpenStreetMap allows.
pub(crate) struct ProxySource {
    proxy: TileProxy,
    runtime: tokio::runtime::Runtime,
}

impl ProxySource {
    pub(crate) fn new() -> std::io::Result<Self> {
        Self::with_proxy(TileProxy::new())
    }

    fn with_proxy(proxy: TileProxy) -> std::io::Result<Self> {
        Ok(Self {
            proxy,
            runtime: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()?,
        })
    }
}

impl TileSource for ProxySource {
    fn fetch(&self, (z, x, y): Key) -> Option<Vec<u8>> {
        let tile = self.runtime.block_on(self.proxy.get(
            &z.to_string(),
            &x.to_string(),
            &format!("{y}.png"),
        ));
        tile.ok().map(|tile| tile.bytes)
    }
}

/// What the map knows of one tile.
#[derive(Debug, Clone)]
pub(crate) enum TileState {
    /// Asked for, not here yet.
    Pending,
    /// Could not be had or is no tile; it is asked for again only after a while.
    Failed,
    Ready(Arc<Picture>),
}

/// The pixels of a PNG or JPEG tile; `None` when it is no picture of either kind or too large for
/// a tile.
pub(crate) fn decode(bytes: &[u8]) -> Option<Picture> {
    let format = image::guess_format(bytes).ok()?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return None;
    }
    let (width, height) = image::ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .ok()?;
    if width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let rgba = image::load_from_memory_with_format(bytes, format)
        .ok()?
        .into_rgba8();
    Some(Picture {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

/// Tiles in the background.
pub(crate) struct Basemap {
    shared: Arc<Shared>,
    retry_after: Duration,
}

struct Shared {
    tiles: Mutex<HashMap<Key, TileState>>,
    /// When the failed tiles failed.
    failed: Mutex<HashMap<Key, Instant>>,
    queue: Mutex<Vec<Key>>,
    wake_workers: Condvar,
    closed: AtomicBool,
    arrived: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Basemap {
    pub(crate) fn new(source: Arc<dyn TileSource>) -> Self {
        let shared = Arc::new(Shared {
            tiles: Mutex::new(HashMap::new()),
            failed: Mutex::new(HashMap::new()),
            queue: Mutex::new(Vec::new()),
            wake_workers: Condvar::new(),
            closed: AtomicBool::new(false),
            arrived: Mutex::new(None),
        });
        for _ in 0..WORKERS {
            let (shared, source) = (Arc::clone(&shared), Arc::clone(&source));
            std::thread::spawn(move || work(&shared, source.as_ref()));
        }
        Self {
            shared,
            retry_after: RETRY_AFTER,
        }
    }

    /// What is to be redrawn when a tile arrives.
    pub(crate) fn on_arrival(&self, redraw: Arc<dyn Fn() + Send + Sync>) {
        *self.shared.arrived.lock().unwrap() = Some(redraw);
    }

    /// The tile, and a request for it if nobody asked yet.
    pub(crate) fn tile(&self, key: Key) -> TileState {
        let mut tiles = self.shared.tiles.lock().unwrap();
        if let Some(state) = tiles.get(&key) {
            let again = matches!(state, TileState::Failed)
                && (self.shared.failed.lock().unwrap().get(&key))
                    .is_some_and(|at| at.elapsed() >= self.retry_after);
            if !again {
                return state.clone();
            }
        }
        tiles.insert(key, TileState::Pending);
        drop(tiles);
        self.shared.queue.lock().unwrap().push(key);
        self.shared.wake_workers.notify_one();
        TileState::Pending
    }

    /// Drops the tiles of other zoom levels than `zoom` and the one above it when too many are
    /// kept.
    pub(crate) fn prune(&self, zoom: i32) {
        let mut tiles = self.shared.tiles.lock().unwrap();
        if tiles.len() > MAX_CACHED {
            tiles.retain(|key, _| key.0 == zoom || key.0 + 1 == zoom);
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.shared.tiles.lock().unwrap().len()
    }
}

/// A worker: takes the newest request, the one that is on the screen now, until the map is gone.
fn work(shared: &Shared, source: &dyn TileSource) {
    loop {
        let key = {
            let mut queue = shared.queue.lock().unwrap();
            loop {
                if shared.closed.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(key) = queue.pop() {
                    break key;
                }
                // The timeout covers a wake-up that came before the wait.
                queue = shared
                    .wake_workers
                    .wait_timeout(queue, Duration::from_millis(200))
                    .unwrap()
                    .0;
            }
        };
        let state = source
            .fetch(key)
            .and_then(|bytes| decode(&bytes))
            .map_or(TileState::Failed, |picture| {
                TileState::Ready(Arc::new(picture))
            });
        if matches!(state, TileState::Failed) {
            shared.failed.lock().unwrap().insert(key, Instant::now());
        }
        shared.tiles.lock().unwrap().insert(key, state);
        let redraw = shared.arrived.lock().unwrap().clone();
        if let Some(redraw) = redraw {
            redraw();
        }
    }
}

impl Drop for Basemap {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        self.shared.wake_workers.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::io::Cursor;
    use std::time::{Duration, Instant};

    use super::*;

    fn png(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(colour));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    /// Serves a red tile for every key but the ones that are to fail; counts the requests.
    #[derive(Default)]
    struct Fake {
        fail: HashSet<Key>,
        calls: Mutex<Vec<Key>>,
    }

    impl TileSource for Fake {
        fn fetch(&self, key: Key) -> Option<Vec<u8>> {
            self.calls.lock().unwrap().push(key);
            (!self.fail.contains(&key)).then(|| png(2, 2, [255, 0, 0, 255]))
        }
    }

    fn wait_for(basemap: &Basemap, key: Key) -> TileState {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let state = basemap.tile(key);
            if !matches!(state, TileState::Pending) {
                return state;
            }
            assert!(Instant::now() < deadline, "the tile did not arrive");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A server on this computer that answers every request with `body` and keeps what it was
    /// asked.
    fn stub_server(body: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut request = Vec::new();
                let mut chunk = [0_u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => request.extend_from_slice(&chunk[..n]),
                    }
                }
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&request).into_owned());
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nCache-Control: max-age=3600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        (url, requests)
    }

    #[test]
    fn the_real_source_asks_for_the_tile_and_names_freemapper() {
        let (url, requests) = stub_server(png(2, 2, [1, 2, 3, 255]));
        let source = ProxySource::with_proxy(TileProxy::with_base(&url)).unwrap();

        let bytes = source.fetch((3, 1, 2)).expect("the tile");

        assert!(decode(&bytes).is_some());
        let asked = requests.lock().unwrap();
        assert!(asked[0].starts_with("GET /3/1/2.png "), "{}", asked[0]);
        assert!(
            asked[0].to_lowercase().contains("user-agent: freemapper/"),
            "{}",
            asked[0]
        );
    }

    #[test]
    fn the_real_source_has_no_tile_for_an_address_that_is_none() {
        let (url, requests) = stub_server(png(2, 2, [1, 2, 3, 255]));
        let source = ProxySource::with_proxy(TileProxy::with_base(&url)).unwrap();

        assert!(source.fetch((3, -1, 2)).is_none());
        assert!(requests.lock().unwrap().is_empty());
    }

    #[test]
    fn a_png_becomes_rgba_pixels() {
        let picture = decode(&png(2, 3, [10, 20, 30, 255])).expect("a picture");
        assert_eq!((picture.width, picture.height), (2, 3));
        assert_eq!(picture.rgba.len(), 2 * 3 * 4);
        assert_eq!(&picture.rgba[..4], &[10, 20, 30, 255]);
    }

    #[test]
    fn a_jpeg_becomes_rgba_pixels_too() {
        // The aerial photo services answer in JPEG.
        let image = image::RgbImage::from_pixel(4, 4, image::Rgb([200, 100, 50]));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Jpeg)
            .unwrap();

        let picture = decode(&bytes).expect("a picture");

        assert_eq!((picture.width, picture.height), (4, 4));
        // JPEG is lossy: the colour is close, and opaque.
        assert!(
            (i32::from(picture.rgba[0]) - 200).abs() < 12,
            "{:?}",
            &picture.rgba[..4]
        );
        assert_eq!(picture.rgba[3], 255);
    }

    #[test]
    fn a_picture_of_another_format_is_no_tile() {
        let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::WebP)
            .unwrap();
        assert!(decode(&bytes).is_none());
    }

    #[test]
    fn bytes_that_are_no_picture_are_no_tile() {
        assert!(decode(b"<html>429 too many requests</html>").is_none());
    }

    #[test]
    fn a_picture_that_is_too_large_for_a_tile_is_refused() {
        assert!(decode(&png(MAX_SIDE + 1, 1, [0, 0, 0, 255])).is_none());
    }

    #[test]
    fn a_tile_is_pending_and_then_ready() {
        let basemap = Basemap::new(Arc::new(Fake::default()));
        assert!(matches!(basemap.tile((3, 1, 2)), TileState::Pending));
        match wait_for(&basemap, (3, 1, 2)) {
            TileState::Ready(picture) => assert_eq!(&picture.rgba[..4], &[255, 0, 0, 255]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_tile_is_fetched_once_however_often_it_is_asked_for() {
        let source = Arc::new(Fake::default());
        let basemap = Basemap::new(source.clone());
        for _ in 0..5 {
            basemap.tile((3, 1, 2));
        }
        wait_for(&basemap, (3, 1, 2));
        basemap.tile((3, 1, 2));
        assert_eq!(source.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_tile_that_fails_is_not_asked_for_again() {
        let source = Arc::new(Fake {
            fail: HashSet::from([(3, 1, 2)]),
            ..Fake::default()
        });
        let basemap = Basemap::new(source.clone());
        assert!(matches!(wait_for(&basemap, (3, 1, 2)), TileState::Failed));
        basemap.tile((3, 1, 2));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(source.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_tile_that_failed_is_asked_for_again_after_a_while() {
        let source = Arc::new(Fake {
            fail: HashSet::from([(3, 1, 2)]),
            ..Fake::default()
        });
        let mut basemap = Basemap::new(source.clone());
        assert_eq!(basemap.retry_after, RETRY_AFTER);
        assert!(matches!(wait_for(&basemap, (3, 1, 2)), TileState::Failed));

        // The wait is over: only this one look asks again. A short wait instead would let a
        // stalled test thread ask a third time while it polls.
        basemap.retry_after = Duration::ZERO;
        assert!(matches!(basemap.tile((3, 1, 2)), TileState::Pending));
        basemap.retry_after = RETRY_AFTER;
        wait_for(&basemap, (3, 1, 2));

        assert_eq!(source.calls.lock().unwrap().len(), 2);
    }

    #[test]
    fn the_window_is_told_when_a_tile_arrives() {
        let basemap = Basemap::new(Arc::new(Fake::default()));
        let told = Arc::new(Mutex::new(0_u32));
        let counter = told.clone();
        basemap.on_arrival(Arc::new(move || *counter.lock().unwrap() += 1));
        basemap.tile((3, 1, 2));
        wait_for(&basemap, (3, 1, 2));
        let deadline = Instant::now() + Duration::from_secs(10);
        while *told.lock().unwrap() == 0 {
            assert!(Instant::now() < deadline, "nobody was told");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn too_many_tiles_drop_the_ones_of_far_zoom_levels() {
        let basemap = Basemap::new(Arc::new(Fake::default()));
        for x in 0..MAX_CACHED as i64 {
            basemap.tile((8, x, 0));
        }
        basemap.tile((9, 0, 0));
        basemap.tile((12, 0, 0));
        // A worker that still holds a tile would store it again after the pruning.
        for x in 0..MAX_CACHED as i64 {
            wait_for(&basemap, (8, x, 0));
        }
        wait_for(&basemap, (9, 0, 0));
        wait_for(&basemap, (12, 0, 0));

        basemap.prune(9);

        // Level 9 is shown and level 8 is the parent that stands in while it loads.
        let tiles = basemap.shared.tiles.lock().unwrap();
        assert!(tiles.contains_key(&(8, 0, 0)));
        assert!(tiles.contains_key(&(9, 0, 0)));
        assert!(!tiles.contains_key(&(12, 0, 0)));
    }

    #[test]
    fn few_tiles_are_all_kept() {
        let basemap = Basemap::new(Arc::new(Fake::default()));
        basemap.tile((12, 0, 0));
        basemap.tile((9, 0, 0));

        basemap.prune(9);

        assert_eq!(basemap.len(), 2);
    }

    #[test]
    fn a_basemap_that_is_dropped_stops_its_workers() {
        let source = Arc::new(Fake::default());
        let basemap = Basemap::new(source.clone());
        let shared = Arc::downgrade(&basemap.shared);
        drop(basemap);
        let deadline = Instant::now() + Duration::from_secs(10);
        while shared.strong_count() > 0 {
            assert!(Instant::now() < deadline, "the workers still hold it");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
