//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/wind-cast.ico")
        .set_manifest_file("res/wind-cast.manifest")
        .set("ProductName", "wind-cast")
        .set("FileDescription", "wind-cast — Desktop Shell & Widget Skins (www.netfie.com)")
        .set("CompanyName", "netfie.com")
        .set("OriginalFilename", "wind-cast.exe")
        .set("InternalName", "wind-cast")
        .set("LegalCopyright", "wind-cast (www.netfie.com), GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
