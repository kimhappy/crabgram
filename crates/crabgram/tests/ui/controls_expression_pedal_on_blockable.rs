#[derive(crabgram::Controls)]
struct Params {
    #[control(blockable, expression_pedal)]
    level: f32,
}

fn main() {}
