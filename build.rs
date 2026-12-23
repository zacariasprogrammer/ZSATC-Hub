// Embeds the ZSATC icon into the Windows .exe. The icon is stored in the
// repo as base64 text (assets/icon.ico.b64) and decoded here at build time.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico.b64");
    #[cfg(windows)]
    {
        let b64 = include_str!("assets/icon.ico.b64");
        match decode_base64(b64) {
            Ok(bytes) => {
                let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap())
                    .join("icon.ico");
                if std::fs::write(&out, bytes).is_ok() {
                    let mut res = winresource::WindowsResource::new();
                    res.set_icon(out.to_str().unwrap());
                    res.set("ProductName", "ZSATC Hub");
                    res.set("FileDescription",
                        "ZSATC Hub - server control, KDP money, Lenovo Boost");
                    if let Err(e) = res.compile() {
                        eprintln!("warning: could not embed Windows icon: {e}");
                    }
                }
            }
            Err(e) => eprintln!("warning: icon decode failed: {e}"),
        }
    }
}

#[cfg(windows)]
fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Result<u32, String> {
        match c {
            b'A'..=b'Z' => Ok((c - b'A') as u32),
            b'a'..=b'z' => Ok((c - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((c - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("bad base64 char {}", c as char)),
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 { return Err("short base64 chunk".into()); }
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let mut n: u32 = 0;
        for i in 0..4 {
            n <<= 6;
            if i < chunk.len() && chunk[i] != b'=' { n |= val(chunk[i])?; }
        }
        out.push((n >> 16) as u8);
        if pad < 2 { out.push((n >> 8) as u8); }
        if pad < 1 { out.push(n as u8); }
    }
    Ok(out)
}
