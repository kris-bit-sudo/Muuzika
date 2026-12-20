fn main() {
    println!("cargo:rerun-if-changed=fekete.ico");
    println!("cargo:rerun-if-changed=zold.ico");
    winres::WindowsResource::new()
        .set_icon("fekete.ico")
        .set_icon_with_id("zold.ico", "2")
        .set("ProductName", "Muuzika")
        .set("FileDescription", "Muuzika 4.0.0")
        .compile()
        .unwrap();
}
