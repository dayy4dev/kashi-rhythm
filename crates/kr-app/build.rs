fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");
        res.set("FileDescription", "Kashi Rhythm");
        res.set("ProductName", "Kashi Rhythm");
        res.compile().expect("embed Windows icon resource");
    }
}
