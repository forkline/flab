//! The pictures of a conversation: how large they may be, and the folder that they are kept in. See
//! `docs/decisions/0061-a-conversation.md#pictures-in-a-message`.
//!
//! Such a folder has two files for each: `<id>` with its bytes and `<id>.json` with what a
//! [`Picture`] says. Only the person can open it.

use std::fs::{self, DirBuilder};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::picture_file::{Kind, clean};
use crate::models::shown;
use crate::{Error, Result, at};

/// The folder of the pictures of a conversation, inside its own.
pub const PICTURES: &str = "pictures";

/// As many bytes one picture has at most. Written as text, as a model gets it, that is 5 MB, which
/// is the smallest limit of the services that run Claude.
pub const LARGEST_PICTURE: usize = 3_750_000;
/// And as many pixels on each side. With more than 20 pictures in what a model is sent, Claude
/// refuses a longer one, and then every further turn fails.
pub const LONGEST_SIDE: u32 = 3000;
/// As many go with one message.
pub const MOST_IN_A_MESSAGE: usize = 10;
/// As many are in one conversation: what Claude takes at once with its smaller models.
pub const MOST_IN_A_CONVERSATION: usize = 100;
/// And as many bytes together. A model gets all of them again with every turn, and some ways to
/// reach Claude take 20 MB a request, which as base64 is little more than this.
pub const MOST_BYTES_IN_A_CONVERSATION: u64 = 14_000_000;

const LONGEST_NAME: usize = 100;

/// A picture that Flab has. A message names it, and its bytes are in a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub id: String,
    /// `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
    pub mime: String,
    pub bytes: u64,
    /// In pixels, as stored, which for a photo can be on its side.
    pub width: u32,
    pub height: u32,
    /// What the file was called, without its folders. Only to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A picture with its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithBytes {
    pub about: Picture,
    pub bytes: Vec<u8>,
}

/// Makes a picture of what somebody gave, or says why Flab doesn't take it. `id` is new, and `name`
/// is what they called it, which is never used as a path.
pub fn accept(id: &str, name: Option<&str>, bytes: &[u8]) -> Result<WithBytes> {
    let refuse = |why: String| Err(Error::Invalid(why));
    let Some(kind) = Kind::of(bytes) else {
        return Err(Error::Invalid(
            "this isn't a PNG, JPEG, GIF or WebP picture, which are what Flab takes".to_owned(),
        ));
    };
    let Some(cleaned) = clean(kind, bytes) else {
        return Err(Error::Invalid(
            "this picture can't be read, so it may be damaged or cut off".to_owned(),
        ));
    };
    if cleaned.bytes.len() > LARGEST_PICTURE {
        return refuse(format!(
            "this picture has {}, and one can have {}: make it smaller first",
            megabytes(cleaned.bytes.len() as u64),
            megabytes(LARGEST_PICTURE as u64)
        ));
    }
    let (width, height) = (cleaned.width, cleaned.height);
    if width.max(height) > LONGEST_SIDE {
        return refuse(format!(
            "this picture is {width} by {height} pixels, and a side can have {LONGEST_SIDE}: make it \
             smaller first"
        ));
    }
    let about = Picture {
        id: id.to_owned(),
        mime: cleaned.kind.mime().to_owned(),
        bytes: cleaned.bytes.len() as u64,
        width,
        height,
        name: name.and_then(file_name),
    };
    Ok(WithBytes {
        about,
        bytes: cleaned.bytes,
    })
}

/// A size as a person reads it. It is rounded up, so that what is too large never reads as the
/// limit itself.
pub fn megabytes(bytes: u64) -> String {
    let hundredths = bytes.div_ceil(10_000);
    let number = format!("{}.{:02}", hundredths / 100, hundredths % 100);
    format!("{} MB", number.trim_end_matches('0').trim_end_matches('.'))
}

/// The last part of a name, cleaned. A name is text from outside.
fn file_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    shown(last, LONGEST_NAME).filter(|name| name.chars().any(|one| one != '.'))
}

/// Whether this can be the id of a picture, and with that the name of a file.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// Writes it into this folder, so that it is there after a crash. Writing it again changes nothing.
pub fn put(folder: &Path, picture: &WithBytes) -> Result<()> {
    let id = &picture.about.id;
    if !is_id(id) {
        return Err(Error::Invalid(format!("{id:?} isn't the id of a picture")));
    }
    let mut private = DirBuilder::new();
    private.recursive(true).mode(0o700);
    private.create(folder).map_err(at(folder))?;
    let about = serde_json::to_vec(&picture.about).expect("it is valid JSON");
    for (name, content) in [(id.clone(), &picture.bytes), (format!("{id}.json"), &about)] {
        let path = folder.join(name);
        // Only the person can read it, and a name that nobody knows takes the place of no other.
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        file.write_all(content).map_err(at(&path))?;
        file.as_file().sync_all().map_err(at(&path))?;
        file.persist(&path)
            .map_err(|error| at(&path)(error.error))?;
    }
    crate::record::sync_folder(folder)?;
    folder.parent().map_or(Ok(()), crate::record::sync_folder)
}

