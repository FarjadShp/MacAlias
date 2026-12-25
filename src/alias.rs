//! Parser for Finder alias files (CFURL bookmark data) and safe path resolution.
use std::path::{Path,PathBuf};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug)]
pub struct Target{pub volume:Option<String>,pub parts:Vec<String>}

fn u(d:&[u8],o:usize)->Option<usize>{Some(u32::from_le_bytes(d.get(o..o.checked_add(4)?)?.try_into().ok()?) as usize)}
/// item = u32 length, u32 type, payload
fn item(d:&[u8],o:usize)->Option<&[u8]>{d.get(o.checked_add(8)?..o.checked_add(8)?.checked_add(u(d,o)?)?)}

pub fn is_alias(f:&[u8])->bool{f.len()>56&&&f[..4]==b"book"&&&f[8..12]==b"mark"}

pub fn parse(f:&[u8])->Option<Target>{
    if !is_alias(f){return None}
    let d=f.get(u(f,16)?..)?;
    let mut toc=u(d,0)?;
    for _ in 0..16{
        if toc==0{break}
        let n=u(d,toc+16)?;
        for i in 0..n.min(256){
            let e=toc+20+i*12;
            if u(d,e)?!=0x1004{continue}
            let parts=item(d,u(d,e+4)?)?.chunks_exact(4)
                .map(|c|String::from_utf8(item(d,u(c,0)?)?.to_vec()).ok())
                .collect::<Option<Vec<_>>>()?;
            // Never let a crafted file escape the volume.
            if parts.iter().any(|p|p.is_empty()||p=="."||p==".."||p.contains(['\\','/'])){return None}
            return Some(if parts.len()>=2&&parts[0]=="Volumes"{
                Target{volume:Some(parts[1].clone()),parts:parts[2..].to_vec()}
            }else{Target{volume:None,parts}});
        }
        toc=u(d,toc+12)?;
    }
    None
}

fn key(s:&str)->String{s.nfc().collect::<String>().to_lowercase()}

/// Walk `parts` below `root`; tolerates only case and Unicode normalization differences.
pub fn walk(root:&Path,parts:&[String])->Option<PathBuf>{
    let mut p=root.to_path_buf();
    for part in parts{
        let exact=p.join(part);
        if exact.exists(){p=exact;continue}
        let want=key(part);
        let mut hits=std::fs::read_dir(&p).ok()?.flatten().filter(|e|key(&e.file_name().to_string_lossy())==want);
        let first=hits.next()?;
        if hits.next().is_some(){return None}
        p=first.path();
    }
    Some(p)
}

/// Breadth-first search for a moved target. `strong` matches parent folder and name, `weak` only the name.
/// Returns false if the search was cut short, so uniqueness is unknown.
pub fn search(root:&Path,parts:&[String],strong:&mut Vec<PathBuf>,weak:&mut Vec<PathBuf>)->bool{
    let Some(name)=parts.last().map(|s|key(s)) else{return true};
    let parent=parts.len().checked_sub(2).map(|i|key(&parts[i]));
    let start=std::time::Instant::now();
    let mut queue=std::collections::VecDeque::from([(root.to_path_buf(),String::new(),0)]);
    while let Some((dir,dname,depth))=queue.pop_front(){
        if start.elapsed().as_secs()>20{return false}
        let Ok(entries)=std::fs::read_dir(&dir) else{continue};
        for e in entries.flatten(){
            let n=e.file_name().to_string_lossy().into_owned();
            if n.starts_with('.')||n.starts_with('$')||n=="System Volume Information"{continue}
            let k=key(&n);
            if k==name{
                if parent.as_deref()==Some(dname.as_str()){strong.push(e.path())}else{weak.push(e.path())}
            }
            if depth<10&&e.file_type().is_ok_and(|t|t.is_dir()){queue.push_back((e.path(),k,depth+1))}
        }
    }
    true
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] #[ignore="needs SAMPLES folder with four aliases"] fn real_samples_resolve_and_bad_input_is_rejected(){
        let root=std::env::temp_dir().join("macalias_test");
        let mut n=0;
        for e in std::fs::read_dir(std::env::var("SAMPLES").unwrap()).unwrap().flatten(){
            let b=std::fs::read(e.path()).unwrap();
            if !is_alias(&b){continue}
            let t=parse(&b).unwrap();
            let dir=t.parts.iter().fold(root.clone(),|p,s|p.join(s.to_uppercase()));
            std::fs::create_dir_all(&dir).unwrap();
            assert_eq!(walk(&root,&t.parts),Some(dir));
            for cut in 0..b.len(){let _=parse(&b[..cut]);}
            n+=1;
        }
        assert_eq!(n,4);
        // A folder moved one level deeper is found, and only once.
        let parts:Vec<String>=["A","B","C"].map(String::from).to_vec();
        let moved=root.join("A/New/B/C"); std::fs::create_dir_all(&moved).unwrap();
        let (mut s,mut w)=(vec![],vec![]);
        assert!(walk(&root,&parts).is_none()&&search(&root,&parts,&mut s,&mut w));
        assert_eq!((s,w.len()),(vec![moved],0));
        assert!(parse(b"not an alias").is_none());
        let _=std::fs::remove_dir_all(root);
    }
}
