//! What WebKit has and its bindings don't. The switches by their names came with WebKitGTK 2.42. With
//! an older one this program doesn't start, because its library has no such functions, and `flab` opens
//! the browser instead.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr;

use futures_channel::oneshot;
use gtk::gio::ffi::{GAsyncReadyCallback, GAsyncResult, GCancellable};
use gtk::glib::ffi::{GBytes, GError};
use gtk::glib::gobject_ffi::{
    G_SIGNAL_MATCH_ID, GObject, g_object_unref, g_signal_handlers_disconnect_matched,
    g_signal_lookup,
};
use gtk::glib::prelude::*;
use gtk::glib::translate::{IntoGlib, ToGlibPtr, from_glib_full};
use gtk::glib::{Bytes, Error};
use webkit2gtk::{Settings, UserContentManager, WebView};

unsafe extern "C" {
    fn webkit_settings_get_all_features() -> *mut c_void;
    fn webkit_feature_list_get_length(list: *mut c_void) -> usize;
    fn webkit_feature_list_get(list: *mut c_void, index: usize) -> *mut c_void;
    fn webkit_feature_list_unref(list: *mut c_void);
    fn webkit_feature_get_identifier(feature: *mut c_void) -> *const c_char;
    fn webkit_settings_set_feature_enabled(settings: *mut c_void, feature: *mut c_void, on: c_int);
    fn webkit_settings_get_feature_enabled(settings: *mut c_void, feature: *mut c_void) -> c_int;

    fn webkit_user_content_filter_store_new(folder: *const c_char) -> *mut GObject;
    fn webkit_user_content_filter_store_save(
        store: *mut GObject,
        name: *const c_char,
        rules: *mut GBytes,
        cancellable: *mut GCancellable,
        done: GAsyncReadyCallback,
        data: *mut c_void,
    );
    fn webkit_user_content_filter_store_save_finish(
        store: *mut GObject,
        result: *mut GAsyncResult,
        error: *mut *mut GError,
    ) -> *mut c_void;
    fn webkit_user_content_filter_unref(filter: *mut c_void);
    fn webkit_user_content_manager_add_filter(manager: *mut c_void, filter: *mut c_void);
}

/// Rules that WebKit looks at before a page or a frame asks for something.
pub struct Filter(*mut c_void);

impl Filter {
    /// WebKit makes a file of the rules, in `folder`.
    pub async fn new(folder: &Path, rules: &'static str) -> Result<Self, String> {
        type Made = oneshot::Sender<Result<Filter, String>>;

        unsafe extern "C" fn done(
            store: *mut GObject,
            result: *mut GAsyncResult,
            data: *mut c_void,
        ) {
            // SAFETY: `data` is the sender from below, and WebKit calls this once. The filter and the
            // error are ours, and one of the two is there.
            let (sender, made) = unsafe {
                let mut error = ptr::null_mut();
                let filter =
                    webkit_user_content_filter_store_save_finish(store, result, &mut error);
                let made = if error.is_null() {
                    Ok(Filter(filter))
                } else {
                    let error: Error = from_glib_full(error);
                    Err(error.to_string())
                };
                (Box::from_raw(data.cast::<Made>()), made)
            };
            let _ = sender.send(made);
        }

        let folder = CString::new(folder.as_os_str().as_encoded_bytes());
        let folder = folder.map_err(|error| error.to_string())?;
        let (sender, made): (Made, _) = oneshot::channel();
        // SAFETY: WebKit copies the strings and keeps the store and the rules for as long as it needs
        // them. `done` takes the sender back.
        unsafe {
            let store = webkit_user_content_filter_store_new(folder.as_ptr());
            webkit_user_content_filter_store_save(
                store,
                c"flab".as_ptr(),
                Bytes::from_static(rules.as_bytes()).to_glib_none().0,
                ptr::null_mut(),
                Some(done),
                Box::into_raw(Box::new(sender)).cast(),
            );
            g_object_unref(store);
        }
        let made = made.await.map_err(|error| error.to_string())??;
        if made.0.is_null() {
            return Err("WebKit made no filter".to_owned());
        }
        Ok(made)
    }

    pub fn add_to(&self, manager: &UserContentManager) {
        let manager: *mut webkit2gtk::ffi::WebKitUserContentManager = manager.to_glib_none().0;
        // SAFETY: both live as long as this call, and the manager takes a share of the filter.
        unsafe { webkit_user_content_manager_add_filter(manager.cast(), self.0) }
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: it was given to us, and this is the one time that it is given back.
            unsafe { webkit_user_content_filter_unref(self.0) }
        }
    }
}

/// Takes away whoever decides so far where the view goes. Tauri's own handler lets every address
/// through that it can't read, and because it was there first, no other one would be asked.
pub fn forget_policy(view: &WebView) {
    let view: *mut webkit2gtk::ffi::WebKitWebView = view.to_glib_none().0;
    // SAFETY: the view lives as long as this call, its class has a signal of this name, and only the
    // signal is compared, so the pointers that stay empty aren't used.
    unsafe {
        let signal = g_signal_lookup(
            c"decide-policy".as_ptr(),
            WebView::static_type().into_glib(),
        );
        g_signal_handlers_disconnect_matched(
            view.cast(),
            G_SIGNAL_MATCH_ID,
            signal,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        );
    }
}

/// Switches one off, and says whether it is off now. Nothing if this WebKit doesn't have it.
pub fn switch_off(settings: &Settings, name: &str) -> Option<bool> {
    let settings: *mut webkit2gtk::ffi::WebKitSettings = settings.to_glib_none().0;
    // SAFETY: the list is ours until it is given back at the end, a feature lives as long as its
    // list, and its identifier is a C string that belongs to it. `settings` outlives this call.
    unsafe {
        let list = webkit_settings_get_all_features();
        let feature = (0..webkit_feature_list_get_length(list))
            .map(|index| webkit_feature_list_get(list, index))
            .find(|feature| {
                let identifier = webkit_feature_get_identifier(*feature);
                CStr::from_ptr(identifier).to_bytes() == name.as_bytes()
            });
        let is_off = feature.map(|feature| {
            webkit_settings_set_feature_enabled(settings.cast(), feature, 0);
            webkit_settings_get_feature_enabled(settings.cast(), feature) == 0
        });
        webkit_feature_list_unref(list);
        is_off
    }
}
