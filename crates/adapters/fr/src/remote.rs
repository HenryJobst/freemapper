// SPDX-License-Identifier: AGPL-3.0-or-later

//! A LAZ file on a server, read part by part with byte ranges, so that only what a map needs of
//! a COPC tile is downloaded.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{ByteRange, Fetcher, get_range_with_retries};

/// The bytes asked for at a time.
pub const BLOCK: u64 = 1 << 20;

/// The blocks kept: the header at the start, the hierarchy at the end and the chunks being read.
const KEPT: usize = 8;

/// The LAS 1.4 header, and the header of an extended record behind the points.
const LAS_HEADER: u64 = 375;
const EVLR_HEADER: u64 = 60;

/// The most extended records a file may name.
const MAX_EVLRS: u32 = 100;

/// A file of `len` bytes at `url`.
pub struct Remote<'a> {
    fetcher: &'a dyn Fetcher,
    url: &'a str,
    len: u64,
    block: u64,
    at: u64,
    blocks: VecDeque<(u64, Vec<u8>)>,
    /// Why a request failed: `Read` can only say that it did.
    failed: &'a RefCell<Option<FetchError>>,
}

fn bytes(fetcher: &dyn Fetcher, url: &str, start: u64, len: u64) -> Result<Vec<u8>, FetchError> {
    get_range_with_retries(fetcher, url, ByteRange::From { start, len })
}

fn number(bytes: &[u8], at: usize) -> u64 {
    let mut le = [0; 8];
    le.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(le)
}

/// The length of the LAS 1.4 file at `url`, from its header and the headers of the records behind
/// its points, which end it. More than `max` bytes is refused.
fn length(fetcher: &dyn Fetcher, url: &str, max: u64) -> Result<u64, FetchError> {
    let refused = |message: &str| FetchError::CorruptArchive {
        url: url.to_string(),
        message: message.to_string(),
    };
    let header = bytes(fetcher, url, 0, LAS_HEADER)?;
    if &header[..4] != b"LASF" || header[25] < 4 {
        return Err(refused("not a LAS 1.4 file"));
    }
    let mut end = number(&header, 235);
    let records = u32::from_le_bytes([header[243], header[244], header[245], header[246]]);
    if !(1..=MAX_EVLRS).contains(&records) {
        return Err(refused("no hierarchy behind the points"));
    }
    for _ in 0..records {
        let record = bytes(fetcher, url, end, EVLR_HEADER)?;
        end = end
            .saturating_add(EVLR_HEADER)
            .saturating_add(number(&record, 20));
    }
    if end > max {
        return Err(refused("larger than a tile can be"));
    }
    Ok(end)
}

impl<'a> Remote<'a> {
    /// Opens the LAZ file at `url` of at most `max` bytes, read `block` bytes at a time.
    pub fn open(
        fetcher: &'a dyn Fetcher,
        url: &'a str,
        max: u64,
        block: u64,
        failed: &'a RefCell<Option<FetchError>>,
    ) -> Result<Self, FetchError> {
        Ok(Self {
            fetcher,
            url,
            len: length(fetcher, url, max)?,
            block,
            at: 0,
            blocks: VecDeque::new(),
            failed,
        })
    }

    /// The block that starts at `start`, from the kept ones or the server.
    fn block_at(&mut self, start: u64) -> io::Result<&[u8]> {
        if let Some(i) = self.blocks.iter().position(|(at, _)| *at == start) {
            return Ok(&self.blocks[i].1);
        }
        let len = self.block.min(self.len - start);
        match bytes(self.fetcher, self.url, start, len) {
            Ok(block) => {
                if self.blocks.len() == KEPT {
                    self.blocks.pop_front();
                }
                self.blocks.push_back((start, block));
                Ok(&self.blocks[self.blocks.len() - 1].1)
            }
            Err(e) => {
                let message = e.to_string();
                *self.failed.borrow_mut() = Some(e);
                Err(io::Error::other(message))
            }
        }
    }
}

