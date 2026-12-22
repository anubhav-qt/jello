// Jello with no window and no sound, for the agent's golden set
// (docs/evals.md). Its one argument is the folder to keep songs in.

fn main() {
    let Some(home) = std::env::args().nth(1) else {
        eprintln!("say which folder to keep songs in");
        std::process::exit(2);
    };
    if let Err(why) = jello_lib::headless::run(std::path::Path::new(&home)) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}
