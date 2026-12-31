//! Windows'un kendi HTTP istemcisi (WinINet): sistemdeki vekil sunucuyu ve sertifikaları kullanır.
use std::io::{self, Write};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinInet::*;

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { InternetCloseHandle(self.0) };
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

const OFFLINE: &str = "GitHub'a ulaşılamadı. İnternet bağlantısını denetleyip yeniden deneyin.";
const CUT: &str = "İndirme yarıda kaldı. Yeniden deneyin.";

/// Yalnızca HTTPS üzerinden hesabın sürümleri ve GitHub'ın dosya sunucuları.
pub fn allowed(url: &str) -> bool {
    // Deneme derlemesinde yerel sunucuya izin verilir.
    if cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:") {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    match host {
        "github.com" => {
            path.starts_with("osmantugraseker35-lab/")
                && path.contains("/releases/")
                && !path.contains("..")
                && !path.contains('\\')
                && !path.to_ascii_lowercase().contains("%2e")
        }
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com" => true,
        _ => false,
    }
}

fn error(text: &str) -> io::Error {
    io::Error::other(text.to_owned())
}

/// Yönlendirmeler elle izlenir, her adres ayrıca denetlenir.
pub fn get(url: &str, sink: &mut dyn Write) -> io::Result<()> {
    let mut url = url.to_owned();
    for _ in 0..5 {
        if !allowed(&url) {
            return Err(error("İndirme beklenmeyen bir adrese yönlendirildi, durduruldu."));
        }
        match request(&url, sink)? {
            Some(next) => url = next,
            None => return Ok(()),
        }
    }
    Err(error("Sunucu hata verdi. Biraz sonra yeniden deneyin."))
}

fn request(url: &str, sink: &mut dyn Write) -> io::Result<Option<String>> {
    unsafe {
        let session = Handle(InternetOpenW(wide("atolye").as_ptr(), INTERNET_OPEN_TYPE_PRECONFIG, null(), null(), 0));
        if session.0.is_null() {
            return Err(error(OFFLINE));
        }
        let timeout: u32 = 8_000;
        for option in [INTERNET_OPTION_CONNECT_TIMEOUT, INTERNET_OPTION_RECEIVE_TIMEOUT, INTERNET_OPTION_SEND_TIMEOUT] {
            InternetSetOptionW(session.0, option, (&raw const timeout).cast(), 4);
        }
        let flags = INTERNET_FLAG_RELOAD
            | INTERNET_FLAG_NO_CACHE_WRITE
            | INTERNET_FLAG_NO_UI
            | INTERNET_FLAG_NO_COOKIES
            | INTERNET_FLAG_NO_AUTO_REDIRECT;
        let request = Handle(InternetOpenUrlW(session.0, wide(url).as_ptr(), null(), 0, flags, 0));
        if request.0.is_null() {
            return Err(error(OFFLINE));
        }

        let mut status: u32 = 0;
        let mut length: u32 = 4;
        let query = HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER;
        if HttpQueryInfoW(request.0, query, (&raw mut status).cast(), &mut length, null_mut()) == 0 {
            return Err(error(OFFLINE));
        }
        match status {
            200 => {}
            301 | 302 | 303 | 307 | 308 => {
                let mut to = [0u16; 4096];
                let mut bytes = size_of_val(&to) as u32;
                if HttpQueryInfoW(request.0, HTTP_QUERY_LOCATION, to.as_mut_ptr().cast(), &mut bytes, null_mut()) == 0 {
                    return Err(error(OFFLINE));
                }
                let to = String::from_utf16_lossy(&to[..(bytes as usize / 2).min(to.len())]);
                return Ok(Some(to.trim_end_matches('\0').to_owned()));
            }
            404 => return Err(error("Dosya sunucuda bulunamadı. Daha sonra yeniden deneyin.")),
            _ => return Err(error("Sunucu hata verdi. Biraz sonra yeniden deneyin.")),
        }

        let mut buffer = [0u8; 65536];
        loop {
            let mut read = 0;
            if InternetReadFile(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read) == 0 {
                return Err(error(CUT));
            }
            if read == 0 {
                return Ok(None);
            }
            sink.write_all(&buffer[..read as usize])?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn only_own_releases_over_https() {
        assert!(allowed("https://github.com/osmantugraseker35-lab/cizelge/releases/latest/download/surum.json"));
        assert!(allowed("https://release-assets.githubusercontent.com/x?y=1"));
        for bad in [
            "http://github.com/osmantugraseker35-lab/x/releases/download/v1/a",
            "https://github.com/baskasi/x/releases/download/v1/a",
            "https://github.com/osmantugraseker35-lab/x/releases/../../../baskasi/a",
            "https://github.com.example.org/osmantugraseker35-lab/x/releases/a",
            "https://github.com@example.org/osmantugraseker35-lab/x/releases/a",
            "https://raw.githubusercontent.com/a",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
