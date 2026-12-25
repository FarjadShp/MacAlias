use crate::alias;
use std::{ffi::{c_void,OsStr},os::windows::ffi::OsStrExt,path::{Path,PathBuf}};
use windows::{core::*,Win32::{Foundation::*,Storage::FileSystem::*,System::{Com::*,Threading::*},UI::{Controls::*,Shell::*,WindowsAndMessaging::*}}};

fn w(s:impl AsRef<OsStr>)->Vec<u16>{s.as_ref().encode_wide().chain([0]).collect()}
fn msg(text:&str,style:MESSAGEBOX_STYLE)->MESSAGEBOX_RESULT{
    let kind=style.0&0xf;
    let buttons:&[(i32,&str)]=if kind==MB_RETRYCANCEL.0{&[(IDRETRY.0,"Retry"),(IDCANCEL.0,"Cancel")]}
        else if kind==MB_YESNO.0{&[(IDYES.0,"Yes"),(IDNO.0,"No")]}else{&[(IDCANCEL.0,"OK")]};
    MESSAGEBOX_RESULT(crate::ui::panel(&format!("MacAlias\n{text}"),buttons))
}

fn label(root:&str)->Option<String>{
    let mut b=[0u16;261];
    unsafe{GetVolumeInformationW(PCWSTR(w(root).as_ptr()),Some(&mut b),None,None,None,None).ok()?}
    Some(String::from_utf16_lossy(&b[..b.iter().position(|&c|c==0)?]))
}

fn drives_labeled(vol:&str)->Vec<String>{
    let mask=unsafe{GetLogicalDrives()};
    (0..26u8).filter(|i|mask&(1u32<<i)!=0).map(|i|format!("{}:\\",(b'A'+i) as char))
        .filter(|r|label(r).is_some_and(|l|l.to_lowercase()==vol.to_lowercase())).collect()
}

/// Opt-in background helper: hides Mac files each time the chosen drive is connected.
fn watch(){
    // The handle stays open for the life of the process (single watcher).
    let lock=unsafe{CreateMutexW(None,false,w!("Local\\MacAlias.Watch"))};
    if lock.is_err()||unsafe{GetLastError()}==ERROR_ALREADY_EXISTS{return}
    let mut seen:Vec<String>=Vec::new();
    while let Some((vol,rel))=reg::auto_get(){
        let now=drives_labeled(&vol);
        for r in now.iter().filter(|r|!seen.contains(r)){set_mac_files(&Path::new(r).join(&rel),true);}
        seen=now;
        std::thread::sleep(std::time::Duration::from_secs(5));
    }
}

fn enable_auto(dir:&Path){
    let full=dir.to_string_lossy();
    let (Some(root),Some(rel))=(full.get(..3),full.get(3..)) else{return};
    let Some(vol)=label(root).filter(|l|!l.is_empty()&&root.ends_with(":\\")) else{
        msg("Choose a folder on a drive that has a volume name.",MB_ICONWARNING);return
    };
    set_mac_files(dir,true);
    match reg::auto_set(&vol,rel){
        Ok(())=>{
            if let Ok(exe)=std::env::current_exe(){let _=std::process::Command::new(exe).arg("--watch").spawn();}
            msg(&format!("Auto-hide is on for drive \"{vol}\"."),MB_ICONINFORMATION);
        }
        Err(e)=>{msg(&e.to_string(),MB_ICONERROR);}
    }
}

