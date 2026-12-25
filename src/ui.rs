//! Small native window that follows the Windows light/dark app theme.
use std::{cell::{Cell,RefCell},ffi::c_void};
use windows::{core::*,Win32::{Foundation::*,Graphics::{Dwm::*,Gdi::*},System::LibraryLoader::GetModuleHandleW,UI::{Controls::*,HiDpi::GetDpiForSystem,WindowsAndMessaging::*}}};

thread_local!{static TEXT:RefCell<String>=RefCell::new(String::new()); static CHOICE:Cell<i32>=Cell::new(2);}

fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain([0]).collect()}
fn dark()->bool{
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k|k.get_value::<u32,_>("AppsUseLightTheme")).is_ok_and(|v|v==0)
}
fn gray(v:u32)->COLORREF{COLORREF(v*0x010101)}
fn px(v:i32)->i32{v*unsafe{GetDpiForSystem()} as i32/96}
const ACCENT:COLORREF=COLORREF(0x00C0_6700);
thread_local!{static FIRST:Cell<i32>=Cell::new(0);}
unsafe fn title_font()->HFONT{CreateFontW(-px(22),0,0,0,600,0,0,0,1,0,0,5,0,w!("Segoe UI"))}
unsafe fn round(dc:HDC,r:&RECT,fill_color:COLORREF,edge:COLORREF){
    let b=CreateSolidBrush(fill_color);let p=CreatePen(PS_SOLID,px(1),edge);
    let (ob,op)=(SelectObject(dc,b),SelectObject(dc,p));
    let _=RoundRect(dc,r.left,r.top,r.right,r.bottom,px(12),px(12));
    SelectObject(dc,ob);SelectObject(dc,op);let _=DeleteObject(b);let _=DeleteObject(p);
}
unsafe fn font()->HFONT{
    CreateFontW(-px(15),0,0,0,400,0,0,0,1,0,0,5,0,w!("Segoe UI"))
}
unsafe fn fill(dc:HDC,r:&RECT,v:u32){let b=CreateSolidBrush(gray(v));FillRect(dc,r,b);let _=DeleteObject(b);}
unsafe fn theme(h:HWND){
    let on=BOOL::from(dark());
    let _=DwmSetWindowAttribute(h,DWMWA_USE_IMMERSIVE_DARK_MODE,&on as *const _ as *const c_void,4);
}

unsafe extern "system" fn proc(h:HWND,m:u32,wp:WPARAM,lp:LPARAM)->LRESULT{
    let (bg,face,fg)=if dark(){(0x20,0x34,0xF0)}else{(0xFA,0xE8,0x1A)};
    match m{
        WM_PAINT=>{
            let mut ps=PAINTSTRUCT::default();
            let dc=BeginPaint(h,&mut ps);
            let mut r=RECT::default();let _=GetClientRect(h,&mut r);
            fill(dc,&r,bg);
            SetBkMode(dc,TRANSPARENT);SetTextColor(dc,gray(fg));
            if let Ok(module)=GetModuleHandleW(None){
                if let Ok(icon)=LoadImageW(HINSTANCE::from(module),PCWSTR(1 as *const u16),IMAGE_ICON,px(44),px(44),LR_DEFAULTCOLOR){
                    let _=DrawIconEx(dc,px(20),px(16),HICON(icon.0),px(44),px(44),0,None,DI_NORMAL);
                    let _=DestroyIcon(HICON(icon.0));
                }
            }
            TEXT.with(|s|{
                let s=s.borrow();
                let (title,body)=s.split_once('\n').unwrap_or(("MacAlias",s.as_str()));
                let f=title_font();let old=SelectObject(dc,f);
                let mut title:Vec<u16>=title.encode_utf16().collect();
                let mut t=RECT{left:px(76),top:px(16),right:r.right-px(20),bottom:px(60)};
                DrawTextW(dc,&mut title,&mut t,DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX);
                SelectObject(dc,old);let _=DeleteObject(f);
                let f=font();let old=SelectObject(dc,f);
                let mut body:Vec<u16>=body.encode_utf16().collect();
                let mut t=RECT{left:px(20),top:px(72),right:r.right-px(20),bottom:r.bottom};
                DrawTextW(dc,&mut body,&mut t,DT_WORDBREAK|DT_NOPREFIX);
                SelectObject(dc,old);let _=DeleteObject(f);
            });
            let _=EndPaint(h,&ps);
        }
        WM_DRAWITEM=>{
            let d=&*(lp.0 as *const DRAWITEMSTRUCT);
            let mut r=d.rcItem;
            let pressed=d.itemState.0&ODS_SELECTED.0!=0;
            let focus=d.itemState.0&ODS_FOCUS.0!=0;
            let primary=d.CtlID as i32==FIRST.get();
            fill(d.hDC,&r,bg);
            let color=if primary{if pressed{COLORREF(0x009E_5400)}else{ACCENT}}
                else if pressed{gray(if dark(){0x48}else{0xD4})}else{gray(face)};
            round(d.hDC,&r,color,if focus&&!primary{ACCENT}else{color});
            SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,gray(if primary{0xFF}else{fg}));
            let mut s=[0u16;128];let n=GetWindowTextW(d.hwndItem,&mut s) as usize;
            DrawTextW(d.hDC,&mut s[..n],&mut r,DT_CENTER|DT_VCENTER|DT_SINGLELINE|DT_NOPREFIX);
            return LRESULT(1);
        }
        WM_COMMAND=>{
            let id=(wp.0&0xffff) as i32;
            if id!=1{CHOICE.set(id);let _=DestroyWindow(h);}
        }
        WM_SETTINGCHANGE=>{theme(h);let _=RedrawWindow(h,None,None,RDW_INVALIDATE|RDW_ALLCHILDREN);}
        WM_DESTROY=>PostQuitMessage(0),
        _=>return DefWindowProcW(h,m,wp,lp),
    }
    LRESULT(0)
}

