use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, COLOR_BTNFACE, COLOR_WINDOW, CreateFontW, DeleteObject, FW_NORMAL,
    FW_SEMIBOLD, FillRect, GetDC, GetDeviceCaps, GetSysColorBrush, HDC, HFONT,
    InvalidateRect, LOGPIXELSY, OPAQUE, ReleaseDC, SetBkColor, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Controls::{
    EM_REPLACESEL, EM_SETPASSWORDCHAR, EM_SETSEL, ICC_LISTVIEW_CLASSES, ICC_STANDARD_CLASSES,
    INITCOMMONCONTROLSEX, InitCommonControlsEx, LIST_VIEW_ITEM_STATE_FLAGS, LVCF_FMT, LVCF_TEXT,
    LVCF_WIDTH, LVCFMT_LEFT, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_DELETEALLITEMS, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETCOLUMNWIDTH, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMTEXTW,
    LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_EX_GRIDLINES, LVS_REPORT, LVS_SHOWSELALWAYS,
    LVS_SINGLESEL, NM_DBLCLK, NMHDR, WC_LISTVIEWW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_GROUPBOX, BS_PUSHBUTTON,
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EN_CHANGE,
    ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER, ES_PASSWORD, ES_READONLY,
    GWLP_USERDATA, GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, HICON, HMENU, HWND_BOTTOM, IDC_ARROW, IDI_APPLICATION, IMAGE_ICON,
    IsDialogMessageW, KillTimer, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MB_ICONERROR,
    MB_OK, MINMAXINFO, MSG, MessageBoxW, MoveWindow, PostQuitMessage, RegisterClassExW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, SendMessageW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED,
    WM_DROPFILES, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_NOTIFY, WM_SETFONT, WM_SIZE, WM_TIMER,
    WNDCLASSEXW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE,
    WS_EX_CONTROLPARENT, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
    AdjustWindowRectEx, GetWindowRect,
};
use windows::core::{PCWSTR, PWSTR};

use crate::probe::{VideoInfo, probe_video};
use crate::streamer::{StreamConfig, StreamEngine, format_rtsp_url, get_local_ipv4};

const CLASS_NAME: &str = "RtspStreamerMainWindowClass";
const TIMER_POLL_ID: usize = 1;
const CF_UNICODETEXT_U32: u32 = 13;
const BST_CHECKED_USIZE: usize = 1;
const BST_UNCHECKED_USIZE: usize = 0;

// Control IDs
const ID_GRP_PLAYLIST: i32 = 100;
const ID_LISTVIEW: i32 = 101;
const ID_BTN_ADD: i32 = 102;
const ID_BTN_PLAY_ITEM: i32 = 103;
const ID_BTN_UP: i32 = 104;
const ID_BTN_DOWN: i32 = 105;
const ID_BTN_REMOVE: i32 = 106;
const ID_BTN_CLEAR: i32 = 107;
const ID_CHK_LOOP: i32 = 108;
const ID_CHK_FORCE_H264: i32 = 109;

const ID_GRP_CONFIG: i32 = 120;
const ID_LBL_PORT: i32 = 121;
const ID_EDIT_PORT: i32 = 122;
const ID_LBL_PATH: i32 = 123;
const ID_EDIT_PATH: i32 = 124;
const ID_CHK_TCP_ONLY: i32 = 125;
const ID_LBL_USER: i32 = 126;
const ID_EDIT_USER: i32 = 127;
const ID_LBL_PASS: i32 = 128;
const ID_EDIT_PASS: i32 = 129;
const ID_BTN_TOGGLE_PASS: i32 = 130;
const ID_BTN_RAND_PASS: i32 = 131;

const ID_GRP_LINKS: i32 = 140;
const ID_BTN_START_STOP: i32 = 141;
const ID_LBL_STATUS: i32 = 142;
const ID_LBL_LOCAL_URL: i32 = 143;
const ID_EDIT_LOCAL_URL: i32 = 144;
const ID_BTN_COPY_LOCAL: i32 = 145;
const ID_LBL_LAN_URL: i32 = 146;
const ID_EDIT_LAN_URL: i32 = 147;
const ID_BTN_COPY_LAN: i32 = 148;

