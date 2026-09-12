//! CHIP-8 emulator CLI frontend.
//!
//! Loads a ROM file and drives the `chip8_core` virtual machine in the
//! terminal: renders the 64x32 framebuffer as a block grid, polls the hex
//! keypad mapped over `1`-`4` / `Q`-`R` / `A`-`F` / `Z`-`V`, and paces CPU
//! execution and the 60 Hz timers. Quit at any time with `Esc`.
//!
//! `chip8-cli --diagnostic <rom> [--max-instructions N] [--log <file>]` runs
//! the machine headless (no terminal mode) without any simulated input, writes
//! a per-instruction trace, and reports how the run ended so ROM or keypad
//! behavior can be inspected without a terminal.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};

use chip8_core::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use chip8_core::{Chip8Error, Vm};

/// Instructions executed per 60 Hz frame; roughly a 600 Hz CPU rate.
const INSTRUCTIONS_PER_FRAME: usize = 10;

/// Length of one 60 Hz frame.
const FRAME: Duration = Duration::from_micros(1_000_000 / 60);

/// Instructions the headless diagnostic executes by default.
const DEFAULT_MAX_INSTRUCTIONS: u64 = 10_000;

/// A machine is reported as stuck when its CPU and keypad state are unchanged
/// for this many consecutive steps.
const STUCK_WINDOW_STEPS: u64 = 1_000;

/// Maps a console key to a CHIP-8 hex keypad key, or `None` for other keys.
///
/// The layout is the standard CHIP-8 arrangement:
///
/// ```text
/// CHIP-8:  1 2 3 C    4 5 6 D    7 8 9 E    A 0 B F
/// Console: 1 2 3 4    Q W E R    A S D F    Z X C V
/// ```
fn map_key(code: KeyCode) -> Option<u8> {
    let ch = match code {
        KeyCode::Char(c) if c.is_ascii() => c.to_ascii_lowercase(),
        _ => return None,
    };
    match ch {
        '1' => Some(0x1),
        '2' => Some(0x2),
        '3' => Some(0x3),
        '4' => Some(0xC),
        'q' => Some(0x4),
        'w' => Some(0x5),
        'e' => Some(0x6),
        'r' => Some(0xD),
        'a' => Some(0x7),
        's' => Some(0x8),
        'd' => Some(0x9),
        'f' => Some(0xE),
        'z' => Some(0xA),
        'x' => Some(0x0),
        'c' => Some(0xB),
        'v' => Some(0xF),
        _ => None,
    }
}

/// Restores the terminal state when dropped.
///
/// Raw mode disables line editing and conventional terminal signals, so the
/// alternate screen, cursor visibility, and raw mode must be reverted on every
/// exit path to leave the shell usable.
struct Terminal;

impl Terminal {
    /// Enables raw mode, switches to the alternate screen, and hides the cursor.
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, Hide,)?;
        Ok(Self)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

/// Applies pending keyboard events to the keypad.
///
/// Returns `true` when the user pressed `Esc` to quit.
fn handle_input(vm: &mut Vm) -> io::Result<bool> {
    while event::poll(Duration::ZERO)? {
        let event = event::read()?;
        let Event::Key(key) = event else {
            continue;
        };
        if key.code == KeyCode::Esc {
            return Ok(true);
        }
        match key.kind {
            KeyEventKind::Press => {
                if let Some(hex) = map_key(key.code) {
                    vm.press_key(hex);
                }
            }
            KeyEventKind::Release => {
                if let Some(hex) = map_key(key.code) {
                    vm.release_key(hex);
                }
            }
            KeyEventKind::Repeat => {}
        }
    }
    Ok(false)
}

/// Renders the framebuffer as a 64x32 grid of block characters, overwriting
/// the previous frame in place via cursor movement.
fn render(vm: &Vm) -> io::Result<()> {
    let mut frame = String::with_capacity(DISPLAY_WIDTH * DISPLAY_HEIGHT);
    for y in 0..DISPLAY_HEIGHT {
        for x in 0..DISPLAY_WIDTH {
            frame.push(if vm.display().pixel(x, y) {
                '\u{2588}'
            } else {
                ' '
            });
        }
        frame.push('\n');
    }
    let mut stdout = io::stdout().lock();
    execute!(stdout, MoveTo(0, 0))?;
    stdout.write_all(frame.as_bytes())?;
    stdout.flush()
}

/// Runs the machine at 60 frames per second until the user quits or the CPU
/// hits a fatal error.
fn run(vm: &mut Vm) -> Result<(), Chip8Error> {
    let mut frame_start = Instant::now();
    loop {
        if handle_input(vm).expect("input handling failed") {
            return Ok(());
        }

        // Execute a burst of instructions; if `FX0A` is waiting for a key, a
        // step consumes any pending press and then the burst stops so the
        // machine spins as fast as the driver pumps keys.
        for _ in 0..INSTRUCTIONS_PER_FRAME {
            vm.step()?;
            if vm.waiting_for_key() {
                break;
            }
        }

        vm.tick();

        render(vm).expect("rendering failed");

        let elapsed = frame_start.elapsed();
        if elapsed < FRAME {
            std::thread::sleep(FRAME - elapsed);
        }
        frame_start = Instant::now();
    }
}