/// Shows text with stacked buttons; returns the chosen id (2 when closed).
pub fn panel(text:&str,buttons:&[(i32,&str)])->i32{
    TEXT.with(|t|*t.borrow_mut()=text.to_string());
    CHOICE.set(2);
    FIRST.set(buttons.first().map_or(0,|b|b.0));
    unsafe{
        let instance:HINSTANCE=GetModuleHandleW(None).map(|m|m.into()).unwrap_or_default();
        let class=w!("MacAliasPanel");
        RegisterClassW(&WNDCLASSW{lpfnWndProc:Some(proc),hInstance:instance,lpszClassName:class,
            hCursor:LoadCursorW(None,IDC_ARROW).unwrap_or_default(),
            hIcon:LoadIconW(instance,PCWSTR(1 as *const u16)).unwrap_or_default(),..Default::default()});
        let width=px(460);
        let f=font();
        let dc=GetDC(None);let old=SelectObject(dc,f);
        let mut measure=RECT{right:width-px(40),..Default::default()};
        let mut s:Vec<u16>=text.split_once('\n').map_or(text,|p|p.1).encode_utf16().collect();
        DrawTextW(dc,&mut s,&mut measure,DT_WORDBREAK|DT_NOPREFIX|DT_CALCRECT);
        SelectObject(dc,old);ReleaseDC(None,dc);
        let first=measure.bottom+px(90);
        let height=first+buttons.len() as i32*px(42)+px(12);
        let style=WS_CAPTION|WS_SYSMENU;
        let mut r=RECT{right:width,bottom:height,..Default::default()};
        let _=AdjustWindowRect(&mut r,style,false);
        let (ww,wh)=(r.right-r.left,r.bottom-r.top);
        let Ok(h)=CreateWindowExW(WINDOW_EX_STYLE(0),class,w!("MacAlias"),style,
            (GetSystemMetrics(SM_CXSCREEN)-ww)/2,(GetSystemMetrics(SM_CYSCREEN)-wh)/2,ww,wh,None,None,instance,None) else{return 2};
        theme(h);
        for (i,(id,label)) in buttons.iter().enumerate(){
            let label=wide(label);
            if let Ok(b)=CreateWindowExW(WINDOW_EX_STYLE(0),w!("BUTTON"),PCWSTR(label.as_ptr()),
                WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_OWNERDRAW as u32),
                px(20),first+i as i32*px(42),width-px(40),px(34),h,HMENU(*id as usize as *mut c_void),instance,None){
                SendMessageW(b,WM_SETFONT,WPARAM(f.0 as usize),LPARAM(1));
            }
        }
        let _=ShowWindow(h,SW_SHOW);let _=SetForegroundWindow(h);
        let mut m=MSG::default();
        while GetMessageW(&mut m,None,0,0).0>0{
            if !IsDialogMessageW(h,&m).as_bool(){let _=TranslateMessage(&m);DispatchMessageW(&m);}
        }
        let _=DeleteObject(f);
    }
    CHOICE.get()
}
