# ADR 0319: Format readers refuse what they cannot read

Date: 2026-12-31

Status: Accepted

## Context

freemapper reads GeoPackage, GML, GeoTIFF, ZIP and Potree files with readers of its own. The
review of 2026-12-30 (GitLab issue 37) found places where a reader went on with input it could
not read: it left a part out, took it for something else or read on without a limit. The sources
are declared hosts over TLS, and most of these places need broken or prepared data. Three of
them act on data as the services send it today. A test confirmed each finding before the fix.

- **GeoPackage.** A column whose definition begins with `PRIMARY`, `UNIQUE`, `CHECK`, `FOREIGN`
  or `CONSTRAINT` was taken for a table constraint. A column `unique_id`, `checked_by` or
  `primary_use` was dropped, and every later value came under the name before its own.
- **GML positions.** A token of a `posList` that is no number fell out of the list. Every later
  pair was then the easting of one position with the northing of the next. The WFS reader and
  the reader of the Spanish cadastre did this; the NAS reader failed the object.
- **Encoding.** The WFS and the NAS reader took every answer for UTF-8 and put a replacement
  character where it was none.
- **GeoTIFF.** The tiepoint was taken for the north-west corner whatever pixel it names. Only
  the pixel scale across was read. The GeoKey that says a pixel is a point was not read. A file
  with two bands gave twice the values, and each row of the raster began in another band.
- **Offsets.** The offset of a BitsPerSample that lies outside its entry, of the zip64 end
  record, of the central directory and of the local header of a member went into a byte range
  as they came. The fetchers then added the length and passed the largest number: a panic in a
  debug build, a range that wraps round in a release build.
- **Archives.** `read_member` and `check_archive` unpacked a member of a tile archive to its
  end whatever its size.
- **Potree.** The metadata allowed an attribute of no bytes. Behind the last byte of a node the
  reader took a byte that is not there (a panic).

The review also named three places it could not confirm:

- **Files of points.** Confirmed. The 2 m models of the CNIG (MDT02, MDS02) carry
  `GTRasterTypeGeoKey` 2 and a tiepoint on whole metres. Of the files in the cache of the
  development machine and in the fixtures, only these and the OSTN15 grid, which has a reader
  of its own, are files of points.
- **NAS objects without a `gml:id`.** Confirmed: one that two quadrants return was kept twice.
- **A JPEG whose header names a huge size.** No fault. The orthophoto reader decodes before it
  compares the size, but `image` reserves the decoded bytes against its limit of 512 MiB first.

## Decision

**A reader refuses a part it cannot read, and names it.**

- GeoPackage: a table constraint is one of the keywords as a whole word, followed by white
  space or a bracket.
- A `posList` with a token that is no finite number, or with a number left over, is no
  geometry. The WFS reader skips the feature as it skips an unsupported geometry, and the
  buildings report counts it. The Spanish reader fails the answer, so the tile is asked again
  and then named in the warning of the tiles without an answer.
- `xml::decode` reads an answer in the encoding its XML declaration names: UTF-8 (also without
  a declaration) and ISO-8859-1, whose bytes are the code points. Bytes that are not that
  encoding, and every other encoding, fail the fetch. The WFS reader, the NAS reader and the
  GML reader of the permit sources use it.
- A NAS object without an id is known by all it says.
- A GeoTIFF must have square pixels and be north-up: a raster here has one pixel size. The
  tiepoint may name any pixel. Where the GeoKeys say `RasterPixelIsPoint`, the tiepoint is the
  centre of its pixel, as the GeoTIFF standard says and as GDAL reads it. The number of values
  must be width times height.
- An offset from a file is at most half the largest number (`MAX_OFFSET`), so adding a length
  cannot pass it. `ByteRange::header` and the default `get_range` saturate besides, so no
  reader that forgets the check can make a fetcher add past it.
- A member of a tile archive unpacks to at most 256 MiB. The largest seen are 30 MiB.
- A Potree attribute has at least one byte.
- A message of these readers repeats text of a file or a server only on one line without
  control characters (`one_line`), and the name of an encoding only when it is a name by the
  XML grammar. No such text reaches the terminal as an escape sequence.

## Alternatives

- **Guessing the encoding** from the bytes. ISO-8859-1 text is valid UTF-8 for some byte
  pairs, so a guess changes a text now and then. The declaration is what the service says.
- **Refusing every encoding but UTF-8.** MapServer and the Spanish cadastre declare
  ISO-8859-1. Reading it takes one line and is exact.
- **Dropping the bad token and the number after it**, to keep the pairs in step. The reader
  cannot know which of the two coordinates the token was.
- **Resampling a GeoTIFF with other pixels down than across.** No source has such files; a
  refusal says so when one appears.
- **Leaving files of points as they were**, because existing maps in Spain were made that
  way. The heights lay off by half a pixel against the orthophoto and against every program
  that follows the standard.
- **Reading the raster type in the range reader of tiled TIFFs too.** The GeoKeys are one more
  byte range for every file, and the recorded answers of the golden net do not hold it. The
  range reader checks the tiepoint and the scale, which it has, and takes a file as areas. The
  files it reads today are files of areas or do not say.

## Consequences

- In Spain the heights of the 2 m models lie 1 m further west and 1 m further north than
  before, where they belong. A project keeps its stored heights until the next online run
  reads the files again.
- A GeoPackage with a column named like a keyword gives its values under the right names. The
  land cover of Sweden and the buildings of other adapters read by this reader have no such
  column today.
- A service that sends ISO-8859-1 and declares it keeps its umlauts. One that sends it without
  a declaration fails with `the answer is not UTF-8`; before, its texts carried replacement
  characters.
- The Saxon tile index already refused a tile name that is not ASCII (PR 725); a test holds
  that now.
- The range reader of tiled TIFFs does not know files of points. When a source with such files
  is read by range, its heights lie off by half a pixel until the reader asks for the GeoKeys.
