//! Puts the icon into `lkterm.exe`. On another system than Windows this
//! does nothing.

fn main() {
    println!("cargo:rerun-if-changed=assets/lkterm.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // A build for Windows without the resource compiler stops here. A
    // program without its icon is not a build to give to somebody.
    embed_resource::compile("assets/lkterm.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
