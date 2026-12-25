#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use zig_switch_rs::core::bookmarks::parse_edge_bookmarks_json;
use zig_switch_rs::core::config::AppConfig;
use zig_switch_rs::core::search::{dedupe_launch_items, LaunchItem, WindowItem};
use zig_switch_rs::core::state::{Mode, SwitcherState};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn run_self_test(bookmarks_file: Option<PathBuf>) -> Result<String, String> {
    let mut st = SwitcherState::new(AppConfig::default());
    st.set_windows(vec![
        WindowItem {
            hwnd_id: 101,
            title: "main.rs - Visual Studio Code".to_string(),
            exe_name: "Code".to_string(),
            exe_path: String::new(),
        },
        WindowItem {
            hwnd_id: 102,
            title: "Rust Docs - Edge".to_string(),
            exe_name: "msedge".to_string(),
            exe_path: String::new(),
        },
        WindowItem {
            hwnd_id: 103,
            title: "GitHub - Edge".to_string(),
            exe_name: "msedge".to_string(),
            exe_path: String::new(),
        },
        WindowItem {
            hwnd_id: 104,
            title: "Calendar - Edge".to_string(),
            exe_name: "msedge".to_string(),
            exe_path: String::new(),
        },
    ]);
    if st.clusters.len() != 1 || st.clusters[0].exe_name != "msedge" {
        return Err("process clustering failed".to_string());
    }
    st.push_char('r');
    st.push_char('u');
    st.push_char('s');
    st.push_char('t');
    if st.filtered_indices != vec![1] {
        return Err("window search filter failed".to_string());
    }

    let raw_bookmarks = if let Some(path) = bookmarks_file {
        fs::read_to_string(&path).map_err(|e| format!("read bookmarks fixture: {e}"))?
    } else {
        r#"{"roots":{"bookmark_bar":{"children":[{"type":"url","name":"Rust","url":"https://rust-lang.org"}]}}}"#.to_string()
    };
    st.bookmarks = parse_edge_bookmarks_json(&raw_bookmarks);
    st.query = "b:rust".to_string();
    st.refilter();
    if st.effective_mode() != Mode::Bookmarks || st.filtered_indices.is_empty() {
        return Err("bookmark prefix search failed".to_string());
    }

    st.launch_items = dedupe_launch_items(vec![
        LaunchItem {
            name: "Terminal".to_string(),
            path: "a.lnk".to_string(),
        },
        LaunchItem {
            name: "terminal".to_string(),
            path: "b.lnk".to_string(),
        },
    ]);
    if st.launch_items.len() != 1 {
        return Err("launcher deduplication failed".to_string());
    }

    Ok(format!(
        "self-test ok version={VERSION} clusters={} bookmarks={} launchers={}",
        st.clusters.len(),
        st.bookmarks.len(),
        st.launch_items.len()
    ))
}

fn handle_cli_flags(args: &[String]) -> Option<ExitCode> {
    let first = args.first().map(String::as_str)?;
    match first {
        "--version" | "-V" => {
            println!("zigswitch {VERSION}");
            Some(ExitCode::SUCCESS)
        }
        "--help" | "-h" => {
            println!(
                "zigswitch {VERSION}\n\n\
                 Keyboard-driven Windows window switcher, Edge bookmark finder, and launcher.\n\n\
                 Hotkeys: Ctrl+Space (search), Ctrl+Alt+Down/Up (Alt+Tab replacement, hook-free).\n\
                 Prefixes: b: bookmarks, s: Start Menu apps.\n\
                 Flags:\n  --version\n  --help\n  --doctor\n  --self-test [--bookmarks <file>]"
            );
            Some(ExitCode::SUCCESS)
        }
        "--doctor" => {
            let platform = if cfg!(windows) {
                "windows"
            } else {
                "non-windows"
            };
            println!("ok version={VERSION} platform={platform} hook_free=true");
            Some(ExitCode::SUCCESS)
        }
        "--self-test" => {
            let bm = args
                .windows(2)
                .find(|w| w[0] == "--bookmarks")
                .map(|w| PathBuf::from(&w[1]));
            match run_self_test(bm) {
                Ok(msg) => {
                    println!("{msg}");
                    Some(ExitCode::SUCCESS)
                }
                Err(err) => {
                    eprintln!("zigswitch self-test failed: {err}");
                    Some(ExitCode::from(1))
                }
            }
        }
        _ => None,
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(code) = handle_cli_flags(&args) {
        return code;
    }
    eprintln!("zigswitch GUI runs on Windows. Pass --self-test or --doctor on Linux.");
    ExitCode::from(1)
}

#[cfg(windows)]
fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(code) = handle_cli_flags(&args) {
        return code;
    }
    win_app::run();
    ExitCode::SUCCESS
}

