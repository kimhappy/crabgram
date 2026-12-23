#[derive(crabgram::Controls)]
struct Params {
    level: f64,
    sync: bool,
    #[control(min = 0)]
    steps: u8,
}

fn main() {}
