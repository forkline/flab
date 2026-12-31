//! The bytes of a picture: which kind it is, by how it begins, how large it is in pixels, and the
//! same without what it doesn't need to be drawn. Nothing is decoded, so no pixel changes.
//!
//! A photo can say where and when it was taken and with which device, and a program can leave its
//! own notes in a picture. A person doesn't see that when they look at it, so it doesn't go along.
//! What is kept are the parts that are needed to draw it, the colour profile, and the one field
//! that says which way up a photo is.

/// The kinds that Flab takes. Never SVG, which is a document that can run scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl Kind {
    /// By the first bytes. What a file or a request calls it doesn't count.
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            Some(Self::Webp)
        } else {
            None
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
        }
    }
}

/// A picture as Flab keeps it and sends it.
#[derive(Debug)]
pub struct Cleaned {
    pub kind: Kind,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Nothing if it can't be read as the kind that it begins as.
pub fn clean(kind: Kind, bytes: &[u8]) -> Option<Cleaned> {
    let (bytes, width, height) = match kind {
        Kind::Png => png(bytes),
        Kind::Jpeg => jpeg(bytes),
        Kind::Gif => gif(bytes),
        Kind::Webp => webp(bytes),
    }?;
    (width > 0 && height > 0).then_some(Cleaned {
        kind,
        bytes,
        width,
        height,
    })
}

type Read = Option<(Vec<u8>, u32, u32)>;

fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn le16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn le24(bytes: &[u8], at: usize) -> Option<u32> {
    let three = bytes.get(at..at + 3)?;
    Some(u32::from_le_bytes([three[0], three[1], three[2], 0]))
}

fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Which way up a photo is, from its EXIF data, if it says that it isn't the plain way.
fn turned(tiff: &[u8]) -> Option<u8> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let short = |at| {
        if little {
            le16(tiff, at)
        } else {
            be16(tiff, at)
        }
    };
    let long = if little { le32(tiff, 4) } else { be32(tiff, 4) };
    let first = usize::try_from(long?).ok()?;
    // No more than the data has room for, so that a number in it can't make this take long.
    let entries = usize::from(short(first)?).min(tiff.len() / 12);
    let found = (0..entries)
        .map(|number| first.saturating_add(2 + number * 12))
        .find(|&at| short(at) == Some(0x0112))?;
    let value = short(found.saturating_add(8))?;
    u8::try_from(value).ok().filter(|one| (2..=8).contains(one))
}

/// EXIF data that says nothing but which way up the picture is.
fn only_turned(way: u8) -> [u8; 26] {
    let mut tiff = *b"MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\0\0\0\0\0\0\0";
    tiff[19] = way;
    tiff
}

const EXIF: &[u8] = b"Exif\0\0";

fn jpeg(bytes: &[u8]) -> Read {
    let mut out = vec![0xff, 0xd8];
    let (mut width, mut height) = (0, 0);
    let mut way = None;
    let mut at = 2;
    while at < bytes.len() {
        if bytes[at] != 0xff {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            // Fill bytes.
            0xff => at += 1,
            // What follows the end isn't part of it, such as the video of a moving photo.
            0xd9 => break,
            0x01 | 0xd0..=0xd7 => {
                out.extend_from_slice(&[0xff, marker]);
                at += 2;
            }
            _ => {
                let length = usize::from(be16(bytes, at + 2)?);
                if length < 2 {
                    return None;
                }
                let segment = bytes.get(at..at + 2 + length)?;
                let body = &segment[4..];
                at += segment.len();
                match marker {
                    0xe0 => {
                        // Without the small picture that it can carry, which can be an older one.
                        if body.starts_with(b"JFIF\0") && body.len() >= 14 {
                            out.extend_from_slice(&[0xff, 0xe0, 0, 16]);
                            out.extend_from_slice(&body[..12]);
                            out.extend_from_slice(&[0, 0]);
                        }
                    }
                    0xe1 => {
                        if let Some(tiff) = body.strip_prefix(EXIF) {
                            way = way.or_else(|| turned(tiff));
                        }
                    }
                    0xe2 if body.starts_with(b"ICC_PROFILE\0") => out.extend_from_slice(segment),
                    // Without it, the colours of some are read the wrong way round.
                    0xee if body.starts_with(b"Adobe") => out.extend_from_slice(segment),
                    0xe2..=0xef | 0xfe => {}
                    0xda => {
                        out.extend_from_slice(segment);
                        let end = scan(bytes, at);
                        out.extend_from_slice(&bytes[at..end]);
                        at = end;
                    }
                    _ => {
                        // The frames, which say how large it is. The others between them don't.
                        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                            height = height.max(u32::from(be16(body, 1)?));
                            width = width.max(u32::from(be16(body, 3)?));
                        }
                        out.extend_from_slice(segment);
                    }
                }
            }
        }
    }
    out.extend_from_slice(&[0xff, 0xd9]);
    if let Some(way) = way {
        let mut exif = vec![0xff, 0xe1, 0, 34];
        exif.extend_from_slice(EXIF);
        exif.extend_from_slice(&only_turned(way));
        out.splice(2..2, exif);
    }
    Some((out, width, height))
}

