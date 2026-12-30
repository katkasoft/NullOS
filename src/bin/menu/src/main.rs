use std::{env, format, fs, io};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use crossterm::terminal::{enable_raw_mode, disable_raw_mode};
use crossterm::event::{self, Event, KeyCode};
use crossterm::execute;
use crossterm::cursor::MoveTo;
use crossterm::style::Stylize;
use crossterm::terminal;
use std::time::Duration;

struct MenuItem {
    label: String,
    action: String,
    pause: bool,
}

fn uptime() -> io::Result<String> {
    let contents = fs::read_to_string("/proc/uptime")?;
    let word = contents.split_whitespace().next();
    match word {
        Some(uptime_str) => {
            let secs: u64 = uptime_str.parse::<f64>()
                .map(|f| f as u64)
                .unwrap_or(0);
            let days = secs / 86400;
            let hours = (secs % 86400) / 3600;
            let mins = (secs % 3600) / 60;
            let secs_rem = secs % 60;
            if days > 0 {
                Ok(format!("up {}d {}h {}m {}s", days, hours, mins, secs_rem))
            } else if hours > 0 {
                Ok(format!("up {}h {}m {}s", hours, mins, secs_rem))
            } else if mins > 0 {
                Ok(format!("up {}m {}s", mins, secs_rem))
            } else {
                Ok(format!("up {}s", secs_rem))
            }
        },
        None => Ok("0s".to_string()),
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 2 && args[1] == "--help" {
        let name = std::path::Path::new(&args[0])
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| args[0].clone());
        let filename = format!("/etc/help/{}.txt", name);
        let contents = fs::read_to_string(&filename)?;
        println!("{}", contents);
        std::process::exit(0)
    }
    print!("\x1B[2J\x1B[1;1H");
    let filename = match args.len() {
        1 => "/etc/menu/menu.conf".to_string(),
        _ => format!("/etc/menu/{}.conf", args[1].clone())
    };
    let file = File::open(filename)?;
    let reader = BufReader::new(file);
    let mut items: Vec<MenuItem> = Vec::new();
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with("#") {
            let parts: Vec<&str> = trimmed.splitn(3, ':').collect();
            if parts.len() >= 2 {
                let label = parts[0].trim().to_string();
                let action = parts[1].trim().to_string();
                let pause = parts.len() == 3 && parts[2].trim() == "pause";
                items.push(MenuItem {
                    label,
                    action,
                    pause,
                });
            }
        }
    }
    enable_raw_mode()?;
    let mut selected: usize = 0;
    let mut offset: usize = 0;
    loop {
        let (width, height) = terminal::size()?;
        let max_visible_items = height.saturating_sub(2) as usize;
        execute!(std::io::stdout(), crossterm::terminal::Clear(crossterm::terminal::ClearType::All), MoveTo(0, 0))?; 
        let header_text = match args.len() {
            1 => "NullOS Menu ".to_string(),
            _ => format!("NullOS Menu - {} ", args[1].clone())
        };
        let padded_header = format!("{:<width$}", header_text, width = width as usize);
        print!("{}\r\n", padded_header.black().on_white().bold());
        if selected < offset {
            offset = selected;
        }
        if selected >= offset + max_visible_items {
            offset = selected - max_visible_items + 1;
        }
        let end = (offset + max_visible_items).min(items.len());
        for index in offset..end {
            let item = &items[index];
            if index == selected {
                print!("{}\r\n", format!("> {}. {}", index, item.label).red().bold());
            } else {
                print!("  {}. {}\r\n", index, item.label);
            }
        }        
        let now = chrono::Local::now();
        let time_str = now.format("%H:%M:%S %Y-%m-%d").to_string();
        let uptime_str = uptime()?;
        execute!(std::io::stdout(), MoveTo(0, height - 1))?;
        let footer_text = format!(" {} {}", time_str, uptime_str);
        let padded_footer = format!("{:<width$}", footer_text, width = width as usize);
        print!("{}", padded_footer.black().on_white().bold());
        std::io::stdout().flush()?;
        if event::poll(Duration::from_secs(1))? {
            if let Event::Key(key_event) = event::read()? {
                match key_event.code { 
                    KeyCode::Up => {
                        if !items.is_empty() {
                            if selected > 0 {
                                selected -= 1;
                            } else {
                                selected = items.len() - 1;
                            }
                        }
                    },
                    KeyCode::Down => {
                        if !items.is_empty() {    
                            if selected < items.len() - 1 {
                                selected += 1;
                            } else {
                                selected = 0;
                            }
                        }
                    },
                    KeyCode::Char(c) if c.is_ascii_digit() => {
                        let target_index = (c as u8 - b'0') as usize;
                        if target_index < items.len() {
                            selected = target_index;
                        }
                    },
                    KeyCode::Enter => {
                        if items.is_empty() { continue; }
                        let action = &items[selected].action;
                        disable_raw_mode()?;
                        execute!(std::io::stdout(), crossterm::terminal::Clear(crossterm::terminal::ClearType::All), MoveTo(0, 0))?;
                        std::io::stdout().flush()?;
                        let mut parts = action.split_whitespace();
                        if let Some(cmd) = parts.next() {
                            let args: Vec<&str> = parts.collect();
                            match std::process::Command::new(cmd).args(&args).status() {
                                Ok(_) => {
                                    if items[selected].pause {
                                        print!("\r\nPress Enter to return to menu...");
                                        std::io::stdout().flush()?;
                                        let mut dummy = String::new();
                                        let _ = std::io::stdin().read_line(&mut dummy);
                                    }
                                },
                                Err(e) => {
                                    eprintln!("Failed to run {}: {}", cmd, e);
                                    let _ = std::io::stdin().read_line(&mut String::new());
                                }
                            }
                        }
                        enable_raw_mode()?;
                    },
                    KeyCode::Esc | KeyCode::Char('q') => {
                        break;
                    },
                    _ => {}
                }
            }
        }
    }
    disable_raw_mode()?;
    print!("\x1B[2J\x1B[1;1H"); 
    Ok(())
}