const ID_GRP_LOG: i32 = 160;
const ID_BTN_TOGGLE_LOG: i32 = 161;
const ID_BTN_CLEAR_LOG: i32 = 162;
const ID_EDIT_LOG: i32 = 163;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn show_error_box(title: &str, message: &str) {
    let t = to_wide(title);
    let m = to_wide(message);
    unsafe {
        MessageBoxW(HWND::default(), PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    ui_font: HFONT,
    bold_font: HFONT,
    mono_font: HFONT,

    playlist: Vec<VideoInfo>,
    selected_start_index: usize,
    show_password: bool,
    log_expanded: bool,
    local_lan_ip: Option<String>,
    engine: StreamEngine,

    last_running: bool,
    last_status: String,
    last_current_index: usize,
    last_logs: Vec<String>,
    custom_status_override: Option<String>,

    // Child HWNDs
    grp_playlist: HWND,
    listview: HWND,
    btn_add: HWND,
    btn_play_item: HWND,
    btn_up: HWND,
    btn_down: HWND,
    btn_remove: HWND,
    btn_clear: HWND,
    chk_loop: HWND,
    chk_force_h264: HWND,

    grp_config: HWND,
    lbl_port: HWND,
    edit_port: HWND,
    lbl_path: HWND,
    edit_path: HWND,
    chk_tcp_only: HWND,
    lbl_user: HWND,
    edit_user: HWND,
    lbl_pass: HWND,
    edit_pass: HWND,
    btn_toggle_pass: HWND,
    btn_rand_pass: HWND,

    grp_links: HWND,
    btn_start_stop: HWND,
    lbl_status: HWND,
    lbl_local_url: HWND,
    edit_local_url: HWND,
    btn_copy_local: HWND,
    lbl_lan_url: HWND,
    edit_lan_url: HWND,
    btn_copy_lan: HWND,

    grp_log: HWND,
    btn_toggle_log: HWND,
    btn_clear_log: HWND,
    edit_log: HWND,
}

impl AppState {
    fn scale(&self, px: i32) -> i32 {
        ((px as i64 * self.dpi as i64) / 96) as i32
    }

    fn create_fonts(&mut self) {
        unsafe {
            if !self.ui_font.is_invalid() {
                let _ = DeleteObject(self.ui_font);
            }
            if !self.bold_font.is_invalid() {
                let _ = DeleteObject(self.bold_font);
            }
            if !self.mono_font.is_invalid() {
                let _ = DeleteObject(self.mono_font);
            }

            let h_ui = -((9 * self.dpi as i32) / 72);
            let h_mono = -((9 * self.dpi as i32) / 72);
            let segoe = to_wide("Segoe UI");
            let consolas = to_wide("Consolas");

            self.ui_font = CreateFontW(
                h_ui,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                1,
                0,
                0,
                CLEARTYPE_QUALITY.0 as u32,
                0,
                PCWSTR(segoe.as_ptr()),
            );
            self.bold_font = CreateFontW(
                h_ui,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                1,
                0,
                0,
                CLEARTYPE_QUALITY.0 as u32,
                0,
                PCWSTR(segoe.as_ptr()),
            );
            self.mono_font = CreateFontW(
                h_mono,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                1,
                0,
                0,
                CLEARTYPE_QUALITY.0 as u32,
                0,
                PCWSTR(consolas.as_ptr()),
            );
        }
    }

    fn apply_fonts(&self) {
        let normal_controls = [
            self.grp_playlist,
            self.listview,
            self.btn_add,
            self.btn_play_item,
            self.btn_up,
            self.btn_down,
            self.btn_remove,
            self.btn_clear,
            self.chk_loop,
            self.chk_force_h264,
            self.grp_config,
            self.lbl_port,
            self.edit_port,
            self.lbl_path,
            self.edit_path,
            self.chk_tcp_only,
            self.lbl_user,
            self.edit_user,
            self.lbl_pass,
            self.edit_pass,
            self.btn_toggle_pass,
            self.btn_rand_pass,
            self.grp_links,
            self.lbl_local_url,
            self.edit_local_url,
            self.btn_copy_local,
            self.lbl_lan_url,
            self.edit_lan_url,
            self.btn_copy_lan,
            self.grp_log,
            self.btn_toggle_log,
            self.btn_clear_log,
        ];
        unsafe {
            for ctrl in normal_controls {
                SendMessageW(ctrl, WM_SETFONT, WPARAM(self.ui_font.0 as usize), LPARAM(1));
            }
            for ctrl in [self.btn_start_stop, self.lbl_status] {
                SendMessageW(ctrl, WM_SETFONT, WPARAM(self.bold_font.0 as usize), LPARAM(1));
            }
            SendMessageW(
                self.edit_log,
                WM_SETFONT,
                WPARAM(self.mono_font.0 as usize),
                LPARAM(1),
            );
        }
    }

    fn layout(&self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(self.scale(560));
        let h = (rc.bottom - rc.top).max(self.scale(480));

        let m = self.scale(12);
        let pad = self.scale(10);
        let gap = self.scale(8);
        let btn_h = self.scale(26);
        let row_h = self.scale(24);
        let inner_w = w - 2 * m;

        // Fixed heights for Config, Links, Log header
        let config_h = self.scale(116);
        let links_h = self.scale(124);
        let log_h = if self.log_expanded {
            self.scale(172)
        } else {
            self.scale(54)
        };
        let min_playlist_h = self.scale(236);
        let playlist_h = (h - 2 * m - 3 * gap - config_h - links_h - log_h).max(min_playlist_h);

        let mut y = m;

        // 1. Playlist GroupBox
        move_ctrl(self.grp_playlist, m, y, inner_w, playlist_h);
        let side_btn_w = self.scale(96);
        let lv_x = m + pad;
        let lv_y = y + self.scale(22);
        let lv_w = inner_w - 2 * pad - side_btn_w - gap;
        let buttons_total_h = 6 * btn_h + 5 * self.scale(5);
        let lv_h = (playlist_h - self.scale(22) - pad - row_h - self.scale(8)).max(buttons_total_h);
        move_ctrl(self.listview, lv_x, lv_y, lv_w, lv_h);

        // Resize ListView columns proportionally
        unsafe {
            let col0 = self.scale(34);
            let col2 = self.scale(190);
            let col3 = self.scale(90);
            let col1 = (lv_w - col0 - col2 - col3 - self.scale(6)).max(self.scale(120));
            SendMessageW(self.listview, LVM_SETCOLUMNWIDTH, WPARAM(0), LPARAM(col0 as isize));
            SendMessageW(self.listview, LVM_SETCOLUMNWIDTH, WPARAM(1), LPARAM(col1 as isize));
            SendMessageW(self.listview, LVM_SETCOLUMNWIDTH, WPARAM(2), LPARAM(col2 as isize));
            SendMessageW(self.listview, LVM_SETCOLUMNWIDTH, WPARAM(3), LPARAM(col3 as isize));
        }

        let sb_x = lv_x + lv_w + gap;
        let mut sb_y = lv_y;
        let step_y = btn_h + self.scale(5);
        for btn in [
            self.btn_add,
            self.btn_play_item,
            self.btn_up,
            self.btn_down,
            self.btn_remove,
            self.btn_clear,
        ] {
            move_ctrl(btn, sb_x, sb_y, side_btn_w, btn_h);
            sb_y += step_y;
        }

        let chk_y = lv_y + lv_h + self.scale(6);
        move_ctrl(self.chk_loop, lv_x, chk_y, self.scale(175), row_h);
        move_ctrl(
            self.chk_force_h264,
            lv_x + self.scale(185),
            chk_y,
            self.scale(220),
            row_h,
        );

        y += playlist_h + gap;

        // 2. Config GroupBox
        move_ctrl(self.grp_config, m, y, inner_w, config_h);
        let r1_y = y + self.scale(24);
        let r2_y = r1_y + row_h + self.scale(8);
        let r3_y = r2_y + row_h + self.scale(8);

        let cx = m + pad;
        move_ctrl(self.lbl_port, cx, r1_y + self.scale(3), self.scale(72), row_h);
        move_ctrl(self.edit_port, cx + self.scale(74), r1_y, self.scale(80), row_h);

        let col2_x = cx + self.scale(174);
        move_ctrl(self.lbl_path, col2_x, r1_y + self.scale(3), self.scale(84), row_h);
        move_ctrl(
            self.edit_path,
            col2_x + self.scale(86),
            r1_y,
            (inner_w - self.scale(276)).max(self.scale(110)),
            row_h,
        );

        move_ctrl(self.lbl_user, cx, r2_y + self.scale(3), self.scale(72), row_h);
        move_ctrl(self.edit_user, cx + self.scale(74), r2_y, self.scale(80), row_h);

        move_ctrl(self.lbl_pass, col2_x, r2_y + self.scale(3), self.scale(84), row_h);
        let pass_btn_w = self.scale(76);
        let pass_edit_x = col2_x + self.scale(86);
        let pass_edit_w =
            (inner_w - self.scale(276) - 2 * pass_btn_w - 2 * self.scale(6)).max(self.scale(80));
        move_ctrl(self.edit_pass, pass_edit_x, r2_y, pass_edit_w, row_h);
        move_ctrl(
            self.btn_toggle_pass,
            pass_edit_x + pass_edit_w + self.scale(6),
            r2_y - 1,
            pass_btn_w,
            btn_h,
        );
        move_ctrl(
            self.btn_rand_pass,
            pass_edit_x + pass_edit_w + pass_btn_w + self.scale(12),
            r2_y - 1,
            pass_btn_w,
            btn_h,
        );

        move_ctrl(self.chk_tcp_only, cx, r3_y, inner_w - 2 * pad, row_h);

        y += config_h + gap;

        // 3. Links & Controls GroupBox
        move_ctrl(self.grp_links, m, y, inner_w, links_h);
        let lr1_y = y + self.scale(22);
        let lr2_y = lr1_y + self.scale(34);
        let lr3_y = lr2_y + row_h + self.scale(8);

        let start_w = self.scale(148);
        let start_h = self.scale(28);
        move_ctrl(self.btn_start_stop, cx, lr1_y, start_w, start_h);
        move_ctrl(
            self.lbl_status,
            cx + start_w + self.scale(12),
            lr1_y + self.scale(6),
            inner_w - 2 * pad - start_w - self.scale(12),
            row_h,
        );

        let url_lbl_w = self.scale(72);
        let copy_w = self.scale(84);
        let url_edit_w = (inner_w - 2 * pad - url_lbl_w - copy_w - self.scale(12)).max(self.scale(180));

        move_ctrl(self.lbl_local_url, cx, lr2_y + self.scale(3), url_lbl_w, row_h);
        move_ctrl(
            self.edit_local_url,
            cx + url_lbl_w,
            lr2_y,
            url_edit_w,
            row_h,
        );
        move_ctrl(
            self.btn_copy_local,
            cx + url_lbl_w + url_edit_w + self.scale(8),
            lr2_y - 1,
            copy_w,
            btn_h,
        );

        move_ctrl(self.lbl_lan_url, cx, lr3_y + self.scale(3), url_lbl_w, row_h);
        move_ctrl(self.edit_lan_url, cx + url_lbl_w, lr3_y, url_edit_w, row_h);
        move_ctrl(
            self.btn_copy_lan,
            cx + url_lbl_w + url_edit_w + self.scale(8),
            lr3_y - 1,
            copy_w,
            btn_h,
        );

        y += links_h + gap;

        // 4. Logs GroupBox
        move_ctrl(self.grp_log, m, y, inner_w, log_h);
        let log_btn_y = y + self.scale(20);
        let toggle_w = self.scale(136);
        let clear_log_w = self.scale(84);
        move_ctrl(self.btn_toggle_log, cx, log_btn_y, toggle_w, btn_h);
        move_ctrl(
            self.btn_clear_log,
            cx + toggle_w + self.scale(8),
            log_btn_y,
            clear_log_w,
            btn_h,
        );

        unsafe {
            let show = if self.log_expanded { SW_SHOW } else { SW_HIDE };
            let _ = ShowWindow(self.edit_log, show);
            let _ = ShowWindow(self.btn_clear_log, show);
        }

        if self.log_expanded {
            let log_box_y = log_btn_y + btn_h + self.scale(8);
            let log_box_h = (log_h - (log_box_y - y) - pad).max(self.scale(72));
            move_ctrl(self.edit_log, cx, log_box_y, inner_w - 2 * pad, log_box_h);
        }
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, true);
        }
    }

    fn refresh_urls(&self) {
        let port = get_window_text(self.edit_port)
            .trim()
            .parse::<u16>()
            .unwrap_or(8554);
        let path = get_window_text(self.edit_path);
        let user = get_window_text(self.edit_user);
        let pass = get_window_text(self.edit_pass);

        let local_url = format_rtsp_url("127.0.0.1", port, &path, &user, &pass);
        set_window_text(self.edit_local_url, &local_url);

        if let Some(lan_ip) = &self.local_lan_ip {
            let lan_url = format_rtsp_url(lan_ip, port, &path, &user, &pass);
            set_window_text(self.edit_lan_url, &lan_url);
        } else {
            set_window_text(self.edit_lan_url, "Không phát hiện IP LAN");
        }
    }

    fn refresh_playlist_view(&self) {
        unsafe {
            let prev_sel = listview_selected_index(self.listview);
            SendMessageW(self.listview, LVM_DELETEALLITEMS, WPARAM(0), LPARAM(0));

            for (idx, item) in self.playlist.iter().enumerate() {
                let num_str = to_wide(&format!("{}", idx + 1));
                let mut lvi = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: idx as i32,
                    iSubItem: 0,
                    pszText: PWSTR(num_str.as_ptr() as *mut u16),
                    ..Default::default()
                };
                let inserted = SendMessageW(
                    self.listview,
                    LVM_INSERTITEMW,
                    WPARAM(0),
                    LPARAM(&mut lvi as *mut _ as isize),
                );
                if inserted.0 >= 0 {
                    let row_idx = inserted.0 as i32;
                    listview_set_subitem(self.listview, row_idx, 1, &item.file_name());
                    listview_set_subitem(self.listview, row_idx, 2, &item.summary());
                    let state_text = if self.last_running {
                        if self.last_current_index == idx {
                            "Đang phát"
                        } else {
                            "Trong hàng chờ"
                        }
                    } else if self.selected_start_index == idx {
                        "Đã chọn"
                    } else {
                        "Sẵn sàng"
                    };
                    listview_set_subitem(self.listview, row_idx, 3, state_text);
                }
            }

            if let Some(sel) = prev_sel
                && sel < self.playlist.len()
            {
                listview_select(self.listview, sel);
            } else if !self.playlist.is_empty() {
                listview_select(
                    self.listview,
                    self.selected_start_index.min(self.playlist.len() - 1),
                );
            }
        }
    }

    fn sync_controls_enabled(&self) {
        let running = self.last_running;
        unsafe {
            let _ = EnableWindow(self.edit_port, !running);
            let _ = EnableWindow(self.edit_path, !running);
            let _ = EnableWindow(self.edit_user, !running);
            let _ = EnableWindow(self.edit_pass, !running);
            let _ = EnableWindow(self.btn_rand_pass, !running);
            let _ = EnableWindow(self.chk_tcp_only, !running);
            let _ = EnableWindow(self.btn_clear, !running && !self.playlist.is_empty());
            let _ = EnableWindow(self.btn_copy_lan, self.local_lan_ip.is_some());
        }
        set_window_text(
            self.btn_start_stop,
            if running {
                "Dừng Stream"
            } else {
                "Bắt đầu Stream"
            },
        );
        set_window_text(
            self.btn_play_item,
            if running { "Phát ngay" } else { "Chọn phát" },
        );
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        self.custom_status_override = None;
        for path in paths {
            match probe_video(&path) {
                Ok(info) => self.playlist.push(info),
                Err(e) => {
                    let msg = format!(
                        "Không đọc được {}: {e}",
                        path.file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default()
                    );
                    show_error_box("Lỗi đọc file video", &msg);
                }
            }
        }
        if !self.playlist.is_empty() && self.selected_start_index >= self.playlist.len() {
            self.selected_start_index = 0;
        }
        self.refresh_playlist_view();
        self.sync_controls_enabled();
        if self.last_running {
            self.engine.update_options(
                self.playlist.clone(),
                is_checked(self.chk_loop),
                is_checked(self.chk_force_h264),
            );
        }
    }

    fn start_or_stop(&mut self) {
        if self.engine.snapshot().running {
            self.engine.stop();
            self.poll_engine();
            return;
        }

        self.custom_status_override = None;
        if self.playlist.is_empty() {
            show_error_box(
                "Thiếu video",
                "Vui lòng chọn ít nhất 1 video trước khi bắt đầu stream.",
            );
            return;
        }

        let port_str = get_window_text(self.edit_port);
        let local_port: u16 = match port_str.trim().parse::<u16>() {
            Ok(p) if p > 0 => p,
            _ => {
                show_error_box(
                    "Port không hợp lệ",
                    "Local Port phải là số nguyên từ 1 đến 65535.",
                );
                return;
            }
        };

        let cfg = StreamConfig {
            local_port,
            stream_path: get_window_text(self.edit_path),
            username: get_window_text(self.edit_user),
            password: get_window_text(self.edit_pass),
            loop_enabled: is_checked(self.chk_loop),
            force_h264: is_checked(self.chk_force_h264),
            tcp_only_rtsp: is_checked(self.chk_tcp_only),
        };

        let start_idx = listview_selected_index(self.listview).unwrap_or(self.selected_start_index);
        self.selected_start_index = start_idx.min(self.playlist.len() - 1);
        self.engine
            .start(self.playlist.clone(), self.selected_start_index, cfg);
        self.poll_engine();
    }

    fn poll_engine(&mut self) {
        let snap = self.engine.snapshot();
        let running_changed = snap.running != self.last_running;
        let idx_changed = snap.current_index != self.last_current_index;
        let status_changed = snap.status_text != self.last_status;
        let logs_changed = snap.logs != self.last_logs;

        self.last_running = snap.running;
        self.last_current_index = snap.current_index;
        self.last_status = snap.status_text.clone();

        if running_changed || idx_changed {
            self.refresh_playlist_view();
            self.sync_controls_enabled();
        }

        if status_changed || running_changed {
            let text = self
                .custom_status_override
                .as_deref()
                .unwrap_or(&snap.status_text);
            set_window_text(self.lbl_status, &format!("Trạng thái: {text}"));
            unsafe {
                let _ = InvalidateRect(self.lbl_status, None, true);
            }
        }

        if logs_changed {
            self.update_log_edit(&snap.logs);
            self.last_logs = snap.logs;
        }
    }

    fn update_log_edit(&self, new_logs: &[String]) {
        let toggle_label = if self.log_expanded {
            format!("Ẩn nhật ký ({})", new_logs.len())
        } else {
            format!("Xem nhật ký ({})", new_logs.len())
        };
        set_window_text(self.btn_toggle_log, &toggle_label);

        let can_append = new_logs.len() >= self.last_logs.len()
            && !self.last_logs.is_empty()
            && new_logs[..self.last_logs.len()] == self.last_logs[..];

        unsafe {
            if can_append {
                if new_logs.len() > self.last_logs.len() {
                    let appended = format!(
                        "\r\n{}",
                        new_logs[self.last_logs.len()..].join("\r\n")
                    );
                    let w = to_wide(&appended);
                    let len = GetWindowTextLengthW(self.edit_log);
                    SendMessageW(self.edit_log, EM_SETSEL, WPARAM(len as usize), LPARAM(len as isize));
                    SendMessageW(
                        self.edit_log,
                        EM_REPLACESEL,
                        WPARAM(0),
                        LPARAM(w.as_ptr() as isize),
                    );
                }
            } else {
                let full = new_logs.join("\r\n");
                set_window_text(self.edit_log, &full);
                let len = GetWindowTextLengthW(self.edit_log);
                SendMessageW(self.edit_log, EM_SETSEL, WPARAM(len as usize), LPARAM(len as isize));
            }
        }
    }
}

