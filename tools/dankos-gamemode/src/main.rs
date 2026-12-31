fn main() {
    let mut args = std::env::args();
    let argv0 = args.next().unwrap_or_else(|| "dankos-gamemode".to_string());
    let rest: Vec<String> = args.collect();
    std::process::exit(dankos_gamemode::run(&argv0, &rest));
}