impl Read for Remote<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.len {
            return Ok(0);
        }
        let at = self.at;
        let start = at - at % self.block;
        let block = self.block_at(start)?;
        let from = &block[(at - start) as usize..];
        let n = from.len().min(buf.len());
        buf[..n].copy_from_slice(&from[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Remote<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.len.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.checked_add_signed(by),
        };
        self.at = at.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    const URL: &str = "https://data.geopf.fr/file.laz";

    /// A LAS 1.4 header, 25 bytes of points and one record of 40 bytes behind them.
    fn file() -> Vec<u8> {
        let mut file = vec![0; LAS_HEADER as usize];
        file[..4].copy_from_slice(b"LASF");
        file[24] = 1;
        file[25] = 4;
        file[235..243].copy_from_slice(&400_u64.to_le_bytes());
        file[243..247].copy_from_slice(&1_u32.to_le_bytes());
        file.extend((0..25).map(|i| i as u8));
        let mut record = vec![0; EVLR_HEADER as usize];
        record[20..28].copy_from_slice(&40_u64.to_le_bytes());
        file.extend(record);
        file.extend((100..140).map(|i| i as u8));
        file
    }

    fn served(bytes: Vec<u8>) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert(URL, bytes);
        fetcher
    }

    #[test]
    fn the_file_is_read_in_blocks_wherever_it_is_asked() {
        let fetcher = served(file());
        let failed = RefCell::new(None);
        let mut remote = Remote::open(&fetcher, URL, 1000, 64, &failed).unwrap();
        assert_eq!(remote.seek(SeekFrom::End(0)).unwrap(), 500);
        remote.seek(SeekFrom::Start(370)).unwrap();
        let mut middle = [0; 40];
        remote.read_exact(&mut middle).unwrap();
        assert_eq!(middle, file()[370..410]);
        remote.seek(SeekFrom::Current(-40)).unwrap();
        let mut all = Vec::new();
        remote.read_to_end(&mut all).unwrap();
        assert_eq!(all, file()[370..]);
        remote.seek(SeekFrom::Start(0)).unwrap();
        all.clear();
        remote.read_to_end(&mut all).unwrap();
        assert_eq!(all, file());
        assert!(remote.seek(SeekFrom::Current(-501)).is_err());
    }

    #[test]
    fn what_is_no_tile_is_refused() {
        let failed = RefCell::new(None);
        let open = |bytes: Vec<u8>, max| {
            let fetcher = served(bytes);
            Remote::open(&fetcher, URL, max, 64, &failed).map(|r| r.len)
        };
        assert_eq!(open(file(), 500).unwrap(), 500);
        assert!(open(file(), 499).is_err(), "larger than allowed");
        let mut other = file();
        other[0] = b'X';
        assert!(open(other, 1000).is_err(), "no LAS");
        let mut old = file();
        old[25] = 2;
        assert!(open(old, 1000).is_err(), "LAS 1.2");
        let mut bare = file();
        bare[243] = 0;
        assert!(open(bare, 1000).is_err(), "no record behind the points");
        assert!(open(file()[..420].to_vec(), 1000).is_err(), "cut off");
    }

    #[test]
    fn a_block_read_before_is_not_asked_for_again() {
        let fetcher = served(file());
        let failed = RefCell::new(None);
        let mut remote = Remote::open(&fetcher, URL, 1000, 64, &failed).unwrap();
        let before = fetcher.log.borrow().len();
        for at in [0, 128, 0, 128] {
            remote.seek(SeekFrom::Start(at)).unwrap();
            remote.read_exact(&mut [0; 4]).unwrap();
        }
        assert_eq!(fetcher.log.borrow().len(), before + 2);
    }

    #[test]
    fn a_request_that_fails_is_kept_for_the_caller() {
        let fetcher = served(file());
        let failed = RefCell::new(None);
        let mut remote = Remote::open(&fetcher, URL, 1000, 64, &failed).unwrap();
        // The file on the server became shorter than it was when it was opened.
        remote.len = 600;
        remote.seek(SeekFrom::Start(512)).unwrap();
        assert!(remote.read(&mut [0; 4]).is_err());
        assert!(failed.borrow().is_some());
    }
}
