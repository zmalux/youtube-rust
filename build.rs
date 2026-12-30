fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "TubeRust")
            .set("FileDescription", "TubeRust");
        res.compile()
            .expect("falha ao embutir o ícone no executável");
    }
}
