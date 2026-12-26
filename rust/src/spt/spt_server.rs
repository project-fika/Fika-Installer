use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use crate::logger::Logger;
use crate::spt::spt_instance::SptInstance;

pub struct SptServer {
    pub exe_path: PathBuf,
    pub process: Option<Child>,
}

impl SptServer {
    pub fn new(spt_instance: &SptInstance) -> Self {
        Self {
            exe_path: spt_instance.server_exe_path.clone(),
            process: None,
        }
    }

    pub fn start(&mut self) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let is_win_exe = self
                .exe_path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));

            // Ensure native Linux binary (e.g. SPT.Server.Linux) has executable permission (+x).
            if !is_win_exe
                && let Ok(meta) = std::fs::metadata(&self.exe_path)
            {
                let mode = meta.permissions().mode();
                if mode & 0o111 == 0 {
                    let mut perms = meta.permissions();
                    perms.set_mode(mode | 0o755);
                    let _ = std::fs::set_permissions(&self.exe_path, perms);
                }
            }
        }

        let mut cmd = Command::new(&self.exe_path);
        if let Some(work_dir) = self.exe_path.parent() {
            cmd.current_dir(work_dir);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        match cmd.spawn() {
            Ok(child) => {
                self.process = Some(child);
                true
            }
            Err(err) => {
                #[cfg(not(windows))]
                {
                    // For Windows PE SPT.Server.exe on Linux without binfmt_misc, fall back to Wine.
                    if self
                        .exe_path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    {
                        let mut wine_cmd = Command::new("wine");
                        wine_cmd.arg(&self.exe_path);
                        if let Some(work_dir) = self.exe_path.parent() {
                            wine_cmd.current_dir(work_dir);
                        }
                        wine_cmd
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null());

                        if let Ok(child) = wine_cmd.spawn() {
                            self.process = Some(child);
                            return true;
                        }
                    }
                }

                Logger::error(&format!(
                    "Failed to start SPT Server ({}): {}",
                    self.exe_path.display(),
                    err
                ));
                false
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.process.take()
            && let Ok(None) = child.try_wait()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for SptServer {
    fn drop(&mut self) {
        self.stop();
    }
}
