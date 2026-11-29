// probe8: alacritty_terminal viability on armv7s-apple-ios.
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;

struct NoListener;
impl EventListener for NoListener {}

#[derive(Clone, Copy)]
struct Size {
    cols: usize,
    lines: usize,
}
impl Dimensions for Size {
    fn columns(&self) -> usize {
        self.cols
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn total_lines(&self) -> usize {
        self.lines
    }
}

fn main() {
    let size = Size { cols: 80, lines: 24 };
    let mut term: Term<NoListener> = Term::new(Config::default(), &size, NoListener);
    let mut processor: Processor = Processor::new();
    let banner = b"\x1b[2J\x1b[Hhostname: ipad\r\n$ ";
    processor.advance(&mut term, banner);
    println!("fed banner ok, cursor: {:?}", term.grid().cursor.point);
    println!("PROBE8_OK");
}
