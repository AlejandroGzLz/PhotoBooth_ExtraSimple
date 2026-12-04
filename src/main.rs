// Temporary: modules are wired into the app in a later step.
#![allow(dead_code)]

mod cli;
mod config;

fn main() {
    let args = <cli::Args as clap::Parser>::parse();
    println!("{args:?}");
}
