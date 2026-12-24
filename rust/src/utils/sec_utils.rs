pub struct SecUtils;

impl SecUtils {
    #[cfg(windows)]
    pub fn is_run_as_admin() -> bool {
        use std::mem::size_of;
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{
            GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        unsafe {
            let mut token_handle = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token_handle).is_err() {
                return false;
            }

            let mut elevation = TOKEN_ELEVATION::default();
            let mut return_length: u32 = 0;
            let ok = GetTokenInformation(
                token_handle,
                TokenElevation,
                Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut return_length,
            )
            .is_ok();

            let _ = CloseHandle(token_handle);
            ok && elevation.TokenIsElevated != 0
        }
    }

    #[cfg(unix)]
    #[allow(dead_code)]
    pub fn is_run_as_admin() -> bool {
        unsafe { libc::geteuid() == 0 }
    }
}
