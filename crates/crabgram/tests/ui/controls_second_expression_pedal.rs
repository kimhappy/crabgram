#[derive(crabgram::Controls)]
struct Params {
    #[control(expression_pedal)]
    level: f32,
    #[control(expression_pedal)]
    rate: f32,
}

fn main() {}
