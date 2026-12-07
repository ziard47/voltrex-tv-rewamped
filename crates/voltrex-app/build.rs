fn main() {
    println!("cargo:rerun-if-changed=assets/voltrex_logo.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/voltrex_logo.ico");
        res.set("ProductName", "Voltrex TV — Desktop Edition");
        res.set("FileDescription", "Voltrex TV — Native Rust IPTV Desktop Application");
        res.set("CompanyName", "Voltrex Digital");
        if let Err(e) = res.compile() {
            panic!("failed to compile Windows icon resource: {e}");
        }
    }
}