/// Where the packed pixels that begin at `at` end: before the next marker.
fn scan(bytes: &[u8], at: usize) -> usize {
    let pairs = bytes[at..].windows(2);
    let mut marks = pairs.map(|pair| pair[0] == 0xff && !matches!(pair[1], 0 | 0xd0..=0xd7 | 0xff));
    marks
        .position(|is| is)
        .map_or(bytes.len(), |found| at + found)
}

fn png(bytes: &[u8]) -> Read {
    const KEPT: [&[u8; 4]; 17] = [
        b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT",
        b"bKGD", b"pHYs", b"hIST", b"cICP", b"acTL", b"fcTL", b"fdAT",
    ];
    let mut out = bytes.get(..8)?.to_vec();
    let mut size = None;
    let mut way = None;
    let mut at = 8;
    loop {
        let length = usize::try_from(be32(bytes, at)?).ok()?;
        let chunk = bytes.get(at..at.checked_add(length)?.checked_add(12)?)?;
        let name = &chunk[4..8];
        let body = &chunk[8..8 + length];
        if size.is_none() {
            // The header is first, and always this long.
            if name != b"IHDR" || length != 13 {
                return None;
            }
            size = Some((be32(body, 0)?, be32(body, 4)?));
        } else if name == b"IHDR" {
            return None;
        }
        // A frame of one that moves lies inside of it.
        if name == b"fcTL" {
            let (width, height) = size?;
            let fits = |at, from, side: u32| {
                let length = u64::from(be32(body, at)?) + u64::from(be32(body, from)?);
                (length <= u64::from(side)).then_some(())
            };
            fits(4, 12, width)?;
            fits(8, 16, height)?;
        }
        if name == b"eXIf" {
            way = way.or_else(|| turned(body));
        } else if KEPT.iter().any(|one| name == *one) {
            out.extend_from_slice(chunk);
        }
        at += chunk.len();
        if name == b"IEND" {
            break;
        }
    }
    if let Some(way) = way {
        let mut exif = b"eXIf".to_vec();
        exif.extend_from_slice(&only_turned(way));
        let mut chunk = 26_u32.to_be_bytes().to_vec();
        chunk.extend_from_slice(&exif);
        chunk.extend_from_slice(&crc32(&exif).to_be_bytes());
        // Right after the header, which is 25 bytes after the signature.
        out.splice(33..33, chunk);
    }
    let (width, height) = size?;
    Some((out, width, height))
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0_u32, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(sum & 1))
        })
    })
}

