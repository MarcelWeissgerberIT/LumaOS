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
    println!("{}\nKeine realen Datei-, Modell- oder Netzwerkaktionen.\n{}\n\nhelp zeigt Befehle, exit beendet die Demo.", console::TITLE,app.status());
    loop {
        if prompt {
            print!("nord › ");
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
