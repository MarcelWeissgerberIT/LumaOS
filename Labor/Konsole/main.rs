#[macro_use]
mod language;

mod console;
mod policy;
mod studio;
mod system;
use std::io::{self, BufRead, IsTerminal, Write};
fn main() -> io::Result<()> {
    let mut app = console::Console::new();
    let stdin = io::stdin();
    let prompt = stdin.is_terminal();
    let mut lines = stdin.lock().lines();
    println!(
        "{}",
        format_text!(
            terminal_welcome,
            title = text!(console_title),
            status = app.status()
        )
    );
    loop {
        if prompt {
            print!("{}", text!(terminal_prompt));
            io::stdout().flush()?;
        }
        let Some(line) = lines.next() else {
            break;
        };
        let line = line?;
        if line == "exit" {
            break;
        }
        println!("{}", app.execute(&line));
    }
    Ok(())
}