fn gif(bytes: &[u8]) -> Read {
    let mut width = u32::from(le16(bytes, 6)?);
    let mut height = u32::from(le16(bytes, 8)?);
    let colours = |flags: u8| {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        }
    };
    let mut at = 13 + colours(*bytes.get(10)?);
    let mut out = bytes.get(..at)?.to_vec();
    // Where the parts of a block end, which are each as long as their first byte says.
    let parts = |mut at: usize| -> Option<usize> {
        loop {
            let length = usize::from(*bytes.get(at)?);
            at += 1 + length;
            if length == 0 {
                return Some(at);
            }
        }
    };
    // Only one of each is kept, and of each only what it needs, so that nothing else stays in them.
    let mut control = None;
    let mut plays_said = false;
    loop {
        match bytes.get(at) {
            None | Some(0x3b) => break,
            Some(0x2c) => {
                width = width.max(u32::from(le16(bytes, at + 5)?));
                height = height.max(u32::from(le16(bytes, at + 7)?));
                let flags = *bytes.get(at + 9)?;
                // The descriptor, its colours and the size of the codes.
                let end = parts(at + 10 + colours(flags) + 1)?;
                out.extend(control.take().into_iter().flatten());
                out.extend_from_slice(bytes.get(at..end)?);
                at = end;
            }
            Some(0x21) => {
                let label = *bytes.get(at + 1)?;
                let end = parts(at + 2)?;
                let block = bytes.get(at..end)?;
                // How long the next frame stays, and what is see-through in it.
                if label == 0xf9 && block.get(2) == Some(&4) {
                    let mut own = [0x21, 0xf9, 4, 0, 0, 0, 0, 0];
                    own[3..7].copy_from_slice(block.get(3..7)?);
                    control = Some(own);
                }
                // How often it all plays.
                let plays = block.get(2..14).is_some_and(|name| {
                    name == b"\x0bNETSCAPE2.0".as_slice() || name == b"\x0bANIMEXTS1.0".as_slice()
                });
                if label == 0xff && plays && !plays_said && block.get(14..16) == Some(&[3, 1]) {
                    out.extend_from_slice(block.get(..18)?);
                    out.push(0);
                    plays_said = true;
                }
                at = end;
            }
            Some(_) => return None,
        }
    }
    out.push(0x3b);
    Some((out, width, height))
}

/// The bits of the flags in the header of the long form of WebP.
const WEBP_EXIF: u8 = 0x08;
const WEBP_XMP: u8 = 0x04;

fn webp(bytes: &[u8]) -> Read {
    let end = usize::try_from(le32(bytes, 4)?).ok()?.checked_add(8)?;
    let bytes = bytes.get(..end.min(bytes.len()))?;
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    // How large it says to be, in the long form at its beginning, and otherwise its one picture.
    let mut size = None;
    let mut way = None;
    // Where the flags of the long form are in `out`.
    let mut flags = None;
    let mut at = 12;
    while at < bytes.len() {
        let (name, body, next) = webp_part(bytes, at)?;
        match name {
            b"VP8X" => {
                if at != 12 {
                    return None;
                }
                size = Some((le24(body, 4)? + 1, le24(body, 7)? + 1));
                flags = Some(out.len() + 8);
                webp_chunk(&mut out, name, body.get(..10)?);
            }
            b"VP8 " | b"VP8L" => {
                // A larger picture inside would get past what is said about the size.
                let own = webp_size(name, body)?;
                if *size.get_or_insert(own) != own {
                    return None;
                }
                webp_chunk(&mut out, name, body);
            }
            b"ANMF" => webp_chunk(&mut out, name, &webp_frame(body, size?)?),
            // The background and how often it all plays.
            b"ANIM" => webp_chunk(&mut out, name, body.get(..6)?),
            b"ALPH" | b"ICCP" => webp_chunk(&mut out, name, body),
            b"EXIF" => {
                way = way.or_else(|| turned(body.strip_prefix(EXIF).unwrap_or(body)));
            }
            _ => {}
        }
        at = next;
    }
    if let Some(at) = flags {
        out[at] &= !(WEBP_EXIF | WEBP_XMP);
        if let Some(way) = way {
            out[at] |= WEBP_EXIF;
            webp_chunk(&mut out, b"EXIF", &only_turned(way));
        }
    }
    let length = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&length.to_le_bytes());
    let (width, height) = size?;
    Some((out, width, height))
}

