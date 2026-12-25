#![cfg_attr(windows,windows_subsystem="windows")]
mod alias;
#[cfg(windows)] mod win;
#[cfg(windows)] mod ui;
#[cfg(windows)] fn main(){win::run()}
#[cfg(not(windows))] fn main(){
    for a in std::env::args().skip(1){println!("{:?}",std::fs::read(&a).ok().and_then(|b|alias::parse(&b)))}
}