pub fn run() -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        let hinstance: HINSTANCE = GetModuleHandleW(None)
            .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
            .into();
        let class_name = to_wide(CLASS_NAME);
        let title = to_wide("RTSP Video Streamer");

        let icon_big = LoadImageW(
            hinstance,
            PCWSTR(std::ptr::without_provenance::<u16>(1)),
            IMAGE_ICON,
            32,
            32,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_else(|| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());

        let icon_small = LoadImageW(
            hinstance,
            PCWSTR(std::ptr::without_provenance::<u16>(1)),
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or(icon_big);

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: icon_big,
            hIconSm: icon_small,
            hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };

        if RegisterClassExW(&wc) == 0 {
            CoUninitialize();
            return Err("Không thể đăng ký lớp cửa sổ Windows".to_string());
        }

        let hdc = GetDC(HWND::default());
        let sys_dpi = if !hdc.is_invalid() {
            let d = GetDeviceCaps(hdc, LOGPIXELSY).max(96) as u32;
            ReleaseDC(HWND::default(), hdc);
            d
        } else {
            96
        };
        let mut win_rc = RECT {
            left: 0,
            top: 0,
            right: (740 * sys_dpi / 96) as i32,
            bottom: (578 * sys_dpi / 96) as i32,
        };
        let _ = AdjustWindowRectEx(
            &mut win_rc,
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            false,
            WS_EX_CONTROLPARENT,
        );
        let init_w = win_rc.right - win_rc.left;
        let init_h = win_rc.bottom - win_rc.top;

        let hwnd = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            init_w,
            init_h,
            None,
            None,
            hinstance,
            None,
        )
        .map_err(|e| format!("Không thể tạo cửa sổ chính: {e}"))?;

        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        CoUninitialize();
        Ok(())
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let dpi = GetDpiForWindow(hwnd).max(96);
            let state = Box::new(create_app_state(hwnd, hinst, dpi));
            let ptr = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);

            let state_ref = &mut *ptr;
            state_ref.create_fonts();
            state_ref.apply_fonts();
            state_ref.refresh_urls();
            state_ref.refresh_playlist_view();
            state_ref.sync_controls_enabled();
            state_ref.layout();

            DragAcceptFiles(hwnd, true);
            SetTimer(hwnd, TIMER_POLL_ID, 200, None);

            let cli_files: Vec<PathBuf> = std::env::args_os()
                .skip(1)
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .collect();
            if !cli_files.is_empty() {
                state_ref.add_files(cli_files);
            }
            LRESULT(0)
        },

        WM_SIZE => unsafe {
            if let Some(state) = get_state(hwnd) {
                state.layout();
            }
            LRESULT(0)
        },

        WM_GETMINMAXINFO => unsafe {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let log_expanded = get_state(hwnd).is_some_and(|s| s.log_expanded);
            let min_client_h = if log_expanded { 696 } else { 578 };
            let mut min_rc = RECT {
                left: 0,
                top: 0,
                right: (620 * dpi / 96) as i32,
                bottom: (min_client_h * dpi / 96) as i32,
            };
            let _ = AdjustWindowRectEx(
                &mut min_rc,
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                false,
                WS_EX_CONTROLPARENT,
            );
            mmi.ptMinTrackSize = POINT {
                x: min_rc.right - min_rc.left,
                y: min_rc.bottom - min_rc.top,
            };
            LRESULT(0)
        },

        WM_ERASEBKGND => unsafe {
            let hdc = HDC(wparam.0 as *mut _);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let _ = FillRect(hdc, &rc, GetSysColorBrush(COLOR_BTNFACE));
            LRESULT(1)
        },

        WM_DPICHANGED => unsafe {
            if let Some(state) = get_state(hwnd) {
                state.dpi = (wparam.0 & 0xFFFF) as u32;
                state.create_fonts();
                state.apply_fonts();
                let rect = &*(lparam.0 as *const RECT);
                let _ = MoveWindow(
                    hwnd,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    true,
                );
                state.layout();
            }
            LRESULT(0)
        },

        WM_CTLCOLORBTN => unsafe {
            let hdc = HDC(wparam.0 as *mut _);
            let _ = SetBkMode(hdc, TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
        },

        WM_CTLCOLORSTATIC => unsafe {
            if let Some(state) = get_state(hwnd) {
                let ctrl = HWND(lparam.0 as *mut _);
                let hdc = HDC(wparam.0 as *mut _);
                if ctrl == state.edit_local_url
                    || ctrl == state.edit_lan_url
                    || ctrl == state.edit_log
                {
                    let _ = SetBkMode(hdc, OPAQUE);
                    let _ = SetBkColor(hdc, COLORREF(0x00FFFFFF));
                    return LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize);
                }
                let _ = SetBkMode(hdc, TRANSPARENT);
                if ctrl == state.lbl_status {
                    if state.last_status.starts_with("Lỗi") {
                        let _ = SetTextColor(hdc, COLORREF(0x002222CC));
                    } else if state.last_running {
                        let _ = SetTextColor(hdc, COLORREF(0x001B7A2B));
                    }
                }
                return LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        },

        WM_DROPFILES => unsafe {
            if let Some(state) = get_state(hwnd) {
                let hdrop = HDROP(wparam.0 as *mut _);
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                let mut paths = Vec::new();
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, None);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    DragQueryFileW(hdrop, i, Some(&mut buf));
                    let path_str = String::from_utf16_lossy(&buf[..len as usize]);
                    paths.push(PathBuf::from(path_str));
                }
                DragFinish(hdrop);
                state.add_files(paths);
            }
            LRESULT(0)
        },

        WM_TIMER => unsafe {
            if wparam.0 == TIMER_POLL_ID
                && let Some(state) = get_state(hwnd)
            {
                state.poll_engine();
            }
            LRESULT(0)
        },

        WM_NOTIFY => unsafe {
            let hdr = &*(lparam.0 as *const NMHDR);
            if hdr.idFrom == ID_LISTVIEW as usize
                && hdr.code == NM_DBLCLK
                && let Some(state) = get_state(hwnd)
                && let Some(idx) = listview_selected_index(state.listview)
            {
                state.selected_start_index = idx;
                if state.last_running {
                    state.engine.switch_to(idx);
                } else {
                    state.refresh_playlist_view();
                }
            }
            LRESULT(0)
        },

        WM_COMMAND => unsafe {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if let Some(state) = get_state(hwnd) {
                handle_command(state, id, code);
            }
            LRESULT(0)
        },

        WM_CLOSE => unsafe {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        },

        WM_DESTROY => unsafe {
            let _ = KillTimer(hwnd, TIMER_POLL_ID);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let mut state = Box::from_raw(ptr);
                state.engine.stop();
                if !state.ui_font.is_invalid() {
                    let _ = DeleteObject(state.ui_font);
                }
                if !state.bold_font.is_invalid() {
                    let _ = DeleteObject(state.bold_font);
                }
                if !state.mono_font.is_invalid() {
                    let _ = DeleteObject(state.mono_font);
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        },

        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn get_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &mut *ptr })
    }
}

