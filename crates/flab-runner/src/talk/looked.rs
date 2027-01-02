//! What an agent took a picture of with an operation of Flab. Engines pass on the words of an
//! operation and not always more, so the first line of the answer says which picture it is.

use std::fmt;

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub address: String,
}

impl fmt::Display for Looked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            id,
            width,
            height,
            address,
        } = self;
        write!(f, "Picture {id}, {width} by {height} pixels, of {address}")
    }
}

impl Looked {
    /// From what the operation answered.
    pub fn read(answer: &str) -> Option<Self> {
        let line = answer.lines().next()?.strip_prefix("Picture ")?;
        let (id, line) = line.split_once(", ")?;
        let (size, address) = line.split_once(" pixels, of ")?;
        let (width, height) = size.split_once(" by ")?;
        let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
        Some(Self {
            id: is_id.then_some(id)?.to_owned(),
            width: width.parse().ok()?,
            height: height.parse().ok()?,
            address: address.to_owned(),
        })
    }

    /// For the page, as it knows the pictures of a message.
    pub(super) fn shown(&self) -> Value {
        json!({"id": self.id, "width": self.width, "height": self.height, "name": self.address})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_line_says_which_picture_it_is() {
        let looked = Looked {
            id: "a1b2".to_owned(),
            width: 390,
            height: 844,
            address: "http://localhost:5173/a,%20b".to_owned(),
        };
        let answer = format!("{looked}\nThe browser's console has no errors.");
        assert_eq!(Looked::read(&answer), Some(looked));
        for other in [
            "",
            "Picture of a cat",
            "Picture ../a, 1 by 1 pixels, of x",
            "Picture a, 1 by x pixels, of x",
        ] {
            assert_eq!(Looked::read(other), None, "{other}");
        }
    }
}
