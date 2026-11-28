//! Replay an events.jsonl and print what the board would show.
//! Usage: cargo run -p board-core --example replay -- <path/to/events.jsonl>
use board_core::{engine::Engine, eventlog::EventLog};

fn main() {
    let path = std::env::args().nth(1).expect("path to events.jsonl");
    let mut log = EventLog::new(path.into());
    let mut engine = Engine::default();
    for ev in log.read_new() {
        if let Some(t) = engine.apply(&ev) {
            println!("{:<20} {:?} -> {:?}", t.key, t.from, t.to);
        }
    }
    println!();
    for v in engine.snapshot(board_core::now_ms()) {
        let s = engine.session(&v.key).unwrap();
        let jump = engine.adapter(&s.tool).unwrap().jump(s);
        println!("[{:?}{}] {} — {} · {:?} · host={:?} · kind={:?} {:?} parent={:?}\n    msg={:?}\n    jump={:?}",
            v.status, if v.guessed { "?" } else { "" }, v.title, v.tool_name, v.project, v.host, v.kind, v.kind_label, v.parent_title, v.message, jump);
    }
}
