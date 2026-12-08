//! `burmify`: terminal frontend for the Burmify engine.
//!
//!   burmify                 line mode: type romanized text, see candidates
//!   burmify mingalarpar     convert arguments and exit
//!   burmify --live          live IME: keystroke-by-keystroke, like a real input method

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use burmese_ime_core::{Candidate, Engine, Key, Session, Source};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::style::{Attribute, Print, SetAttribute};
use crossterm::terminal::{self, ClearType};
use crossterm::{cursor, queue};

fn user_data_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("burmese-ime").join("user.tsv"))
}

fn save_user_data(engine: &Engine) {
    let Some(path) = user_data_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(e) = fs::write(&path, engine.user_data()) {
        eprintln!(
            "warning: could not save learned words to {}: {e}",
            path.display()
        );
    }
}

fn describe(c: &Candidate) -> String {
    c.segments
        .iter()
        .map(|s| {
            let tag = match s.source {
                Source::Dictionary => "",
                Source::Prediction => "…",
                Source::Spelled => "?",
                Source::Raw => "!",
            };
            format!("{}{tag}", s.text)
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn print_candidates(engine: &Engine, input: &str) {
    let cands = engine.convert(input, 9);
    if cands.is_empty() {
        println!("  (no candidates)");
    }
    for (i, c) in cands.iter().enumerate() {
        println!(
            "  {}. {:<20} [{}]  cost {:.1}",
            i + 1,
            c.text,
            describe(c),
            c.cost
        );
    }
}

fn line_mode(engine: &Engine) -> io::Result<()> {
    println!(
        "Burmify: type romanized Burmese (e.g. mingalarpar, kyay zu tin par tal). Ctrl-D to quit."
    );
    println!("Legend: … predicted   ? spelled by rule   ! unconverted\n");
    let stdin = io::stdin();
    loop {
        print!("> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 {
            return Ok(());
        }
        let input = line.trim();
        if !input.is_empty() {
            print_candidates(engine, input);
        }
    }
}

fn live_mode(engine: &mut Engine) -> io::Result<()> {
    terminal::enable_raw_mode()?;
    let result = live_loop(engine);
    terminal::disable_raw_mode()?;
    println!();
    result
}

fn live_loop(engine: &mut Engine) -> io::Result<()> {
    let mut out = io::stdout();
    let mut session = Session::default();
    let mut committed = String::new();
    queue!(
        out,
        Print("Burmify (live). Type romanized text. Space/↑↓ choose, 1-9 or Enter commit, Esc cancel, ←→ edit word by word, Ctrl-Del forget, Ctrl-C quit.\r\n\r\n")
    )?;
    loop {
        render(&mut out, &session, &committed)?;
        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind != KeyEventKind::Press {
            continue;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c' | 'd'))
        {
            queue!(
                out,
                cursor::MoveToColumn(0),
                terminal::Clear(ClearType::FromCursorDown)
            )?;
            return Ok(());
        }
        let key = match k.code {
            KeyCode::Delete if k.modifiers.contains(KeyModifiers::CONTROL) => Key::DeleteCandidate,
            KeyCode::Char(' ') => Key::Space,
            KeyCode::Char(c) => Key::Char(c),
            KeyCode::Enter => Key::Enter,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Esc => Key::Escape,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Tab => Key::Tab,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Left if k.modifiers.contains(KeyModifiers::SHIFT) => Key::ShiftLeft,
            KeyCode::Right if k.modifiers.contains(KeyModifiers::SHIFT) => Key::ShiftRight,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            _ => continue,
        };
        let result = session.process_key(engine, key);
        if let Some(text) = result.commit {
            committed.push_str(&text);
        }
        if !result.handled {
            // What a normal text field would do with the key.
            match key {
                Key::Char(c) => committed.push(c),
                Key::Space => committed.push(' '),
                Key::Backspace => {
                    committed.pop();
                }
                Key::Enter => {
                    queue!(
                        out,
                        cursor::MoveToColumn(0),
                        terminal::Clear(ClearType::FromCursorDown)
                    )?;
                    queue!(out, Print(format!("» {committed}\r\n")))?;
                    committed.clear();
                }
                _ => {}
            }
        }
    }
}

fn render(out: &mut impl Write, session: &Session, committed: &str) -> io::Result<()> {
    queue!(
        out,
        cursor::MoveToColumn(0),
        terminal::Clear(ClearType::FromCursorDown)
    )?;
    queue!(out, Print("> "), Print(committed))?;
    let preedit: Vec<char> = session.preedit().chars().collect();
    let (a, b) = session.focus_range().unwrap_or((0, 0));
    let part = |r: std::ops::Range<usize>| preedit[r].iter().collect::<String>();
    queue!(
        out,
        SetAttribute(Attribute::Underlined),
        Print(part(0..a)),
        SetAttribute(Attribute::Reverse),
        Print(part(a..b)),
        SetAttribute(Attribute::NoReverse),
        Print(part(b..preedit.len())),
        SetAttribute(Attribute::Reset)
    )?;
    if session.is_composing() {
        let mut line = format!("\r\n  [{}]  ", session.focus_input());
        let start = session.page_start();
        for (i, c) in session.page().iter().enumerate() {
            let mark = if start + i == session.selected() {
                "▶"
            } else {
                " "
            };
            line.push_str(&format!("{mark}{}.{}  ", i + 1, c.text));
        }
        queue!(
            out,
            cursor::SavePosition,
            Print(line),
            cursor::RestorePosition
        )?;
    }
    out.flush()
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut engine = Engine::new();
    if let Some(path) = user_data_path() {
        if let Ok(data) = fs::read_to_string(&path) {
            engine.load_user_data(&data);
        }
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: burmify [--live] [romanized text...]");
        return Ok(());
    }
    if args.iter().any(|a| a == "--live") {
        live_mode(&mut engine)?;
        save_user_data(&engine);
        return Ok(());
    }
    if !args.is_empty() {
        for input in &args {
            println!("{input}");
            print_candidates(&engine, input);
        }
        return Ok(());
    }
    line_mode(&engine)
}