fn resolve(file:&Path)->std::result::Result<PathBuf,String>{
    let bytes=std::fs::read(file).map_err(|e|format!("Cannot read the alias:\n{e}"))?;
    let t=alias::parse(&bytes).ok_or("This is not a supported macOS alias, or it is damaged.")?;
    let shown=t.parts.join("\\");
    let vol=t.volume.ok_or(format!("The target is on the Mac's internal disk and cannot be reached from Windows:\n/{}",t.parts.join("/")))?;
    let drives=drives_labeled(&vol);
    if drives.is_empty(){return Err(format!("Drive \"{vol}\" is not connected.\nConnect it and press Retry."))}
    let mut hits:Vec<PathBuf>=drives.iter().filter_map(|r|alias::walk(Path::new(r),&t.parts)).collect();
    match hits.len(){
        1=>Ok(hits.remove(0)),
        0=>{
            let (mut strong,mut weak,mut full)=(vec![],vec![],true);
            for r in &drives{full&=alias::search(Path::new(r),&t.parts,&mut strong,&mut weak);}
            let sure=full&&strong.len()==1;
            let mut found=if strong.is_empty(){weak}else{strong};
            if found.len()==1{
                let p=found.remove(0);
                if sure||msg(&format!("The target is not at its old location. Open this one instead?\n\n{}",p.display()),MB_YESNO|MB_ICONQUESTION)==IDYES{return Ok(p)}
                return Err("Cancelled.".into())
            }
            let list:Vec<String>=found.iter().take(5).map(|p|p.display().to_string()).collect();
            Err(format!("Target not found on \"{vol}\":\n{shown}\n{}",if list.is_empty(){String::new()}else{format!("\nSeveral items have this name, so none was chosen:\n{}",list.join("\n"))}))
        }
        _=>Err(format!("Several drives named \"{vol}\" contain this path. Disconnect one and press Retry.\n{shown}")),
    }
}

fn shell_open(p:&Path)->bool{
    unsafe{ShellExecuteW(None,w!("open"),PCWSTR(w(p).as_ptr()),None,None,SW_SHOWNORMAL).0 as usize>32}
}

unsafe extern "system" fn top(h:HWND,out:LPARAM)->BOOL{
    let mut c=[0u16;64];
    let n=GetClassNameW(h,&mut c) as usize;
    if IsWindowVisible(h).as_bool()&&String::from_utf16_lossy(&c[..n])=="CabinetWClass"{
        *(out.0 as *mut HWND)=h;return FALSE;
    }
    TRUE
}

/// Navigate the topmost Explorer window (its active tab), keeping Back history.
unsafe fn navigate(dir:&Path)->Result<bool>{
    let mut h=HWND::default();
    let _=EnumWindows(Some(top),LPARAM(&mut h as *mut _ as isize));
    if h.0.is_null(){return Ok(false)}
    let tab=FindWindowExW(h,None,w!("ShellTabWindowClass"),None).ok();
    let all:IShellWindows=CoCreateInstance(&ShellWindows,None,CLSCTX_ALL)?;
    for i in 0..all.Count()?{
        let Ok(d)=all.Item(&VARIANT::from(i)) else{continue};
        let Ok(b)=d.cast::<IWebBrowser2>() else{continue};
        if b.HWND().map(|x|x.0 as isize).ok()!=Some(h.0 as isize){continue}
        if let Some(tab)=tab{
            let sb:IShellBrowser=b.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            if sb.GetWindow()?!=tab{continue}
        }
        let url=VARIANT::from(BSTR::from_wide(&w(dir)[..w(dir).len()-1])?);
        let none=VARIANT::default();
        b.Navigate2(&url,Some(&none),Some(&none),Some(&none),Some(&none))?;
        if IsIconic(h).as_bool(){let _=ShowWindow(h,SW_RESTORE);}
        let _=SetForegroundWindow(h);
        return Ok(true);
    }
    Ok(false)
}

fn open(file:&Path){
    loop{
        // Serialize simultaneous launches; each process exits after its request.
        let lock=unsafe{CreateMutexW(None,false,w!("Local\\MacAlias.Open"))}.ok();
        if let Some(l)=lock{unsafe{WaitForSingleObject(l,15000);}}
        let res=resolve(file).and_then(|p|{
            let ok=if p.is_dir(){unsafe{navigate(&p)}.unwrap_or(false)||shell_open(&p)}else{shell_open(&p)};
            ok.then_some(()).ok_or(format!("Windows could not open:\n{}",p.display()))
        });
        if let Some(l)=lock{unsafe{let _=ReleaseMutex(l);let _=CloseHandle(l);}}
        match res{
            Ok(())=>return,
            Err(e)=>if msg(&format!("{e}\n\nAlias: {}",file.display()),MB_RETRYCANCEL|MB_ICONWARNING)!=IDRETRY{return}
        }
    }
}