/// Nothing if the folder has none with this id.
pub fn get(folder: &Path, id: &str) -> Result<Option<WithBytes>> {
    if !is_id(id) {
        return Ok(None);
    }
    let read = |name: String| {
        let path = folder.join(name);
        match fs::read(&path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(at(&path)(error)),
        }
    };
    let (Some(about), Some(bytes)) = (read(format!("{id}.json"))?, read(id.to_owned())?) else {
        return Ok(None);
    };
    let about: Picture = serde_json::from_slice(&about)
        .map_err(|error| Error::Invalid(format!("the picture {id}: {error}")))?;
    Ok(Some(WithBytes { about, bytes }))
}

/// Removes one from a folder. One that isn't there is removed.
pub fn remove(folder: &Path, id: &str) -> Result<()> {
    if !is_id(id) {
        return Ok(());
    }
    // What says that it is there goes first.
    for name in [format!("{id}.json"), id.to_owned()] {
        let path = folder.join(name);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(at(&path)(error)),
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A GIF of one black pixel, or said to be of this many.
    pub(crate) fn gif(width: u16, height: u16) -> Vec<u8> {
        let (w, h) = (width.to_le_bytes(), height.to_le_bytes());
        [
            b"GIF89a".as_slice(),
            &w,
            &h,
            b"\x80\0\0\0\0\0\xff\xff\xff\x2c\0\0\0\0",
            &w,
            &h,
            b"\0\x02\x02\x44\x01\0\x3b",
        ]
        .concat()
    }

    #[test]
    fn what_is_too_large_is_refused_with_the_reason() {
        let why = |bytes: &[u8]| accept("a1", None, bytes).unwrap_err().to_string();
        assert!(why(&gif(3001, 1)).contains("3001 by 1 pixels"));
        assert!(why(&gif(1, 3001)).contains("make it smaller first"));
        assert!(accept("a1", None, &gif(3000, 3000)).is_ok());
        let mut long = gif(1, 1);
        long.pop();
        while long.len() <= LARGEST_PICTURE {
            long.extend_from_slice(b"\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0");
        }
        assert!(
            why(&long).contains("one can have 3.75 MB"),
            "{}",
            why(&long)
        );
        for (bytes, read) in [
            (3_750_000, "3.75 MB"),
            (3_750_001, "3.76 MB"),
            (14_000_000, "14 MB"),
            (100_500_000, "100.5 MB"),
        ] {
            assert_eq!(megabytes(bytes), read);
        }
        assert!(why(b"<svg/>").contains("PNG, JPEG, GIF or WebP"));
        assert!(why(b"\x89PNG\r\n\x1a\n").contains("can't be read"));
    }

    #[test]
    fn a_name_is_never_a_path_and_the_kind_comes_from_the_bytes() {
        for (given, kept) in [
            ("../../etc/passwd.png", Some("passwd.png")),
            (r"C:\Users\me\shot.png", Some("shot.png")),
            ("a\u{202e}gnp.exe\n", Some("agnp.exe")),
            ("..", None),
            ("folder/", None),
        ] {
            let picture = accept("a1", Some(given), &gif(1, 1)).unwrap();
            assert_eq!(picture.about.name.as_deref(), kept, "{given:?}");
            assert_eq!(picture.about.mime, "image/gif");
        }
    }

    #[test]
    fn only_the_person_can_open_what_is_kept_and_no_id_leaves_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join(PICTURES);
        let picture = accept("a1", None, &gif(2, 2)).unwrap();
        put(&folder, &picture).unwrap();
        put(&folder, &picture).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&folder.join("a1")), 0o600);
        assert_eq!(mode(&folder.join("a1.json")), 0o600);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        assert_eq!(get(&folder, "a1").unwrap(), Some(picture.clone()));
        fs::write(dir.path().join("secret.json"), b"{}").unwrap();
        for id in ["../secret", "..", "", "A1", "a1.json"] {
            assert_eq!(get(&folder, id).unwrap(), None, "{id:?}");
            remove(&folder, id).unwrap();
        }
        let mut outside = picture;
        outside.about.id = "../out".into();
        assert!(put(&folder, &outside).is_err());
        assert!(dir.path().join("secret.json").exists());
        remove(&folder, "a1").unwrap();
        remove(&folder, "a1").unwrap();
        assert_eq!(get(&folder, "a1").unwrap(), None);
    }
}
