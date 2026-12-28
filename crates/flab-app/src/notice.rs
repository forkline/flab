//! What the app itself says, outside of the page: a bar at the top of a window, and a question.

use std::cell::RefCell;
use std::rc::Rc;

use futures_channel::oneshot;
use gtk::prelude::*;

/// A line at the top of the window, with its buttons beside the text. Pressing one gives its place in
/// `buttons`.
pub fn bar(
    window: &gtk::ApplicationWindow,
    text: &str,
    buttons: &[&str],
    pressed: impl Fn(usize) + 'static,
) -> gtk::InfoBar {
    let bar = gtk::InfoBar::new();
    bar.set_message_type(gtk::MessageType::Warning);
    let label = gtk::Label::new(Some(text));
    label.set_line_wrap(true);
    label.set_xalign(0.0);
    let content = bar.content_area();
    content.set_spacing(8);
    content.pack_start(&label, false, true, 4);
    let pressed = Rc::new(pressed);
    for (place, text) in buttons.iter().enumerate() {
        let button = gtk::Button::with_label(text);
        button.set_valign(gtk::Align::Center);
        let pressed = pressed.clone();
        button.connect_clicked(move |_| pressed(place));
        content.pack_start(&button, false, false, 0);
    }
    if let Some(all) = window
        .child()
        .and_then(|all| all.downcast::<gtk::Box>().ok())
    {
        all.pack_start(&bar, false, false, 0);
        all.reorder_child(&bar, 0);
    }
    bar.show_all();
    bar
}

/// Says that Flab couldn't start, without any window of it, and waits until that is closed.
pub fn say(text: &str) -> Result<(), String> {
    // As its windows, so that the desktop shows it as Flab's.
    gtk::glib::set_prgname(Some("flab-app"));
    gtk::glib::set_application_name("Flab");
    gtk::init().map_err(|_| "there is no desktop to say it on")?;
    let question = gtk::MessageDialog::new(
        None::<&gtk::Window>,
        gtk::DialogFlags::empty(),
        gtk::MessageType::Error,
        gtk::ButtonsType::Close,
        "Flab couldn’t start",
    );
    question.set_title("Flab");
    question.set_secondary_text(Some(text));
    question.run();
    question.close();
    Ok(())
}

/// Asks in front of the window, and gives the place of the chosen button. The first one has the
/// focus. Nothing if the question was closed.
pub async fn ask(
    window: &gtk::ApplicationWindow,
    title: &str,
    text: &str,
    buttons: &[&str],
) -> Option<usize> {
    let question = gtk::MessageDialog::new(
        Some(window),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        gtk::MessageType::Question,
        gtk::ButtonsType::None,
        title,
    );
    question.set_title("Flab");
    question.set_secondary_text(Some(text));
    for (place, button) in (0..).zip(buttons) {
        question.add_button(button, gtk::ResponseType::Other(place));
    }
    question.set_default_response(gtk::ResponseType::Other(0));
    let (sender, answer) = oneshot::channel();
    let sender = RefCell::new(Some(sender));
    question.connect_response(move |_, response| {
        if let Some(sender) = sender.take() {
            let _ = sender.send(response);
        }
    });
    question.show_all();
    if let Some(first) = question.widget_for_response(gtk::ResponseType::Other(0)) {
        first.grab_focus();
    }
    let answer = answer.await;
    question.close();
    match answer {
        Ok(gtk::ResponseType::Other(place)) => Some(usize::from(place)),
        _ => None,
    }
}