mod reg{
    use winreg::{enums::*,RegKey};
    const CMD:&str=r"Software\Classes\MacAlias.File\shell\open\command";
    fn hkcu()->RegKey{RegKey::predef(HKEY_CURRENT_USER)}
    fn command()->String{format!("\"{}\" \"%1\"",std::env::current_exe().unwrap().display())}
    fn set(path:&str,name:&str,v:&str)->std::io::Result<()>{hkcu().create_subkey(path)?.0.set_value(name,&v)}
    fn get(path:&str,name:&str)->Option<String>{hkcu().open_subkey(path).ok()?.get_value(name).ok()}
    const RUN:&str=r"Software\Microsoft\Windows\CurrentVersion\Run";
    const MENUS:[&str;3]=[r"Software\Classes\Directory\Background\shell\MacAliasHide",r"Software\Classes\Directory\shell\MacAliasHide",r"Software\Classes\Drive\shell\MacAliasHide"];
    pub fn auto_get()->Option<(String,String)>{Some((get(r"Software\MacAlias","AutoLabel")?,get(r"Software\MacAlias","AutoPath")?))}
    pub fn auto_set(label:&str,rel:&str)->std::io::Result<()>{
        set(r"Software\MacAlias","AutoLabel",label)?;
        set(r"Software\MacAlias","AutoPath",rel)?;
        set(RUN,"MacAlias",&format!("\"{}\" --watch",std::env::current_exe()?.display()))
    }
    pub fn auto_off(){
        if let Ok(k)=hkcu().open_subkey_with_flags(r"Software\MacAlias",KEY_SET_VALUE){let _=k.delete_value("AutoLabel");}
        if let Ok(k)=hkcu().open_subkey_with_flags(RUN,KEY_SET_VALUE){let _=k.delete_value("MacAlias");}
    }
    pub fn registered()->bool{get(CMD,"")==Some(command())}
    pub fn register()->std::io::Result<()>{
        if let Some(old)=get(r"Software\Classes\.alias","").filter(|v|v!="MacAlias.File"){set(r"Software\MacAlias","Previous",&old)?}
        let icon=format!("\"{}\",0",std::env::current_exe()?.display());
        set(r"Software\Classes\MacAlias.File","","macOS Alias")?;
        set(r"Software\Classes\MacAlias.File\DefaultIcon","",&icon)?;
        set(CMD,"",&command())?;
        set(r"Software\Classes\.alias","","MacAlias.File")?;
        // Right-click verb: real aliases usually have no registrable extension.
        for menu in MENUS{
            set(menu,"","Refresh: hide Mac ._ files")?;
            set(menu,"Icon",&icon)?;
            set(&format!(r"{menu}\command"),"",&format!("\"{}\" --hide \"%V\"",std::env::current_exe()?.display()))?;
        }
        set(r"Software\Classes\*\shell\MacAlias","","Open with MacAlias")?;
        set(r"Software\Classes\*\shell\MacAlias","Icon",&icon)?;
        set(r"Software\Classes\*\shell\MacAlias\command","",&command())?;
        set(r"Software\Classes\*\shell\MacAliasConvert","","Convert to Windows shortcut")?;
        set(r"Software\Classes\*\shell\MacAliasConvert","Icon",&icon)?;
        set(r"Software\Classes\*\shell\MacAliasConvert\command","",&format!("\"{}\" --convert \"%1\"",std::env::current_exe()?.display()))
    }
    pub fn unregister()->std::io::Result<()>{
        auto_off();
        let k=hkcu();
        for menu in MENUS{let _=k.delete_subkey_all(menu);}
        let _=k.delete_subkey_all(r"Software\Classes\MacAlias.File");
        let _=k.delete_subkey_all(r"Software\Classes\*\shell\MacAlias");
        let _=k.delete_subkey_all(r"Software\Classes\*\shell\MacAliasConvert");
        if get(r"Software\Classes\.alias","").as_deref()==Some("MacAlias.File"){
            match get(r"Software\MacAlias","Previous"){
                Some(old)=>set(r"Software\Classes\.alias","",&old)?,
                None=>k.open_subkey_with_flags(r"Software\Classes\.alias",KEY_SET_VALUE)?.delete_value("")?,
            }
        }
        let _=k.delete_subkey_all(r"Software\MacAlias");
        Ok(())
    }
}

