use macshell::monitors::enumerate_monitors;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--listar-ecras") {
        for m in enumerate_monitors() {
            println!("{m:?}");
        }
        return;
    }
    println!("MacShell protótipo");
}
