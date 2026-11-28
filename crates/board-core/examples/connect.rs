//! Connect (or disconnect) tools from the command line, using the same code as the app's button.
//! Usage: cargo run -p board-core --example connect -- <hook-binary> [--disconnect] [tool...]
use board_core::adapters::{self, Ctx};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let hook_src = args.remove(0);
    let disconnect = args.iter().any(|a| a == "--disconnect");
    args.retain(|a| a != "--disconnect");
    let ctx = Ctx { home: dirs::home_dir().unwrap(), board_home: board_core::board_home() };
    if !disconnect {
        std::fs::create_dir_all(ctx.hook_bin().parent().unwrap()).unwrap();
        std::fs::copy(&hook_src, ctx.hook_bin()).expect("copy hook binary");
    }
    for a in adapters::all() {
        if !args.is_empty() && !args.iter().any(|t| t == a.id()) {
            continue;
        }
        let r = if disconnect { a.disconnect(&ctx) } else { a.connect(&ctx) };
        println!("{:<7} {:?} connected={} ({})", a.id(), r.map(|_| "ok"), a.is_connected(&ctx), a.config_path(&ctx).display());
    }
}
