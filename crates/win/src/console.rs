use windows::Win32::System::Console::*;

/// Read one line from the console with echo turned off (for API keys).
pub fn read_secret(prompt: &str) -> Result<String, String> {
    eprint!("{prompt}");
    unsafe {
        let h = GetStdHandle(STD_INPUT_HANDLE).map_err(|e| e.to_string())?;
        let mut mode = CONSOLE_MODE(0);
        let have_console = GetConsoleMode(h, &mut mode).is_ok();
        if have_console {
            let _ = SetConsoleMode(h, CONSOLE_MODE(mode.0 & !ENABLE_ECHO_INPUT.0));
        }
        let mut line = String::new();
        let r = std::io::stdin().read_line(&mut line);
        if have_console {
            let _ = SetConsoleMode(h, mode);
            eprintln!();
        }
        r.map_err(|e| e.to_string())?;
        Ok(line.trim().to_string())
    }
}
