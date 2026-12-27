//! Switches of WebKit by their names, which came with WebKitGTK 2.42. With an older one this program
//! doesn't start, because its library has no such functions, and `flab` opens the browser instead.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

use webkit2gtk::Settings;
use webkit2gtk::glib::translate::ToGlibPtr;

unsafe extern "C" {
    fn webkit_settings_get_all_features() -> *mut c_void;
    fn webkit_feature_list_get_length(list: *mut c_void) -> usize;
    fn webkit_feature_list_get(list: *mut c_void, index: usize) -> *mut c_void;
    fn webkit_feature_list_unref(list: *mut c_void);
    fn webkit_feature_get_identifier(feature: *mut c_void) -> *const c_char;
    fn webkit_settings_set_feature_enabled(settings: *mut c_void, feature: *mut c_void, on: c_int);
    fn webkit_settings_get_feature_enabled(settings: *mut c_void, feature: *mut c_void) -> c_int;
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