#[cfg(windows)]
mod win_app {
    use std::cell::RefCell;
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    use zig_switch_rs::core::bookmarks::parse_edge_bookmarks_json;
    use zig_switch_rs::core::config::AppConfig;
    use zig_switch_rs::core::search::{
        dedupe_launch_items, strip_exe_suffix, LaunchItem, WindowItem,
    };
    use zig_switch_rs::core::state::{Mode, SwitcherState};

    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
        FillRect, GetStockObject, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
        SetWindowRgn, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
        DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE,
        FW_NORMAL, HFONT, NULL_PEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
    };
    use windows_sys::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, GetAsyncKeyState, GetKeyState, RegisterHotKey, SetActiveWindow, SetFocus,
        UnregisterHotKey, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_BACK, VK_CONTROL,
        VK_DOWN, VK_ESCAPE, VK_MENU, VK_Q, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows,
        GetClientRect, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindow,
        GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, KillTimer, LoadCursorW, MessageBoxW, PostMessageW,
        PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
        TranslateMessage, CS_DROPSHADOW, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, GW_OWNER, IDC_ARROW,
        MB_ICONERROR, MB_OK, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE,
        SW_RESTORE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_DESTROY,
        WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_PAINT, WM_SYSKEYDOWN, WM_TIMER,
        WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const HOTKEY_TOGGLE: i32 = 1;
    const HOTKEY_ALTTAB_NEXT: i32 = 2;
    const HOTKEY_ALTTAB_PREV: i32 = 3;
    const ALTTAB_TIMER_ID: usize = 1;
    const ALTTAB_POLL_MS: u32 = 50;

    const PADDING: i32 = 12;
    const ROW_HEIGHT: i32 = 32;
    const SEARCH_HEIGHT: i32 = 38;
    const LIST_GAP: i32 = 8;
    const VERSION_FOOTER_H: i32 = 18;
    const LIST_TOP: i32 = PADDING + SEARCH_HEIGHT + LIST_GAP;

    fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    fn to_wide(s: &str) -> Vec<u16> {
        let mut out: Vec<u16> = s.encode_utf16().collect();
        out.push(0);
        out
    }

    fn is_async_down(vk: u16) -> bool {
        ((unsafe { GetAsyncKeyState(vk as i32) }) as u16 & 0x8000) != 0
    }

    struct WinState {
        overlay_hwnd: HWND,
        visible: bool,
        modifier_watch: bool,
        overlay_width: i32,
        font: HFONT,
        version_font: HFONT,
        core: SwitcherState,
    }

    thread_local! {
        static STATE: RefCell<Option<WinState>> = const { RefCell::new(None) };
        static ENUM_ACC: RefCell<(HWND, Vec<WindowItem>)> = const { RefCell::new((null_mut(), Vec::new())) };
    }

    fn with_state<F, R>(f: F) -> Option<R>
    where
        F: FnOnce(&mut WinState) -> R,
    {
        STATE.with(|c| {
            let mut b = c.try_borrow_mut().ok()?;
            Some(f(b.as_mut()?))
        })
    }

    enum SwitchEffect {
        None,
        Layout {
            hwnd: HWND,
            w: i32,
            h: i32,
        },
        Show {
            hwnd: HWND,
            w: i32,
            h: i32,
            release_alt: bool,
        },
        Hide(HWND),
        ActivateWindow {
            overlay: HWND,
            target: HWND,
            release_alt: bool,
        },
        LaunchPath {
            overlay: HWND,
            path: String,
            release_alt: bool,
        },
        OpenUrl {
            overlay: HWND,
            url: String,
            release_alt: bool,
        },
    }

    unsafe fn apply_layout_hwnd(hwnd: HWND, w: i32, h: i32) {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = (sw - w) / 2;
        let y = (sh - h) / 3;
        SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let corner: u32 = DWMWCP_ROUND as u32;
        if DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        ) != 0
        {
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, 20, 20);
            if !rgn.is_null() && SetWindowRgn(hwnd, rgn, 1) == 0 {
                DeleteObject(rgn);
            }
        }
    }

    unsafe fn focus_overlay_hwnd(hwnd: HWND) {
        ShowWindow(hwnd, SW_SHOW);
        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if fg.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, null_mut())
        };
        let att = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        SetActiveWindow(hwnd);
        SetFocus(hwnd);
        if att {
            AttachThreadInput(cur_tid, fg_tid, 0);
        }
    }

    unsafe fn apply_switch_effect(effect: SwitchEffect) {
        match effect {
            SwitchEffect::None => {}
            SwitchEffect::Layout { hwnd, w, h } => {
                apply_layout_hwnd(hwnd, w, h);
                InvalidateRect(hwnd, null(), 0);
            }
            SwitchEffect::Show {
                hwnd,
                w,
                h,
                release_alt,
            } => {
                if release_alt {
                    keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
                }
                apply_layout_hwnd(hwnd, w, h);
                focus_overlay_hwnd(hwnd);
                InvalidateRect(hwnd, null(), 0);
            }
            SwitchEffect::Hide(hwnd) => {
                ShowWindow(hwnd, SW_HIDE);
            }
            SwitchEffect::ActivateWindow {
                overlay,
                target,
                release_alt,
            } => {
                ShowWindow(overlay, SW_HIDE);
                activate_hwnd(target);
                if release_alt {
                    keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            }
            SwitchEffect::LaunchPath {
                overlay,
                path,
                release_alt,
            } => {
                ShowWindow(overlay, SW_HIDE);
                let verb = to_wide("open");
                let target = to_wide(&path);
                ShellExecuteW(
                    null_mut(),
                    verb.as_ptr(),
                    target.as_ptr(),
                    null(),
                    null(),
                    SW_SHOW,
                );
                if release_alt {
                    keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            }
            SwitchEffect::OpenUrl {
                overlay,
                url,
                release_alt,
            } => {
                ShowWindow(overlay, SW_HIDE);
                let verb = to_wide("open");
                let edge = to_wide("msedge");
                let args = to_wide(&url);
                ShellExecuteW(
                    null_mut(),
                    verb.as_ptr(),
                    edge.as_ptr(),
                    args.as_ptr(),
                    null(),
                    SW_SHOW,
                );
                if release_alt {
                    keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            }
        }
    }

    unsafe extern "system" fn enum_windows_cb(hwnd: HWND, _lp: LPARAM) -> i32 {
        let skip = ENUM_ACC.with(|c| c.borrow().0);
        if hwnd == skip || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return 1;
        }
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        if (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as isize) != 0 {
            return 1;
        }

        let mut tbuf = vec![0u16; (title_len as usize).min(255) + 1];
        let n = GetWindowTextW(hwnd, tbuf.as_mut_ptr(), tbuf.len() as i32);
        let title = if n > 0 {
            String::from_utf16_lossy(&tbuf[..n as usize])
        } else {
            return 1;
        };

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let mut exe_path = String::new();
        let mut exe_name = String::new();
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !proc.is_null() {
            let mut pbuf = [0u16; 512];
            let mut plen = pbuf.len() as u32;
            if QueryFullProcessImageNameW(proc, 0, pbuf.as_mut_ptr(), &mut plen) != 0 && plen > 0 {
                exe_path = String::from_utf16_lossy(&pbuf[..plen as usize]);
                exe_name = strip_exe_suffix(&exe_path);
            }
            CloseHandle(proc);
        }

        ENUM_ACC.with(|c| {
            let mut b = c.borrow_mut();
            if b.1.len() < 256 {
                b.1.push(WindowItem {
                    hwnd_id: hwnd as usize,
                    title,
                    exe_name,
                    exe_path,
                });
            }
        });
        1
    }

    fn enumerate_windows(skip: HWND) -> Vec<WindowItem> {
        ENUM_ACC.with(|c| {
            let mut b = c.borrow_mut();
            b.0 = skip;
            b.1.clear();
        });
        unsafe {
            EnumWindows(Some(enum_windows_cb), 0);
        }
        ENUM_ACC.with(|c| std::mem::take(&mut c.borrow_mut().1))
    }

    fn scan_start_menu_dir(dir: &Path, depth: usize, out: &mut Vec<LaunchItem>) {
        if depth > 3 || out.len() >= 512 {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan_start_menu_dir(&path, depth + 1, out);
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("lnk") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        out.push(LaunchItem {
                            name: stem.to_string(),
                            path: path.to_string_lossy().into_owned(),
                        });
                    }
                }
            }
        }
    }

    fn load_launch_items() -> Vec<LaunchItem> {
        let mut raw = Vec::new();
        if let Ok(appdata) = env::var("APPDATA") {
            scan_start_menu_dir(
                &PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs"),
                0,
                &mut raw,
            );
        }
        if let Ok(progdata) = env::var("ProgramData") {
            scan_start_menu_dir(
                &PathBuf::from(progdata).join("Microsoft\\Windows\\Start Menu\\Programs"),
                0,
                &mut raw,
            );
        }
        dedupe_launch_items(raw)
    }

    fn load_edge_bookmarks() -> Vec<zig_switch_rs::core::bookmarks::Bookmark> {
        let Ok(local) = env::var("LOCALAPPDATA") else {
            return Vec::new();
        };
        let path = PathBuf::from(local).join("Microsoft\\Edge\\User Data\\Default\\Bookmarks");
        fs::read_to_string(path)
            .map(|s| parse_edge_bookmarks_json(&s))
            .unwrap_or_default()
    }

    fn register_autostart() {
        unsafe {
            let mut path_buf = [0u16; 512];
            let len = GetModuleFileNameW(null_mut(), path_buf.as_mut_ptr(), path_buf.len() as u32);
            if len == 0 || len >= path_buf.len() as u32 {
                return;
            }
            let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
            let mut hkey: HKEY = null_mut();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            ) != 0
            {
                return;
            }
            let name = to_wide("ZigSwitch");
            let byte_len = (len + 1) * 2;
            RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                REG_SZ,
                path_buf.as_ptr().cast(),
                byte_len,
            );
            RegCloseKey(hkey);
        }
    }

    fn activate_hwnd(target: HWND) {
        unsafe {
            let cur_tid = GetCurrentThreadId();
            let tgt_tid = GetWindowThreadProcessId(target, null_mut());
            let fg = GetForegroundWindow();
            let fg_tid = if fg.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg, null_mut())
            };
            let att_tgt =
                tgt_tid != 0 && tgt_tid != cur_tid && AttachThreadInput(cur_tid, tgt_tid, 1) != 0;
            let att_fg = fg_tid != 0
                && fg_tid != cur_tid
                && fg_tid != tgt_tid
                && AttachThreadInput(cur_tid, fg_tid, 1) != 0;

            if IsIconic(target) != 0 {
                ShowWindow(target, SW_RESTORE);
            } else {
                ShowWindow(target, SW_SHOW);
            }
            BringWindowToTop(target);
            SetForegroundWindow(target);
            SetActiveWindow(target);

            if att_fg {
                AttachThreadInput(cur_tid, fg_tid, 0);
            }
            if att_tgt {
                AttachThreadInput(cur_tid, tgt_tid, 0);
            }
        }
    }

    impl WinState {
        fn desired_height(&self) -> i32 {
            LIST_TOP + (self.core.visible_rows() as i32) * ROW_HEIGHT + PADDING + VERSION_FOOTER_H
        }

        fn compute_layout(&mut self) -> (i32, i32) {
            unsafe {
                let sw = GetSystemMetrics(SM_CXSCREEN);
                let w = (sw / 3).clamp(560, 720).min(sw - 80);
                self.overlay_width = w;
                (w, self.desired_height())
            }
        }

        fn prepare_layout(&mut self) -> SwitchEffect {
            let (w, h) = self.compute_layout();
            SwitchEffect::Layout {
                hwnd: self.overlay_hwnd,
                w,
                h,
            }
        }

        fn prepare_show(&mut self, release_alt: bool) -> SwitchEffect {
            let (w, h) = self.compute_layout();
            self.visible = true;
            SwitchEffect::Show {
                hwnd: self.overlay_hwnd,
                w,
                h,
                release_alt,
            }
        }

        fn start_modifier_watch(&mut self) {
            if !self.modifier_watch {
                unsafe {
                    SetTimer(self.overlay_hwnd, ALTTAB_TIMER_ID, ALTTAB_POLL_MS, None);
                }
                self.modifier_watch = true;
            }
        }

        fn stop_modifier_watch(&mut self) {
            if self.modifier_watch {
                unsafe {
                    KillTimer(self.overlay_hwnd, ALTTAB_TIMER_ID);
                }
                self.modifier_watch = false;
            }
        }

        fn prepare_hide(&mut self) -> SwitchEffect {
            self.visible = false;
            self.core.alttab_mode = false;
            self.stop_modifier_watch();
            SwitchEffect::Hide(self.overlay_hwnd)
        }

        fn refresh(&mut self) {
            self.core.clear_query();
            self.core.cluster_index = 0;
            if self.core.base_mode == Mode::Switcher {
                let wins = enumerate_windows(self.overlay_hwnd);
                self.core.set_windows(wins);
            } else {
                self.core.refilter();
            }
        }

        fn prepare_activate(&mut self, release_alt: bool) -> SwitchEffect {
            let Some(idx) = self.core.selected_target_index() else {
                return self.prepare_hide();
            };
            let overlay = self.overlay_hwnd;
            match self.core.effective_mode() {
                Mode::Switcher => {
                    let target = self.core.windows[idx].hwnd_id as HWND;
                    let _ = self.prepare_hide();
                    SwitchEffect::ActivateWindow {
                        overlay,
                        target,
                        release_alt,
                    }
                }
                Mode::Launcher => {
                    let path = self.core.launch_items[idx].path.clone();
                    let _ = self.prepare_hide();
                    SwitchEffect::LaunchPath {
                        overlay,
                        path,
                        release_alt,
                    }
                }
                Mode::Bookmarks => {
                    let url = self.core.bookmarks[idx].url.clone();
                    let _ = self.prepare_hide();
                    SwitchEffect::OpenUrl {
                        overlay,
                        url,
                        release_alt,
                    }
                }
            }
        }
    }

    unsafe fn paint(st: &WinState, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc_screen = BeginPaint(hwnd, &mut ps);
        if hdc_screen.is_null() {
            return;
        }
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(hwnd, &mut client);
        let w = client.right - client.left;
        let h = client.bottom - client.top;
        if w <= 0 || h <= 0 {
            EndPaint(hwnd, &ps);
            return;
        }
        let mem = CreateCompatibleDC(hdc_screen);
        let bmp = CreateCompatibleBitmap(hdc_screen, w, h);
        let old_bmp = SelectObject(mem, bmp);

        let br_bg = CreateSolidBrush(rgb(0x20, 0x20, 0x20));
        let br_surf = CreateSolidBrush(rgb(0x2b, 0x2b, 0x2b));
        let br_sel = CreateSolidBrush(rgb(0x33, 0x3a, 0x42));
        let pen_border = CreatePen(PS_SOLID, 1, rgb(0x3a, 0x3a, 0x3a));
        let mode = st.core.effective_mode();
        let accent = match mode {
            Mode::Switcher => rgb(0x60, 0x9d, 0xd8),
            Mode::Launcher => rgb(0x6c, 0xb7, 0x6d),
            Mode::Bookmarks => rgb(0xc0, 0x7a, 0xd9),
        };
        let br_acc = CreateSolidBrush(accent);

        FillRect(mem, &client, br_bg);
        SetBkMode(mem, TRANSPARENT as i32);

        let ob = SelectObject(mem, br_surf);
        let op = SelectObject(mem, pen_border);
        RoundRect(
            mem,
            PADDING,
            PADDING,
            w - PADDING,
            PADDING + SEARCH_HEIGHT,
            16,
            16,
        );
        SelectObject(mem, op);
        SelectObject(mem, ob);

        let of = SelectObject(mem, st.font);
        let prompt = if st.core.query.is_empty() {
            match mode {
                Mode::Switcher => "Search windows... (b: bookmarks, s: apps)",
                Mode::Launcher => "Search Start Menu apps...",
                Mode::Bookmarks => "Search Edge bookmarks...",
            }
        } else {
            st.core.query.as_str()
        };
        SetTextColor(
            mem,
            if st.core.query.is_empty() {
                rgb(0x72, 0x72, 0x72)
            } else {
                rgb(0xf3, 0xf3, 0xf3)
            },
        );
        let mut s_rc = RECT {
            left: PADDING + 12,
            top: PADDING,
            right: w - PADDING - 12,
            bottom: PADDING + SEARCH_HEIGHT,
        };
        let sw = to_wide(prompt);
        DrawTextW(
            mem,
            sw.as_ptr(),
            (sw.len() - 1) as i32,
            &mut s_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        let max_vis = st.core.visible_rows();
        if st.core.filtered_indices.is_empty() {
            SetTextColor(mem, rgb(0xa0, 0xa0, 0xa0));
            let mut rc = RECT {
                left: PADDING + 12,
                top: LIST_TOP,
                right: w - PADDING - 12,
                bottom: LIST_TOP + ROW_HEIGHT,
            };
            let empty = to_wide("No matches");
            DrawTextW(
                mem,
                empty.as_ptr(),
                (empty.len() - 1) as i32,
                &mut rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            for slot in 0..max_vis {
                let fi = st.core.scroll_offset + slot;
                let Some(&idx) = st.core.filtered_indices.get(fi) else {
                    break;
                };
                let y = LIST_TOP + (slot as i32) * ROW_HEIGHT;
                let row_rc = RECT {
                    left: PADDING,
                    top: y,
                    right: w - PADDING,
                    bottom: y + ROW_HEIGHT - 2,
                };
                if fi == st.core.selected {
                    let b = SelectObject(mem, br_sel);
                    let p = SelectObject(mem, GetStockObject(NULL_PEN));
                    RoundRect(
                        mem,
                        row_rc.left,
                        row_rc.top,
                        row_rc.right,
                        row_rc.bottom,
                        14,
                        14,
                    );
                    SelectObject(mem, p);
                    SelectObject(mem, b);
                    let marker = RECT {
                        left: row_rc.left + 2,
                        top: row_rc.top + 6,
                        right: row_rc.left + 5,
                        bottom: row_rc.bottom - 6,
                    };
                    FillRect(mem, &marker, br_acc);
                }

                let (primary, secondary) = match mode {
                    Mode::Switcher => {
                        let win = &st.core.windows[idx];
                        (win.title.as_str(), win.exe_name.as_str())
                    }
                    Mode::Launcher => (st.core.launch_items[idx].name.as_str(), "App"),
                    Mode::Bookmarks => {
                        let bm = &st.core.bookmarks[idx];
                        (bm.name.as_str(), bm.url.as_str())
                    }
                };
                SetTextColor(mem, rgb(0xf3, 0xf3, 0xf3));
                let mut prc = RECT {
                    left: row_rc.left + 14,
                    top: row_rc.top,
                    right: row_rc.right - 130,
                    bottom: row_rc.bottom,
                };
                let pw = to_wide(primary);
                DrawTextW(
                    mem,
                    pw.as_ptr(),
                    (pw.len() - 1) as i32,
                    &mut prc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );

                SetTextColor(mem, rgb(0xa0, 0xa0, 0xa0));
                let mut rrc = RECT {
                    left: row_rc.right - 124,
                    top: row_rc.top,
                    right: row_rc.right - 10,
                    bottom: row_rc.bottom,
                };
                let rw = to_wide(secondary);
                DrawTextW(
                    mem,
                    rw.as_ptr(),
                    (rw.len() - 1) as i32,
                    &mut rrc,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            }
        }

        SelectObject(mem, st.version_font);
        SetTextColor(mem, rgb(0x72, 0x72, 0x72));
        let mut frc = RECT {
            left: PADDING,
            top: h - VERSION_FOOTER_H - 4,
            right: w - PADDING,
            bottom: h - 4,
        };
        let fw = to_wide(concat!("zigswitch v", env!("CARGO_PKG_VERSION")));
        DrawTextW(
            mem,
            fw.as_ptr(),
            (fw.len() - 1) as i32,
            &mut frc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        SelectObject(mem, of);
        BitBlt(hdc_screen, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old_bmp);
        DeleteObject(br_acc);
        DeleteObject(pen_border);
        DeleteObject(br_sel);
        DeleteObject(br_surf);
        DeleteObject(br_bg);
        DeleteObject(bmp);
        DeleteDC(mem);
        EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                with_state(|st| paint(st, hwnd));
                0
            }
            WM_ERASEBKGND => 1,
            WM_TIMER if wp == ALTTAB_TIMER_ID => {
                let eff = with_state(|st| {
                    if !st.core.alttab_mode {
                        st.stop_modifier_watch();
                        return SwitchEffect::None;
                    }
                    if !is_async_down(VK_CONTROL) || !is_async_down(VK_MENU) {
                        st.stop_modifier_watch();
                        return st.prepare_activate(true);
                    }
                    SwitchEffect::None
                })
                .unwrap_or(SwitchEffect::None);
                apply_switch_effect(eff);
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let eff = with_state(|st| match wp as u16 {
                    x if x == VK_ESCAPE => st.prepare_hide(),
                    x if x == VK_RETURN => st.prepare_activate(false),
                    x if x == VK_UP => {
                        st.core.move_up();
                        InvalidateRect(hwnd, null(), 0);
                        SwitchEffect::None
                    }
                    x if x == VK_DOWN => {
                        st.core.move_down();
                        InvalidateRect(hwnd, null(), 0);
                        SwitchEffect::None
                    }
                    x if x == VK_TAB => {
                        if GetKeyState(VK_SHIFT as i32) < 0 {
                            st.core.cycle_prev();
                        } else {
                            st.core.cycle_next();
                        }
                        InvalidateRect(hwnd, null(), 0);
                        SwitchEffect::None
                    }
                    x if x == VK_Q && GetKeyState(VK_CONTROL as i32) < 0 => {
                        if let Some(removed) = st.core.remove_selected_window() {
                            PostMessageW(removed.hwnd_id as HWND, WM_CLOSE, 0, 0);
                            st.prepare_layout()
                        } else {
                            SwitchEffect::None
                        }
                    }
                    x if x == VK_SPACE => {
                        if st.core.alttab_mode {
                            st.core.alttab_mode = false;
                            st.stop_modifier_watch();
                            st.core.clear_query();
                            st.prepare_show(true)
                        } else if GetKeyState(VK_SHIFT as i32) < 0 {
                            st.core.base_mode = st.core.base_mode.cycle();
                            st.refresh();
                            st.prepare_layout()
                        } else {
                            SwitchEffect::None
                        }
                    }
                    x if x == VK_BACK => {
                        st.core.pop_char();
                        st.prepare_layout()
                    }
                    _ => SwitchEffect::None,
                })
                .unwrap_or(SwitchEffect::None);
                apply_switch_effect(eff);
                0
            }
            WM_CHAR => {
                let code = wp as u32;
                let shift_space = code == 0x20 && GetKeyState(VK_SHIFT as i32) < 0;
                if code >= 0x20 && code != 0x7F && !shift_space {
                    if let Some(ch) = char::from_u32(code) {
                        let eff = with_state(|st| {
                            st.core.push_char(ch);
                            st.prepare_layout()
                        })
                        .unwrap_or(SwitchEffect::None);
                        apply_switch_effect(eff);
                    }
                }
                0
            }
            WM_LBUTTONDOWN => {
                let mouse_y = ((lp as usize >> 16) & 0xFFFF) as u16 as i16 as i32;
                if mouse_y >= LIST_TOP {
                    let row = (mouse_y - LIST_TOP) / ROW_HEIGHT;
                    let eff = with_state(|st| {
                        let idx = st.core.scroll_offset + row as usize;
                        if idx < st.core.filtered_indices.len() {
                            st.core.selected = idx;
                            st.prepare_activate(false)
                        } else {
                            SwitchEffect::None
                        }
                    })
                    .unwrap_or(SwitchEffect::None);
                    apply_switch_effect(eff);
                }
                0
            }
            WM_ACTIVATE => {
                if (wp & 0xFFFF) == WA_INACTIVE as usize {
                    let eff = with_state(|st| {
                        if st.visible {
                            st.prepare_hide()
                        } else {
                            SwitchEffect::None
                        }
                    })
                    .unwrap_or(SwitchEffect::None);
                    apply_switch_effect(eff);
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    pub fn run() {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let cfg_path = env::var("APPDATA")
                .map(|p| PathBuf::from(p).join("zigswitch\\config.ini"))
                .unwrap_or_else(|_| PathBuf::from("config.ini"));
            let cfg = AppConfig::load_file(&cfg_path);

            if RegisterHotKey(
                null_mut(),
                HOTKEY_TOGGLE,
                MOD_CONTROL | MOD_NOREPEAT,
                VK_SPACE as u32,
            ) == 0
            {
                let msg = to_wide("Failed to register Ctrl+Space hotkey. It may be in use.");
                let title = to_wide("ZigSwitch Error");
                MessageBoxW(
                    null_mut(),
                    msg.as_ptr(),
                    title.as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
                return;
            }
            RegisterHotKey(
                null_mut(),
                HOTKEY_ALTTAB_NEXT,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_DOWN as u32,
            );
            RegisterHotKey(
                null_mut(),
                HOTKEY_ALTTAB_PREV,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_UP as u32,
            );

            let hinst = GetModuleHandleW(null());
            let cls = to_wide("ZigSwitchOverlay");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
                hIconSm: null_mut(),
            };
            if RegisterClassExW(&wc) == 0 {
                return;
            }
            let title = to_wide("ZigSwitch");
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                600,
                200,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                return;
            }

            let face = to_wide("Segoe UI Variable");
            let font = CreateFontW(
                -12,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );
            let version_font = CreateFontW(
                -10,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );

            let mut core = SwitcherState::new(cfg);
            core.launch_items = load_launch_items();
            core.bookmarks = load_edge_bookmarks();

            STATE.with(|c| {
                *c.borrow_mut() = Some(WinState {
                    overlay_hwnd: hwnd,
                    visible: false,
                    modifier_watch: false,
                    overlay_width: 600,
                    font,
                    version_font,
                    core,
                });
            });
            let init_layout = with_state(|st| st.prepare_layout()).unwrap_or(SwitchEffect::None);
            apply_switch_effect(init_layout);
            register_autostart();

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY {
                    let eff = with_state(|st| match msg.wParam as i32 {
                        HOTKEY_TOGGLE => {
                            if st.visible {
                                st.prepare_hide()
                            } else {
                                st.core.base_mode = Mode::Switcher;
                                st.core.alttab_mode = false;
                                st.refresh();
                                st.prepare_show(false)
                            }
                        }
                        HOTKEY_ALTTAB_NEXT => {
                            if st.visible && st.core.alttab_mode {
                                st.core.cycle_next();
                                InvalidateRect(st.overlay_hwnd, null(), 0);
                                SwitchEffect::None
                            } else {
                                st.core.base_mode = Mode::Switcher;
                                st.core.alttab_mode = true;
                                st.refresh();
                                if st.core.filtered_indices.len() > 1 {
                                    st.core.selected = 1;
                                }
                                st.start_modifier_watch();
                                st.prepare_show(false)
                            }
                        }
                        HOTKEY_ALTTAB_PREV => {
                            if st.visible && st.core.alttab_mode {
                                st.core.cycle_prev();
                                InvalidateRect(st.overlay_hwnd, null(), 0);
                                SwitchEffect::None
                            } else {
                                st.core.base_mode = Mode::Switcher;
                                st.core.alttab_mode = true;
                                st.refresh();
                                if st.core.filtered_indices.len() > 1 {
                                    st.core.selected = st.core.filtered_indices.len() - 1;
                                }
                                st.start_modifier_watch();
                                st.prepare_show(false)
                            }
                        }
                        _ => SwitchEffect::None,
                    })
                    .unwrap_or(SwitchEffect::None);
                    apply_switch_effect(eff);
                } else {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            with_state(|st| {
                DeleteObject(st.font);
                DeleteObject(st.version_font);
            });
            UnregisterHotKey(null_mut(), HOTKEY_TOGGLE);
            UnregisterHotKey(null_mut(), HOTKEY_ALTTAB_NEXT);
            UnregisterHotKey(null_mut(), HOTKEY_ALTTAB_PREV);
        }
    }
}
