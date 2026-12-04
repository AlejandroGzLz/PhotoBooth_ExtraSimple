// Temporary: modules are wired into the app in a later step.
#![allow(dead_code)]

mod camera;
mod cli;
mod config;
mod session;
mod storage;

fn main() {
    let args = <cli::Args as clap::Parser>::parse();
    println!("{args:?}");
}