fn handle_command(state: &mut AppState, id: i32, code: u32) {
    if code == EN_CHANGE
        && matches!(id, ID_EDIT_PORT | ID_EDIT_PATH | ID_EDIT_USER | ID_EDIT_PASS)
    {
        state.refresh_urls();
        return;
    }

    match id {
        ID_BTN_ADD => {
            if let Some(files) = rfd::FileDialog::new()
                .add_filter("Video", &["mp4", "mkv", "mov", "avi", "ts", "flv", "webm"])
                .pick_files()
            {
                state.add_files(files);
            }
        }
        ID_BTN_PLAY_ITEM => {
            if let Some(idx) = listview_selected_index(state.listview) {
                state.selected_start_index = idx;
                if state.last_running {
                    state.engine.switch_to(idx);
                } else {
                    state.refresh_playlist_view();
                }
            }
        }
        ID_BTN_UP => {
            if let Some(idx) = listview_selected_index(state.listview)
                && idx > 0
            {
                state.playlist.swap(idx, idx - 1);
                state.refresh_playlist_view();
                listview_select(state.listview, idx - 1);
                if state.last_running {
                    state.engine.update_options(
                        state.playlist.clone(),
                        is_checked(state.chk_loop),
                        is_checked(state.chk_force_h264),
                    );
                }
            }
        }
        ID_BTN_DOWN => {
            if let Some(idx) = listview_selected_index(state.listview)
                && idx + 1 < state.playlist.len()
            {
                state.playlist.swap(idx, idx + 1);
                state.refresh_playlist_view();
                listview_select(state.listview, idx + 1);
                if state.last_running {
                    state.engine.update_options(
                        state.playlist.clone(),
                        is_checked(state.chk_loop),
                        is_checked(state.chk_force_h264),
                    );
                }
            }
        }
        ID_BTN_REMOVE => {
            if let Some(idx) = listview_selected_index(state.listview) {
                if state.last_running && state.playlist.len() <= 1 {
                    return;
                }
                state.playlist.remove(idx);
                if state.selected_start_index >= state.playlist.len() {
                    state.selected_start_index = state.playlist.len().saturating_sub(1);
                }
                state.refresh_playlist_view();
                state.sync_controls_enabled();
                if state.last_running {
                    state.engine.update_options(
                        state.playlist.clone(),
                        is_checked(state.chk_loop),
                        is_checked(state.chk_force_h264),
                    );
                }
            }
        }
        ID_BTN_CLEAR => {
            if !state.last_running {
                state.playlist.clear();
                state.selected_start_index = 0;
                state.refresh_playlist_view();
                state.sync_controls_enabled();
            }
        }
        ID_CHK_LOOP | ID_CHK_FORCE_H264 => {
            if state.last_running {
                state.engine.update_options(
                    state.playlist.clone(),
                    is_checked(state.chk_loop),
                    is_checked(state.chk_force_h264),
                );
            }
        }
        ID_BTN_TOGGLE_PASS => {
            state.show_password = !state.show_password;
            unsafe {
                let ch = if state.show_password { 0usize } else { 0x25CFusize };
                SendMessageW(state.edit_pass, EM_SETPASSWORDCHAR, WPARAM(ch), LPARAM(0));
                let _ = InvalidateRect(state.edit_pass, None, true);
            }
            set_window_text(
                state.btn_toggle_pass,
                if state.show_password { "Ẩn" } else { "Hiện" },
            );
        }
        ID_BTN_RAND_PASS => {
            let new_pass = generate_password();
            set_window_text(state.edit_pass, &new_pass);
            state.refresh_urls();
        }
        ID_BTN_START_STOP => state.start_or_stop(),
        ID_BTN_COPY_LOCAL => {
            let url = get_window_text(state.edit_local_url);
            if copy_to_clipboard(state.hwnd, &url) {
                set_window_text(state.lbl_status, "Trạng thái: Đã sao chép Local URL");
            }
        }
        ID_BTN_COPY_LAN => {
            let url = get_window_text(state.edit_lan_url);
            if copy_to_clipboard(state.hwnd, &url) {
                set_window_text(state.lbl_status, "Trạng thái: Đã sao chép LAN URL");
            }
        }
        ID_BTN_TOGGLE_LOG => {
            state.log_expanded = !state.log_expanded;
            let toggle_label = if state.log_expanded {
                format!("Ẩn nhật ký ({})", state.last_logs.len())
            } else {
                format!("Xem nhật ký ({})", state.last_logs.len())
            };
            set_window_text(state.btn_toggle_log, &toggle_label);
            let delta = state.scale(172 - 54);
            unsafe {
                let mut rc = RECT::default();
                if GetWindowRect(state.hwnd, &mut rc).is_ok() {
                    let cur_w = rc.right - rc.left;
                    let cur_h = rc.bottom - rc.top;
                    let new_h = if state.log_expanded {
                        cur_h + delta
                    } else {
                        (cur_h - delta).max(state.scale(578))
                    };
                    let _ = SetWindowPos(
                        state.hwnd,
                        None,
                        0,
                        0,
                        cur_w,
                        new_h,
                        SWP_NOMOVE | SWP_NOZORDER,
                    );
                }
            }
            state.layout();
        }
        ID_BTN_CLEAR_LOG => {
            set_window_text(state.edit_log, "");
            state.last_logs.clear();
            set_window_text(state.btn_toggle_log, "Ẩn nhật ký (0)");
        }
        _ => {}
    }
}