// ---------------------------------------------------------------------------
// Headless diagnostic mode
// ---------------------------------------------------------------------------

/// Snapshot of the CPU and keypad state used to detect a stuck machine.
#[derive(Clone, Copy, PartialEq, Eq)]
struct CpuSnapshot {
    pc: u16,
    i: u16,
    v: [u8; 16],
    pressed: u16,
}

impl CpuSnapshot {
    /// Captures the machine's current CPU and keypad state.
    fn of(vm: &Vm) -> Self {
        let mut pressed = 0u16;
        for key in 0..16 {
            if vm.key_down(key) {
                pressed |= 1 << key;
            }
        }
        Self {
            pc: vm.cpu().registers().pc(),
            i: vm.cpu().registers().i(),
            v: std::array::from_fn(|index| vm.cpu().registers().get(index as u8)),
            pressed,
        }
    }

    /// Hex labels of the currently pressed keys, or `"none"`.
    fn pressed_list(&self) -> String {
        let keys: Vec<String> = (0..16)
            .filter(|&key| self.pressed & (1 << key) != 0)
            .map(|key| format!("{key:X}"))
            .collect();
        if keys.is_empty() {
            "none".to_owned()
        } else {
            keys.join(" ")
        }
    }
}

/// How a headless diagnostic run ended.
enum EndStatus {
    /// Executed the full instruction budget.
    Completed,
    /// Stopped early because the machine froze for [`STUCK_WINDOW_STEPS`].
    Stuck { at_step: u64 },
}

/// Result of a headless diagnostic run.
struct DiagnosticReport {
    steps: u64,
    status: EndStatus,
    trace: Vec<String>,
    final_snapshot: CpuSnapshot,
}

/// Runs the machine headless for up to `max_instructions` steps with no
/// simulated input, recording a deterministic per-step trace.
///
/// Mirrors the interactive driver's cadence: one timer tick per 10-instruction
/// burst, so timer-driven state changes are visible rather than misreported as
/// a stuck machine.
fn run_diagnostic(vm: &mut Vm, max_instructions: u64) -> Result<DiagnosticReport, Chip8Error> {
    let mut trace = Vec::with_capacity(max_instructions.min(10_000) as usize);
    let mut previous = CpuSnapshot::of(vm);
    let mut unchanged = 0u64;

    for step in 1..=max_instructions {
        let pc = vm.cpu().registers().pc();
        let opcode = vm
            .memory()
            .read_bytes(pc, 2)
            .ok()
            .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]));

        vm.step()?;
        if step % INSTRUCTIONS_PER_FRAME as u64 == 0 {
            vm.tick();
        }

        let current = CpuSnapshot::of(vm);
        if current == previous {
            unchanged += 1;
            if unchanged >= STUCK_WINDOW_STEPS {
                trace.push(format!(
                    "stuck: cpu and keypad state unchanged for {STUCK_WINDOW_STEPS} steps"
                ));
                return Ok(DiagnosticReport {
                    steps: step,
                    status: EndStatus::Stuck { at_step: step },
                    trace,
                    final_snapshot: current,
                });
            }
        } else {
            unchanged = 0;
            previous = current;
        }

        trace.push(format!(
            "step={step:>8} pc={pc:04X} op={} i={:04X} vf={:02X} pressed={}",
            opcode
                .map(|word| format!("{word:04X}"))
                .unwrap_or_else(|| "????".to_owned()),
            current.i,
            current.v[0x0F],
            current.pressed_list(),
        ));
    }

    Ok(DiagnosticReport {
        steps: max_instructions,
        status: EndStatus::Completed,
        trace,
        final_snapshot: previous,
    })
}

/// Prints the diagnostic summary and the per-step trace (to `--log` when
/// given, otherwise the first and last trace lines).
fn print_report(report: &DiagnosticReport, log_path: Option<&str>) {
    let status = match report.status {
        EndStatus::Completed => "completed",
        EndStatus::Stuck { .. } => "stuck",
    };
    let snapshot = &report.final_snapshot;
    println!("steps={} status={status}", report.steps);
    if let EndStatus::Stuck { at_step } = report.status {
        println!(
            "  hint: cpu and keypad state unchanged since step {}",
            at_step - STUCK_WINDOW_STEPS + 1
        );
    }
    println!(
        "  final pc={:04X} i={:04X} vf={:02X} pressed={}",
        snapshot.pc,
        snapshot.i,
        snapshot.v[0x0F],
        snapshot.pressed_list()
    );

    if let Some(path) = log_path {
        let mut out = String::new();
        for line in &report.trace {
            out.push_str(line);
            out.push('\n');
        }
        match std::fs::write(path, out) {
            Ok(()) => println!("  trace: wrote {} lines to \"{path}\"", report.trace.len()),
            Err(error) => eprintln!("warning: cannot write trace to \"{path}\": {error}"),
        }
    } else {
        let start = report.trace.len().saturating_sub(3);
        for (index, line) in report.trace.iter().enumerate() {
            if index < 3 || index >= start {
                println!("  [{index}] {line}");
            }
        }
    }
}

