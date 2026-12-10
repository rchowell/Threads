use crate::output::Output;

pub const fn run() -> Output {
    Output::Snippet(include_str!("agents.md"))
}