unsafe fn create_app_state(hwnd: HWND, hinst: HINSTANCE, dpi: u32) -> AppState {
    let grp_playlist = create_ctrl(
        hwnd,
        hinst,
        "BUTTON",
        " Nguồn video && Danh sách phát ",
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        0,
        ID_GRP_PLAYLIST,
    );

    let lv_class = WC_LISTVIEWW;
    let lv_name = to_wide("");
    let listview = unsafe {
        CreateWindowExW(
            WS_EX_CLIENTEDGE,
            lv_class,
            PCWSTR(lv_name.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_BORDER
                | WINDOW_STYLE(LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS),
            0,
            0,
            100,
            100,
            hwnd,
            HMENU(ID_LISTVIEW as *mut _),
            hinst,
            None,
        )
    }
    .unwrap_or_default();

    unsafe {
        SendMessageW(
            listview,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            WPARAM(0),
            LPARAM((LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_DOUBLEBUFFER) as isize),
        );
        for (i, (title, w)) in [("#", 34), ("Tên file", 210), ("Thông số", 190), ("Trạng thái", 90)]
            .into_iter()
            .enumerate()
        {
            let col_txt = to_wide(title);
            let mut col = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH | LVCF_FMT,
                fmt: LVCFMT_LEFT,
                cx: w,
                pszText: PWSTR(col_txt.as_ptr() as *mut u16),
                ..Default::default()
            };
            SendMessageW(
                listview,
                LVM_INSERTCOLUMNW,
                WPARAM(i),
                LPARAM(&mut col as *mut _ as isize),
            );
        }
    }

    let btn_add = create_btn(hwnd, hinst, "Thêm video...", ID_BTN_ADD, false);
    let btn_play_item = create_btn(hwnd, hinst, "Chọn phát", ID_BTN_PLAY_ITEM, false);
    let btn_up = create_btn(hwnd, hinst, "Lên", ID_BTN_UP, false);
    let btn_down = create_btn(hwnd, hinst, "Xuống", ID_BTN_DOWN, false);
    let btn_remove = create_btn(hwnd, hinst, "Xóa", ID_BTN_REMOVE, false);
    let btn_clear = create_btn(hwnd, hinst, "Xóa hết", ID_BTN_CLEAR, false);

    let chk_loop = create_chk(hwnd, hinst, "Lặp vô hạn (Loop)", ID_CHK_LOOP, true);
    let chk_force_h264 = create_chk(
        hwnd,
        hinst,
        "Luôn transcode sang H.264",
        ID_CHK_FORCE_H264,
        false,
    );

    let grp_config = create_ctrl(
        hwnd,
        hinst,
        "BUTTON",
        " Cấu hình RTSP Local && Xác thực ",
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        0,
        ID_GRP_CONFIG,
    );
    let lbl_port = create_label(hwnd, hinst, "Local Port:", ID_LBL_PORT);
    let edit_port = create_edit(hwnd, hinst, "8554", ID_EDIT_PORT, ES_NUMBER as u32, false);
    let lbl_path = create_label(hwnd, hinst, "Stream Path:", ID_LBL_PATH);
    let edit_path = create_edit(hwnd, hinst, "live", ID_EDIT_PATH, 0, false);
    let lbl_user = create_label(hwnd, hinst, "Username:", ID_LBL_USER);
    let edit_user = create_edit(hwnd, hinst, "admin", ID_EDIT_USER, 0, false);
    let lbl_pass = create_label(hwnd, hinst, "Password:", ID_LBL_PASS);
    let init_pass = generate_password();
    let edit_pass = create_edit(
        hwnd,
        hinst,
        &init_pass,
        ID_EDIT_PASS,
        ES_PASSWORD as u32,
        false,
    );
    unsafe {
        SendMessageW(edit_pass, EM_SETPASSWORDCHAR, WPARAM(0), LPARAM(0));
    }
    let btn_toggle_pass = create_btn(hwnd, hinst, "Ẩn", ID_BTN_TOGGLE_PASS, false);
    let btn_rand_pass = create_btn(hwnd, hinst, "Ngẫu nhiên", ID_BTN_RAND_PASS, false);
    let chk_tcp_only = create_chk(
        hwnd,
        hinst,
        "Chỉ dùng RTSP qua TCP (ổn định hơn cho đa số trình phát)",
        ID_CHK_TCP_ONLY,
        true,
    );

    let grp_links = create_ctrl(
        hwnd,
        hinst,
        "BUTTON",
        " Điều khiển && Đường dẫn RTSP ",
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        0,
        ID_GRP_LINKS,
    );
    let btn_start_stop = create_btn(hwnd, hinst, "Bắt đầu Stream", ID_BTN_START_STOP, true);
    let lbl_status = create_label(hwnd, hinst, "Trạng thái: Đang dừng", ID_LBL_STATUS);
    let lbl_local_url = create_label(hwnd, hinst, "Local URL:", ID_LBL_LOCAL_URL);
    let edit_local_url = create_edit(hwnd, hinst, "", ID_EDIT_LOCAL_URL, 0, true);
    let btn_copy_local = create_btn(hwnd, hinst, "Sao chép", ID_BTN_COPY_LOCAL, false);
    let lbl_lan_url = create_label(hwnd, hinst, "LAN URL:", ID_LBL_LAN_URL);
    let edit_lan_url = create_edit(hwnd, hinst, "", ID_EDIT_LAN_URL, 0, true);
    let btn_copy_lan = create_btn(hwnd, hinst, "Sao chép", ID_BTN_COPY_LAN, false);

    let grp_log = create_ctrl(
        hwnd,
        hinst,
        "BUTTON",
        " Nhật ký hoạt động ",
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
        0,
        ID_GRP_LOG,
    );
    let btn_toggle_log = create_btn(hwnd, hinst, "Xem nhật ký (0)", ID_BTN_TOGGLE_LOG, false);
    let btn_clear_log = create_btn(hwnd, hinst, "Xóa log", ID_BTN_CLEAR_LOG, false);
    let edit_log = create_ctrl(
        hwnd,
        hinst,
        "EDIT",
        "",
        WS_CHILD
            | WS_CLIPSIBLINGS
            | WS_VSCROLL
            | WINDOW_STYLE(ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_READONLY as u32),
        WS_EX_CLIENTEDGE.0,
        ID_EDIT_LOG,
    );

    // Keep GroupBoxes at the bottom of Z-order so enclosed sibling controls are never clipped.
    unsafe {
        for grp in [grp_playlist, grp_config, grp_links, grp_log] {
            let _ = SetWindowPos(
                grp,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    AppState {
        hwnd,
        dpi,
        ui_font: HFONT::default(),
        bold_font: HFONT::default(),
        mono_font: HFONT::default(),
        playlist: Vec::new(),
        selected_start_index: 0,
        show_password: true,
        log_expanded: false,
        local_lan_ip: get_local_ipv4().map(|ip| ip.to_string()),
        engine: StreamEngine::new(),
        last_running: false,
        last_status: "Đang dừng".to_string(),
        last_current_index: 0,
        last_logs: Vec::new(),
        custom_status_override: None,
        grp_playlist,
        listview,
        btn_add,
        btn_play_item,
        btn_up,
        btn_down,
        btn_remove,
        btn_clear,
        chk_loop,
        chk_force_h264,
        grp_config,
        lbl_port,
        edit_port,
        lbl_path,
        edit_path,
        chk_tcp_only,
        lbl_user,
        edit_user,
        lbl_pass,
        edit_pass,
        btn_toggle_pass,
        btn_rand_pass,
        grp_links,
        btn_start_stop,
        lbl_status,
        lbl_local_url,
        edit_local_url,
        btn_copy_local,
        lbl_lan_url,
        edit_lan_url,
        btn_copy_lan,
        grp_log,
        btn_toggle_log,
        btn_clear_log,
        edit_log,
    }
}

fn create_ctrl(
    parent: HWND,
    hinst: HINSTANCE,
    class_name: &str,
    text: &str,
    style: WINDOW_STYLE,
    ex_style: u32,
    id: i32,
) -> HWND {
    let cls = to_wide(class_name);
    let txt = to_wide(text);
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(ex_style),
            PCWSTR(cls.as_ptr()),
            PCWSTR(txt.as_ptr()),
            style | WS_CLIPSIBLINGS,
            0,
            0,
            100,
            24,
            parent,
            HMENU(id as *mut _),
            hinst,
            None,
        )
        .unwrap_or_default()
    }
}

fn create_btn(parent: HWND, hinst: HINSTANCE, text: &str, id: i32, default_btn: bool) -> HWND {
    let style = WS_CHILD
        | WS_VISIBLE
        | WS_TABSTOP
        | WINDOW_STYLE(if default_btn { BS_DEFPUSHBUTTON } else { BS_PUSHBUTTON } as u32);
    create_ctrl(parent, hinst, "BUTTON", text, style, 0, id)
}

fn create_chk(parent: HWND, hinst: HINSTANCE, text: &str, id: i32, checked: bool) -> HWND {
    let hwnd = create_ctrl(
        parent,
        hinst,
        "BUTTON",
        text,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        0,
        id,
    );
    unsafe {
        SendMessageW(
            hwnd,
            BM_SETCHECK,
            WPARAM(if checked { BST_CHECKED_USIZE } else { BST_UNCHECKED_USIZE }),
            LPARAM(0),
        );
    }
    hwnd
}

fn create_label(parent: HWND, hinst: HINSTANCE, text: &str, id: i32) -> HWND {
    create_ctrl(parent, hinst, "STATIC", text, WS_CHILD | WS_VISIBLE, 0, id)
}

fn create_edit(
    parent: HWND,
    hinst: HINSTANCE,
    text: &str,
    id: i32,
    extra_style: u32,
    readonly: bool,
) -> HWND {
    let mut style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32 | extra_style);
    if readonly {
        style |= WINDOW_STYLE(ES_READONLY as u32);
    }
    create_ctrl(parent, hinst, "EDIT", text, style, WS_EX_CLIENTEDGE.0, id)
}