/// Writes "<name>.alias" copies next to the originals, which stay untouched.
unsafe fn make_copies()->Result<usize>{
    let dir=pick_folder()?;
    let mut n=0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten(){
        let p=e.path();
        let mut out=p.clone().into_os_string();out.push(".alias");
        let small=e.metadata().is_ok_and(|m|m.is_file()&&m.len()<1_000_000);
        if small&&p.extension()!=Some(OsStr::new("alias"))&&!Path::new(&out).exists()
            &&std::fs::read(&p).is_ok_and(|b|alias::is_alias(&b))&&std::fs::copy(&p,out).is_ok(){n+=1}
    }
    Ok(n)
}

/// Creates "<alias name>.lnk" next to the alias without touching the original.
unsafe fn shortcut(file:&Path,target:&Path)->Result<()>{
    let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_ALL)?;
    link.SetPath(PCWSTR(w(target).as_ptr()))?;
    let full=file.file_name().unwrap_or_default().to_string_lossy();
    let base=full.strip_suffix(".alias").unwrap_or(&full);
    let mut out=file.with_file_name(format!("{base}.lnk"));
    let mut n=2;
    while out.exists(){out=file.with_file_name(format!("{base} ({n}).lnk"));n+=1;}
    link.cast::<IPersistFile>()?.Save(PCWSTR(w(&out).as_ptr()),true)?;
    SHChangeNotify(SHCNE_CREATE,SHCNF_PATHW,Some(w(&out).as_ptr() as *const c_void),None);
    Ok(())
}

fn convert(file:&Path){
    match resolve(file){
        Ok(p)=>if let Err(e)=unsafe{shortcut(file,&p)}{msg(&format!("Could not create the shortcut:\n{e}"),MB_ICONERROR);}
        Err(e)=>{msg(&format!("{e}\n\nAlias: {}",file.display()),MB_ICONWARNING);}
    }
}

/// Hides or restores Mac metadata files (._* AppleDouble and .DS_Store). Only attributes change.
/// Hidden+System stays invisible while Explorer shows hidden items. Returns (changed, failed).
fn set_mac_files(dir:&Path,hide:bool)->(usize,usize){
    use std::io::Read;
    let (mut done,mut failed)=(0,0);
    let mut stack=vec![dir.to_path_buf()];
    while let Some(d)=stack.pop(){
        for e in std::fs::read_dir(d).into_iter().flatten().flatten(){
            let p=e.path();
            let name=e.file_name().to_string_lossy().into_owned();
            let Ok(kind)=e.file_type() else{continue};
            if kind.is_dir(){
                if name!="$RECYCLE.BIN"&&name!="System Volume Information"{stack.push(p)}
                continue
            }
            let mut magic=[0u8;4];
            let double=name.starts_with("._")&&std::fs::File::open(&p).and_then(|mut f|f.read_exact(&mut magic)).is_ok()&&magic==[0,5,0x16,7];
            if !double&&name!=".DS_Store"{continue}
            let path=w(&p);
            unsafe{
                let old=GetFileAttributesW(PCWSTR(path.as_ptr()));
                if old==INVALID_FILE_ATTRIBUTES{failed+=1;continue}
                let new=if hide{old|FILE_ATTRIBUTE_HIDDEN.0|FILE_ATTRIBUTE_SYSTEM.0}else{(old&!FILE_ATTRIBUTE_SYSTEM.0)|FILE_ATTRIBUTE_HIDDEN.0};
                if new==old{continue}
                if SetFileAttributesW(PCWSTR(path.as_ptr()),FILE_FLAGS_AND_ATTRIBUTES(new)).is_ok(){done+=1}else{failed+=1}
            }
        }
    }
    (done,failed)
}