/// The name and the content of the part that begins at `at`, and where the next one begins.
fn webp_part(bytes: &[u8], at: usize) -> Option<(&[u8], &[u8], usize)> {
    let name = bytes.get(at..at + 4)?;
    let length = usize::try_from(le32(bytes, at + 4)?).ok()?;
    let body = bytes.get(at + 8..(at + 8).checked_add(length)?)?;
    Some((name, body, at + 8 + length + length % 2))
}

/// The size in pixels that packed pixels say about themselves.
fn webp_size(name: &[u8], body: &[u8]) -> Option<(u32, u32)> {
    if name == b"VP8 " {
        if body.get(3..6)? != [0x9d, 0x01, 0x2a] {
            return None;
        }
        let side = |at| Some(u32::from(le16(body, at)? & 0x3fff));
        Some((side(6)?, side(8)?))
    } else {
        if body.first() != Some(&0x2f) {
            return None;
        }
        let both = le32(body, 1)?;
        Some(((both & 0x3fff) + 1, ((both >> 14) & 0x3fff) + 1))
    }
}

/// A frame of one that moves, with nothing but its pixels. It lies inside of the whole, and its
/// pixels are as large as it says.
fn webp_frame(body: &[u8], whole: (u32, u32)) -> Option<Vec<u8>> {
    let size = (le24(body, 6)? + 1, le24(body, 9)? + 1);
    let (left, top) = (le24(body, 0)? * 2, le24(body, 3)? * 2);
    if left + size.0 > whole.0 || top + size.1 > whole.1 {
        return None;
    }
    let mut out = body.get(..16)?.to_vec();
    let mut pixels = false;
    let mut at = 16;
    while at < body.len() {
        let (name, part, next) = webp_part(body, at)?;
        match name {
            b"VP8 " | b"VP8L" if webp_size(name, part)? == size => {
                pixels = true;
                webp_chunk(&mut out, name, part);
            }
            b"VP8 " | b"VP8L" => return None,
            b"ALPH" => webp_chunk(&mut out, name, part),
            _ => {}
        }
        at = next;
    }
    pixels.then_some(out)
}

