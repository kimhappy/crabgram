#[derive(crabgram::Controls)]
struct Params {
    #[control(output, expression_pedal)]
    level: f32,
}

fn main() {}
