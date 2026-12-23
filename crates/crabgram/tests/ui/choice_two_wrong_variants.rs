#[derive(crabgram::Choice)]
enum Shape {
    Sine = 1,
    #[choice(name = "Saw Up")]
    Saw,
}

fn main() {}
