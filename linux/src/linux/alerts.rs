use gtk4::{self as gtk};

/// Plain-language error alert.
pub fn show(message: &str) {
    show_titled("ShotMate", message);
}

pub fn show_titled(title: &str, message: &str) {
    let dialog = gtk::AlertDialog::builder().message(title).detail(message).buttons(["OK"]).modal(true).build();
    dialog.show(None::<&gtk::Window>);
}