fn move_ctrl(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let _ = MoveWindow(hwnd, x, y, w, h, true);
    }
}

fn set_window_text(hwnd: HWND, text: &str) {
    let wide = to_wide(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
    }
}

fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

fn is_checked(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED_USIZE }
}

fn listview_set_subitem(lv: HWND, row: i32, col: i32, text: &str) {
    let wide = to_wide(text);
    let mut lvi = LVITEMW {
        iSubItem: col,
        pszText: PWSTR(wide.as_ptr() as *mut u16),
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            lv,
            LVM_SETITEMTEXTW,
            WPARAM(row as usize),
            LPARAM(&mut lvi as *mut _ as isize),
        );
    }
}

fn listview_selected_index(lv: HWND) -> Option<usize> {
    const LVM_GETNEXTITEM: u32 = 0x100C;
    const LVNI_SELECTED: isize = 0x0002;
    let idx = unsafe { SendMessageW(lv, LVM_GETNEXTITEM, WPARAM(usize::MAX), LPARAM(LVNI_SELECTED)).0 };
    if idx >= 0 { Some(idx as usize) } else { None }
}

fn listview_select(lv: HWND, row: usize) {
    const LVM_SETITEMSTATE: u32 = 0x102B;
    const LVIS_SELECTED: u32 = 0x0002;
    const LVIS_FOCUSED: u32 = 0x0001;
    let mut lvi = LVITEMW {
        stateMask: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED | LVIS_FOCUSED),
        state: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED | LVIS_FOCUSED),
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            lv,
            LVM_SETITEMSTATE,
            WPARAM(row),
            LPARAM(&mut lvi as *mut _ as isize),
        );
    }
}

fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    let wide = to_wide(text);
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            let _ = CloseClipboard();
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(
            CF_UNICODETEXT_U32,
            windows::Win32::Foundation::HANDLE(hmem.0),
        )
        .is_ok();
        let _ = CloseClipboard();
        ok
    }
}

fn generate_password() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(123456789);
    let mut out = String::with_capacity(8);
    for _ in 0..8 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let idx = ((seed >> 32) as usize) % CHARSET.len();
        out.push(CHARSET[idx] as char);
    }
    out
}