unsafe fn pick_folder()->Result<PathBuf>{
    let d:IFileOpenDialog=CoCreateInstance(&FileOpenDialog,None,CLSCTX_ALL)?;
    d.SetOptions(d.GetOptions()?|FOS_PICKFOLDERS)?;
    d.Show(None)?;
    let s=d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let dir=PathBuf::from(s.to_string()?);
    CoTaskMemFree(Some(s.0 as *const c_void));
    Ok(dir)
}

fn settings(){
    loop{
        let auto=reg::auto_get().is_some();
        let status=if reg::registered(){"registered"}else{"not registered"};
        let id=crate::ui::panel(&format!("MacAlias\nVersion {}  •  Status: {status}",env!("CARGO_PKG_VERSION")),&[
            (101,"Register File Association"),(102,"Unregister File Association"),(103,"Create .alias copies in a folder..."),
            (104,"Hide Mac ._ files in a folder or drive..."),(105,"Restore hidden Mac ._ files..."),
            (106,if auto{"Turn off auto-hide"}else{"Auto-hide when the drive is connected..."}),
            (107,"About"),(IDCANCEL.0,"Close")]);
        let err=match id{
            101=>reg::register().err().map(|e|e.to_string()),
            102=>reg::unregister().err().map(|e|e.to_string()),
            103=>{if let Ok(n)=unsafe{make_copies()}{msg(&format!("Created {n} copies."),MB_ICONINFORMATION);}None}
            104|105=>{
                if let Ok(dir)=unsafe{pick_folder()}{
                    let (n,f)=set_mac_files(&dir,id==104);
                    msg(&format!("Changed {n} files. Failed: {f}."),MB_ICONINFORMATION);
                }
                None
            }
            106=>{
                if auto{reg::auto_off()}else if let Ok(dir)=unsafe{pick_folder()}{enable_auto(&dir)}
                None
            }
            107=>{msg(&format!("Version {}\nOpens macOS alias files in Windows File Explorer.\n\nCreated by FarjadShp (Ali) and Claude",env!("CARGO_PKG_VERSION")),MB_OK);None}
            _=>return,
        };
        if let Some(e)=err{msg(&e,MB_ICONERROR);}
        unsafe{SHChangeNotify(SHCNE_ASSOCCHANGED,SHCNF_IDLIST,None,None)}
    }
}

pub fn run(){
    unsafe{let _=CoInitializeEx(None,COINIT_APARTMENTTHREADED);}
    match std::env::args_os().nth(1){
        None=>settings(),
        Some(a) if a=="--register"=>{let _=reg::register();}
        Some(a) if a=="--unregister"=>{let _=reg::unregister();}
        Some(a) if a=="--convert"=>if let Some(f)=std::env::args_os().nth(2){convert(Path::new(&f))},
        Some(a) if a=="--watch"=>watch(),
        Some(a) if a=="--hide"=>if let Some(d)=std::env::args_os().nth(2){
            // "J:\" arrives as J:" because the backslash escapes the closing quote.
            let mut d=d.to_string_lossy().trim_end_matches('"').to_string();
            if d.ends_with(':'){d.push('\\')}
            let (_,failed)=set_mac_files(Path::new(&d),true);
            unsafe{SHChangeNotify(SHCNE_UPDATEDIR,SHCNF_PATHW,Some(w(&d).as_ptr() as *const c_void),None);}
            if failed>0{msg(&format!("{failed} files could not be hidden."),MB_ICONWARNING);}
        },
        Some(a)=>open(Path::new(&a)),
    }
}
