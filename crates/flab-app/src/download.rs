//! Files that Flab gives out, such as the text of a run on the recovery screen. The person says where
//! each one goes.

use std::path::Path;

use gtk::prelude::*;
use webkit2gtk::{DownloadExt, WebContext, WebContextExt};

pub fn ask_where(context: &WebContext) {
    context.connect_download_started(|_, download| {
        download.connect_decide_destination(|download, name| {
            // The name is the page's word. Only its last part counts.
            let name = Path::new(name).file_name().and_then(|name| name.to_str());
            let name = name.unwrap_or("flab.txt");
            let dialog = gtk::FileChooserNative::new(
                Some("Save the file"),
                gtk::Window::NONE,
                gtk::FileChooserAction::Save,
                None,
                None,
            );
            dialog.set_do_overwrite_confirmation(true);
            dialog.set_current_name(name);
            let download = download.clone();
            let kept = std::cell::RefCell::new(Some(dialog.clone()));
            dialog.connect_response(move |dialog, response| {
                // It lives until it has its answer.
                kept.take();
                match dialog.filename() {
                    Some(path) if response == gtk::ResponseType::Accept => {
                        download.set_allow_overwrite(true);
                        download.set_destination(&path.to_string_lossy());
                    }
                    _ => download.cancel(),
                }
            });
            dialog.show();
            true
        });
    });
}