/// Parses the `--diagnostic` mode arguments and runs the machine headless.
///
/// Returns the process exit code: `0` on a completed diagnostic, `2` on a
/// usage error, and `1` on an I/O, ROM, or emulation failure.
fn diagnostic_main(args: &[String]) -> i32 {
    const USAGE: &str =
        "usage: chip8-cli --diagnostic <rom.ch8> [--max-instructions N] [--log <file>]";

    let mut rom_path: Option<String> = None;
    let mut max_instructions = DEFAULT_MAX_INSTRUCTIONS;
    let mut log_path: Option<String> = None;

    let mut args = args
        .iter()
        .skip_while(|arg| arg.as_str() != "--diagnostic")
        .skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--max-instructions" => {
                let Some(value) = args.next() else {
                    eprintln!("{USAGE}");
                    return 2;
                };
                match value.parse::<u64>() {
                    Ok(count) if count > 0 => max_instructions = count,
                    _ => {
                        eprintln!("invalid instruction budget: \"{value}\"");
                        return 2;
                    }
                }
            }
            "--log" => {
                let Some(value) = args.next() else {
                    eprintln!("{USAGE}");
                    return 2;
                };
                log_path = Some(value.clone());
            }
            _ if rom_path.is_none() => rom_path = Some(arg.clone()),
            _ => {
                eprintln!("unexpected argument: \"{arg}\"");
                return 2;
            }
        }
    }
    let Some(rom_path) = rom_path else {
        eprintln!("{USAGE}");
        return 2;
    };

    let rom = match std::fs::read(&rom_path) {
        Ok(rom) => rom,
        Err(error) => {
            eprintln!("cannot read \"{rom_path}\": {error}");
            return 1;
        }
    };

    let mut vm = Vm::new();
    if let Err(error) = vm.load_rom(&rom) {
        eprintln!("cannot load \"{rom_path}\": {error:?}");
        return 1;
    }

    let report = match run_diagnostic(&mut vm, max_instructions) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("emulator halted: {error:?}");
            return 1;
        }
    };

    print_report(&report, log_path.as_deref());
    0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg.as_str() == "--diagnostic") {
        std::process::exit(diagnostic_main(&args));
    }

    let rom_path = match args.first() {
        Some(path) => path.clone(),
        None => {
            eprintln!("usage: chip8-cli <rom.ch8>");
            eprintln!(
                "       chip8-cli --diagnostic <rom.ch8> [--max-instructions N] [--log <file>]"
            );
            std::process::exit(2);
        }
    };

    let rom = match std::fs::read(&rom_path) {
        Ok(rom) => rom,
        Err(error) => {
            eprintln!("cannot read \"{rom_path}\": {error}");
            std::process::exit(1);
        }
    };

    let mut vm = Vm::new();
    if let Err(error) = vm.load_rom(&rom) {
        eprintln!("cannot load \"{rom_path}\": {error:?}");
        std::process::exit(1);
    }

    let _terminal = Terminal::enter().expect("failed to enter terminal mode");

    if let Err(error) = run(&mut vm) {
        eprintln!("emulator halted: {error:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyCode;

    #[test]
    fn maps_every_console_key_to_its_chip8_keypad_key() {
        let cases = [
            ('1', 0x1),
            ('2', 0x2),
            ('3', 0x3),
            ('4', 0xC),
            ('q', 0x4),
            ('w', 0x5),
            ('e', 0x6),
            ('r', 0xD),
            ('a', 0x7),
            ('s', 0x8),
            ('d', 0x9),
            ('f', 0xE),
            ('z', 0xA),
            ('x', 0x0),
            ('c', 0xB),
            ('v', 0xF),
        ];
        for (console_key, chip8_key) in cases {
            assert_eq!(
                map_key(KeyCode::Char(console_key)),
                Some(chip8_key),
                "console key {console_key:?}"
            );
        }
    }

    #[test]
    fn uppercase_letters_map_like_lowercase() {
        for console_key in ['Q', 'W', 'A', 'Z', 'V'] {
            let upper = map_key(KeyCode::Char(console_key));
            let lower = map_key(KeyCode::Char(console_key.to_ascii_lowercase()));
            assert_eq!(upper, lower, "console key {console_key:?}");
            assert!(upper.is_some());
        }
    }

    #[test]
    fn non_keypad_keys_map_to_none() {
        for code in [
            KeyCode::Char('5'),
            KeyCode::Char('g'),
            KeyCode::Esc,
            KeyCode::Backspace,
            KeyCode::F(1),
        ] {
            assert_eq!(map_key(code), None);
        }
    }

    #[test]
    fn non_ascii_and_punctuation_characters_map_to_none() {
        for code in [
            KeyCode::Char('é'),
            KeyCode::Char('中'),
            KeyCode::Char('!'),
            KeyCode::Char(' '),
        ] {
            assert_eq!(map_key(code), None);
        }
    }
}
