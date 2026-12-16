//! In-memory Win32 dialog. Windows supplies keyboard navigation, IME, paste,
//! undo and the modal message loop on the calling UI thread.
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{DRAWITEMSTRUCT, EM_LIMITTEXT, EM_SETSEL, ODS_FOCUS, ODS_SELECTED},
        Input::KeyboardAndMouse::GetActiveWindow,
        WindowsAndMessaging::*,
    },
};

const INPUT: i32 = 101;
const LABEL: i32 = 102;

struct Prompt {
    title: Vec<u16>,
    hint: Vec<u16>,
    initial: Vec<u16>,
    result: Vec<u16>,
}

// Standard DLGTEMPLATE and DLGITEMTEMPLATE records are arrays of WORDs.
// The start of the template and each individual control must be DWORD aligned.
#[repr(align(4))]
struct Template([u16; 128]);

fn template(topmost: bool) -> Template {
    let style = WS_CAPTION
        | WS_SYSMENU
        | (DS_CENTER | DS_SETFONT | DS_MODALFRAME | DS_SETFOREGROUND) as u32;
    let mut data = vec![
        style as u16,
        (style >> 16) as u16,
        if topmost { WS_EX_TOPMOST as u16 } else { 0 },
        0,
        4,
        0,
        0,
        268,
        108,
        0,
        0,
        0,
        10,
    ];
    data.extend("Segoe UI".encode_utf16());
    data.push(0);
    for (id, class, flags, x, y, w, h, text) in [
        (LABEL, 0x82, 0, 14, 11, 240, 15, ""),
        (
            INPUT,
            0x81,
            WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
            14,
            31,
            240,
            22,
            "",
        ),
        (
            IDCANCEL,
            0x80,
            WS_TABSTOP | BS_OWNERDRAW as u32,
            108,
            72,
            68,
            22,
            "Cancel",
        ),
        (
            IDOK,
            0x80,
            WS_TABSTOP | BS_OWNERDRAW as u32,
            186,
            72,
            68,
            22,
            "Save",
        ),
    ] {
        if data.len() % 2 != 0 {
            data.push(0);
        }
        let bits = flags | WS_CHILD | WS_VISIBLE;
        data.extend([
            bits as u16,
            (bits >> 16) as u16,
            0,
            0,
            x,
            y,
            w,
            h,
            id as u16,
            0xffff,
            class,
        ]);
        data.extend(text.encode_utf16());
        data.extend([0, 0]);
    }
    let mut out = Template([0; 128]);
    out.0[..data.len()].copy_from_slice(&data);
    out
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn ask(title: &str, prompt: &str, initial: &str, limit: usize) -> Option<String> {
    let mut context = Prompt {
        title: wide(title),
        hint: wide(prompt),
        initial: wide(initial),
        result: vec![0; limit.clamp(1, 1024) + 1],
    };
    // The template and context both outlive every callback made by DialogBox.
    let value = unsafe {
        let parent = GetActiveWindow();
        let tpl = template(parent.is_null());
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            tpl.0.as_ptr().cast(),
            parent,
            Some(proc),
            (&mut context as *mut Prompt) as isize,
        )
    };
    if value != IDOK as isize {
        return None;
    }
    let end = context.result.iter().position(|&u| u == 0)?;
    Some(
        String::from_utf16_lossy(&context.result[..end])
            .trim()
            .to_owned(),
    )
}

unsafe extern "system" fn proc(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> isize {
    unsafe {
        match m {
            WM_INITDIALOG => {
                SetWindowLongPtrW(h, GWLP_USERDATA, b);
                let cfg = &*(b as *const Prompt);
                let dark = 1i32;
                DwmSetWindowAttribute(
                    h,
                    DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                    (&dark as *const i32).cast(),
                    4,
                );
                SetWindowTextW(h, cfg.title.as_ptr());
                SetDlgItemTextW(h, LABEL, cfg.hint.as_ptr());
                let input = GetDlgItem(h, INPUT);
                SendMessageW(input, EM_LIMITTEXT, cfg.result.len() - 1, 0);
                SetWindowTextW(input, cfg.initial.as_ptr());
                SendMessageW(input, EM_SETSEL, 0, -1);
                SendMessageW(h, DM_SETDEFID, IDOK as usize, 0);
                1
            }
            WM_COMMAND => match (a & 0xffff) as i32 {
                IDOK => {
                    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Prompt;
                    if ptr.is_null() {
                        return 0;
                    }
                    let buf = &mut (*ptr).result;
                    GetDlgItemTextW(h, INPUT, buf.as_mut_ptr(), buf.len() as i32);
                    EndDialog(h, IDOK as isize);
                    1
                }
                IDCANCEL => {
                    EndDialog(h, 0);
                    1
                }
                _ => 0,
            },
            WM_CLOSE => {
                EndDialog(h, 0);
                1
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
                let dc = a as HDC;
                let color = if m == WM_CTLCOLOREDIT {
                    0x322b29
                } else {
                    0x201b19
                };
                SetTextColor(dc, 0xf7f5f5);
                SetBkColor(dc, color);
                SetDCBrushColor(dc, color);
                GetStockObject(DC_BRUSH) as isize
            }
            WM_DRAWITEM if b != 0 => {
                let item = &*(b as *const DRAWITEMSTRUCT);
                let dc = item.hDC;
                let accept = item.CtlID == IDOK as u32;
                let pressed = item.itemState & ODS_SELECTED != 0;
                let mut r = item.rcItem;
                let prev = SaveDC(dc);
                SelectObject(dc, GetStockObject(NULL_PEN));
                SelectObject(dc, GetStockObject(DC_BRUSH));
                SetDCBrushColor(dc, 0x201b19);
                FillRect(dc, &r, GetStockObject(DC_BRUSH));
                SetDCBrushColor(
                    dc,
                    match (accept, pressed) {
                        (true, false) => 0x4e87ff,
                        (true, true) => 0x3368db,
                        (false, false) => 0x403937,
                        (false, true) => 0x524946,
                    },
                );
                RoundRect(dc, r.left, r.top, r.right, r.bottom, 13, 13);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, if accept { 0x101722 } else { 0xffffff });
                let mut label = wide(if accept { "Save" } else { "Cancel" });
                DrawTextW(
                    dc,
                    label.as_mut_ptr(),
                    -1,
                    &mut r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                if item.itemState & ODS_FOCUS != 0 {
                    InflateRect(&mut r, -3, -3);
                    DrawFocusRect(dc, &r);
                }
                RestoreDC(dc, prev);
                1
            }
            _ => 0,
        }
    }
}
