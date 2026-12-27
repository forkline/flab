//! Which ports Flab is served on. The files are those of `flab_local`, which the desktop app reads too.

use flab_local::serving;
pub use flab_local::serving::Serving;

use crate::error::at;
use crate::{Core, Result, new_id};

impl Core {
    /// Others can find this server for as long as what this gives back lives.
    pub fn announce(&self, port: u16) -> Result<Serving> {
        serving::announce(self.data(), &new_id()?, port).map_err(at(self.data()))
    }

    /// The ports of every running Flab (`flab` or `flab serve`) that uses this data folder, in order.
    pub fn ports(&self) -> Result<Vec<u16>> {
        serving::ports(self.data()).map_err(at(self.data()))
    }
}
