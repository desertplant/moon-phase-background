mod cache;
mod cli;
mod desktop;
mod display;
mod install;
mod renderer;
mod schedule;
mod util;

use cli::{Action, Options};
use std::{env, process};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn run(args: Vec<std::ffi::OsString>) -> Result<()> {
    if let [command] = args.as_slice() {
        if command == "install" {
            return install::install();
        }
        if command == "uninstall" {
            return install::uninstall();
        }
    }
    if args.first().is_some_and(|s| s == "schedule") {
        return schedule::run(&args[1..]);
    }
    let Some(opts) = Options::parse(&args)? else {
        return Ok(());
    };
    match opts.action {
        Action::Info => println!(
            "{}",
            cache::info(&cache::directory(opts.cache_dir.as_deref())?)?
        ),
        Action::Check => {
            let executable = renderer::check(&opts)?;
            if !opts.quiet {
                println!("Renderer ready: {}", executable.display());
                // Exports and release smoke tests also use --check without a desktop.
                match desktop::backend() {
                    Ok(name) => println!("Wallpaper backend: {name}"),
                    Err(error) => println!("Wallpaper backend unavailable: {error}"),
                }
            }
        }
        Action::Clear => {
            let folder = cache::directory(opts.cache_dir.as_deref())?;
            if !folder.exists() {
                return Ok(());
            }
            let Some(_lock) = cache::lock(&folder)? else {
                if !opts.quiet {
                    println!("Another wallpaper update is running; skipped.");
                }
                return Ok(());
            };
            cache::clear(&folder)?;
            if !opts.quiet {
                println!("Inactive wallpapers cleared; current wallpaper kept.");
            }
        }
        Action::Run => {
            let output = if let Some(output) = &opts.output {
                renderer::render(&opts, output)?;
                output.clone()
            } else {
                let folder = cache::directory(opts.cache_dir.as_deref())?;
                let Some(_lock) = cache::lock(&folder)? else {
                    if !opts.quiet {
                        println!("Another wallpaper update is running; skipped.");
                    }
                    return Ok(());
                };
                let output = cache::destination(&folder)?;
                renderer::render(&opts, &output)?;
                desktop::apply(&output).map_err(|error| {
                    format!(
                        "Saved {}, but could not set the desktop: {error}",
                        output.display()
                    )
                })?;
                cache::remember(&folder, &output)?;
                output
            };
            if !opts.quiet {
                println!("{}", output.display());
            }
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(env::args_os().skip(1).collect()) {
        eprintln!("moonback: {error}");
        process::exit(1);
    }
}