fn webp_chunk(out: &mut Vec<u8>, name: &[u8], body: &[u8]) {
    out.extend_from_slice(name);
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What nobody should read in a picture afterwards.
    const PLACE: &[u8] = b"48.8584N 2.2945E";

    fn read(bytes: &[u8]) -> Cleaned {
        clean(Kind::of(bytes).expect("a kind"), bytes).expect("it can be read")
    }

    fn has(bytes: &[u8], part: &[u8]) -> bool {
        bytes.windows(part.len()).any(|window| window == part)
    }

    /// EXIF data that says a way up, with a place after it.
    fn exif(way: u8) -> Vec<u8> {
        let mut tiff = only_turned(way).to_vec();
        tiff.extend_from_slice(PLACE);
        tiff
    }

    fn png_chunk(name: &[u8], body: &[u8]) -> Vec<u8> {
        let mut all = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
        let named = [name, body].concat();
        all.extend_from_slice(&named);
        all.extend_from_slice(&crc32(&named).to_be_bytes());
        all
    }

    #[test]
    fn a_png_keeps_its_pixels_and_which_way_up_and_nothing_that_it_says() {
        let header = [
            &640_u32.to_be_bytes()[..],
            &480_u32.to_be_bytes(),
            &[8, 2, 0, 0, 0],
        ];
        let pixels = png_chunk(b"IDAT", b"pixels");
        let end = png_chunk(b"IEND", b"");
        let start = [
            b"\x89PNG\r\n\x1a\n".to_vec(),
            png_chunk(b"IHDR", &header.concat()),
        ]
        .concat();
        let photo = [
            &start,
            &png_chunk(b"tEXt", PLACE),
            &png_chunk(b"eXIf", &exif(6)),
            &png_chunk(b"prVt", PLACE),
            &pixels,
            &end,
            &PLACE.to_vec(),
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
        let cleaned = read(&photo);
        assert_eq!((cleaned.width, cleaned.height), (640, 480));
        let turned = png_chunk(b"eXIf", &only_turned(6));
        assert_eq!(cleaned.bytes, [start, turned, pixels, end].concat());
        // What has nothing to take out stays as it was.
        assert_eq!(read(&cleaned.bytes).bytes, cleaned.bytes);
        // A header alone, or a chunk that is longer than the file, isn't a picture.
        assert!(clean(Kind::Png, &photo[..40]).is_none());
        assert!(clean(Kind::Png, b"\x89PNG\r\n\x1a\n\xff\xff\xff\xffIHDR").is_none());
    }

    fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
        let mut all = vec![0xff, marker];
        all.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_be_bytes());
        all.extend_from_slice(body);
        all
    }

    #[test]
    fn a_jpeg_loses_where_it_was_taken_and_stays_the_right_way_up() {
        let frame = segment(0xc0, &[8, 0x01, 0xe0, 0x02, 0x80, 1, 1, 0x11, 0]);
        let profile = segment(0xe2, b"ICC_PROFILE\0\x01\x01colours");
        // Packed pixels with a byte of 0xff, and a restart marker.
        let scan = [
            segment(0xda, &[1, 1, 0, 0, 0x3f, 0]),
            b"a\xff\0b\xff\xd3c".to_vec(),
        ]
        .concat();
        let jfif = segment(0xe0, b"JFIF\0\x01\x02\0\0\x01\0\x01\x01\x01rgb");
        let with_place = [EXIF, &exif(8)].concat();
        let photo = [
            vec![0xff, 0xd8],
            jfif,
            segment(0xe1, &with_place),
            segment(
                0xe1,
                &[b"http://ns.adobe.com/xap/1.0/\0".as_slice(), PLACE].concat(),
            ),
            segment(0xe2, &[b"MPF\0".as_slice(), PLACE].concat()),
            segment(0xed, PLACE),
            segment(0xfe, PLACE),
            profile.clone(),
            frame.clone(),
            scan.clone(),
            vec![0xff, 0xd9],
            PLACE.to_vec(),
        ]
        .concat();
        let cleaned = read(&photo);
        assert_eq!((cleaned.width, cleaned.height), (640, 480));
        assert!(!has(&cleaned.bytes, PLACE) && !has(&cleaned.bytes, b"rgb"));
        let jfif = segment(0xe0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
        let turned = segment(0xe1, &[EXIF, &only_turned(8)].concat());
        let end = vec![0xff, 0xd9];
        assert_eq!(
            cleaned.bytes,
            [vec![0xff, 0xd8], turned, jfif, profile, frame, scan, end].concat()
        );
        assert_eq!(read(&cleaned.bytes).bytes.len(), cleaned.bytes.len());
        // Without a frame, nothing says how large it is.
        assert!(clean(Kind::Jpeg, &[0xff, 0xd8, 0xff, 0xd9]).is_none());
        assert!(clean(Kind::Jpeg, &[0xff, 0xd8, 0xff, 0xc0, 0xff, 0xff]).is_none());
    }

    #[test]
    fn a_gif_keeps_its_frames_and_loses_its_comments() {
        let mut head = b"GIF89a\x40\x01\xf0\0\x80\0\0".to_vec();
        head.extend_from_slice(&[0, 0, 0, 255, 255, 255]);
        let plays = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0".to_vec();
        let delay = b"\x21\xf9\x04\0\x0a\0\0\0".to_vec();
        let frame = b"\x2c\0\0\0\0\x40\x01\xf0\0\0\x02\x02\x4c\x01\0".to_vec();
        let comment = [b"\x21\xfe\x10".as_slice(), PLACE, b"\0"].concat();
        let notes = [b"\x21\xff\x0bXMP DataXMP\x10".as_slice(), PLACE, b"\0"].concat();
        let all = [&head, &plays, &comment, &delay, &frame, &notes];
        let mut picture: Vec<u8> = all.into_iter().flatten().copied().collect();
        picture.push(0x3b);
        picture.extend_from_slice(PLACE);
        let cleaned = read(&picture);
        assert_eq!((cleaned.width, cleaned.height), (320, 240));
        assert_eq!(
            cleaned.bytes,
            [head, plays, delay, frame, vec![0x3b]].concat()
        );
        assert!(clean(Kind::Gif, b"GIF89a\x01\0\x01\0\0\0\0\x99").is_none());
    }

    #[test]
    fn a_webp_loses_its_notes_and_says_so_in_its_header() {
        let chunk = |name: &[u8], body: &[u8]| {
            let mut all = Vec::new();
            webp_chunk(&mut all, name, body);
            all
        };
        let file = |chunks: Vec<u8>| {
            let length = u32::try_from(chunks.len() + 4).unwrap().to_le_bytes();
            [b"RIFF".as_slice(), &length, b"WEBP", &chunks].concat()
        };
        let header = |flags: u8| chunk(b"VP8X", &[flags, 0, 0, 0, 0x7f, 0x02, 0, 0xdf, 0x01, 0]);
        let pixels = chunk(b"VP8 ", b"\0\0\0\x9d\x01\x2a\x80\x02\xe0\x01odd");
        let photo = file(
            [
                header(WEBP_EXIF | WEBP_XMP),
                pixels.clone(),
                chunk(b"EXIF", &exif(3)),
                chunk(b"XMP ", PLACE),
            ]
            .concat(),
        );
        let cleaned = read(&photo);
        assert_eq!((cleaned.width, cleaned.height), (640, 480));
        let turned = chunk(b"EXIF", &only_turned(3));
        assert_eq!(
            cleaned.bytes,
            file([header(WEBP_EXIF), pixels.clone(), turned].concat())
        );
        // The short forms say their size themselves.
        assert_eq!(read(&file(pixels)).width, 640);
        let packed = (639_u32 | (479 << 14)).to_le_bytes();
        let lossless = chunk(b"VP8L", &[&[0x2f], &packed[..]].concat());
        let lossless = read(&file(lossless));
        assert_eq!((lossless.width, lossless.height), (640, 480));
    }

    fn riff(chunks: &[u8]) -> Vec<u8> {
        let length = u32::try_from(chunks.len() + 4).unwrap().to_le_bytes();
        [b"RIFF".as_slice(), &length, b"WEBP", chunks].concat()
    }

    fn riff_chunk(name: &[u8], body: &[u8]) -> Vec<u8> {
        let mut all = Vec::new();
        webp_chunk(&mut all, name, body);
        all
    }

    /// Packed pixels that say this size, of the two kinds.
    fn packed(width: u16, height: u16) -> [Vec<u8>; 2] {
        let sides = [width.to_le_bytes(), height.to_le_bytes()].concat();
        let lossy = [b"\0\0\0\x9d\x01\x2a".as_slice(), &sides].concat();
        let both = u32::from(width - 1) | (u32::from(height - 1) << 14);
        let lossless = [&[0x2f], &both.to_le_bytes()[..]].concat();
        [riff_chunk(b"VP8 ", &lossy), riff_chunk(b"VP8L", &lossless)]
    }

    /// The beginning of the long form, for this size.
    fn extended(width: u32, height: u32) -> Vec<u8> {
        let side = |side: u32| (side - 1).to_le_bytes()[..3].to_vec();
        let body = [vec![0; 4], side(width), side(height)].concat();
        riff_chunk(b"VP8X", &body)
    }

    /// A frame of one that moves, at `left` times two.
    fn moving(left: u32, width: u32, height: u32, inside: &[u8]) -> Vec<u8> {
        let number = |number: u32| number.to_le_bytes()[..3].to_vec();
        let head = [
            number(left),
            number(0),
            number(width - 1),
            number(height - 1),
            number(100),
            vec![0],
        ];
        riff_chunk(b"ANMF", &[head.concat(), inside.to_vec()].concat())
    }

    #[test]
    fn no_picture_inside_a_webp_is_larger_than_what_it_says() {
        let readable = |chunks: &[Vec<u8>]| clean(Kind::Webp, &riff(&chunks.concat())).is_some();
        let small = packed(64, 48);
        let large = packed(4000, 48);
        for (small, large) in small.iter().zip(&large) {
            assert!(readable(&[extended(64, 48), small.clone()]));
            assert!(!readable(&[extended(64, 48), large.clone()]));
            // Also without the long form, and in what follows the first one.
            assert!(!readable(&[small.clone(), large.clone()]));
            assert!(!readable(&[extended(64, 48), small.clone(), large.clone()]));
            // A header that says so after the pixels doesn't count.
            assert!(!readable(&[large.clone(), extended(64, 48)]));

            let whole = extended(64, 48);
            assert!(readable(&[whole.clone(), moving(0, 64, 48, small)]));
            // Pixels that are larger than their frame says, and a frame that reaches outside.
            assert!(!readable(&[whole.clone(), moving(0, 64, 48, large)]));
            assert!(!readable(&[whole.clone(), moving(0, 4000, 48, large)]));
            assert!(!readable(&[whole.clone(), moving(1, 64, 48, small)]));
            let both = [small.clone(), large.clone()].concat();
            assert!(!readable(&[whole.clone(), moving(0, 64, 48, &both)]));
            // Without a whole, and without pixels.
            assert!(!readable(&[moving(0, 64, 48, small)]));
            assert!(!readable(&[whole, moving(0, 64, 48, b"")]));
        }
    }

    #[test]
    fn a_frame_and_a_loop_keep_nothing_that_they_dont_need() {
        let [pixels, _] = packed(64, 48);
        let notes = riff_chunk(b"XMP ", PLACE);
        let whole = extended(64, 48);
        let with = [pixels.clone(), notes].concat();
        let animation = riff_chunk(b"ANIM", &[[0; 6].as_slice(), PLACE].concat());
        let cleaned = read(&riff(
            &[whole.clone(), animation, moving(0, 64, 48, &with)].concat(),
        ));
        let animation = riff_chunk(b"ANIM", &[0; 6]);
        let wanted = [whole, animation, moving(0, 64, 48, &pixels)].concat();
        assert_eq!(cleaned.bytes, riff(&wanted));

        // Room for more in the block that says how often it plays, and a second such block.
        let head = b"GIF89a\x01\0\x01\0\0\0\0".to_vec();
        let plays = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0".to_vec();
        let more = [plays.as_slice(), b"\x10", PLACE, b"\0"].concat();
        let again = [plays.as_slice(), b"\0"].concat();
        let delay = [b"\x21\xf9\x04\0\x0a\0\0\x10".as_slice(), PLACE, b"\0"].concat();
        let frame = b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x4c\x01\0\x3b".to_vec();
        let picture = [head.clone(), more, again.clone(), delay, frame.clone()].concat();
        let delay = b"\x21\xf9\x04\0\x0a\0\0\0".to_vec();
        assert_eq!(read(&picture).bytes, [head, again, delay, frame].concat());
    }

    #[test]
    fn a_png_with_a_second_header_or_a_frame_that_reaches_outside_is_not_read() {
        let header = [
            &64_u32.to_be_bytes()[..],
            &48_u32.to_be_bytes(),
            &[8, 2, 0, 0, 0],
        ];
        let header = png_chunk(b"IHDR", &header.concat());
        let start = [b"\x89PNG\r\n\x1a\n".to_vec(), header.clone()].concat();
        let end = png_chunk(b"IEND", b"");
        let frame = |width: u32, left: u32| {
            let numbers = [0, width, 48, left, 0].map(u32::to_be_bytes);
            png_chunk(b"fcTL", &[numbers.concat(), vec![0; 6]].concat())
        };
        let readable =
            |chunk: Vec<u8>| clean(Kind::Png, &[&start[..], &chunk, &end].concat()).is_some();
        assert!(readable(frame(64, 0)));
        assert!(!readable(frame(4000, 0)));
        assert!(!readable(frame(64, 1)));
        assert!(!readable(header));
    }

    #[test]
    fn a_kind_is_known_by_how_it_begins_and_svg_is_none() {
        for no in [
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"><script/></svg>".as_slice(),
            b"<?xml version=\"1.0\"?><svg/>",
            b"BM\0\0\0\0",
            b"%PDF-1.7",
            b"RIFF\0\0\0\0WAVE",
            b"",
        ] {
            assert_eq!(Kind::of(no), None);
        }
    }
}
